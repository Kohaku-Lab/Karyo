"""The kernel for asyncio: ``async for want in kernel`` gives what it wants, one after the other.

The kernel holds the course of a turn. Whoever reads its wants carries them to a model or a tool
and brings back what came of them.
"""

import asyncio
import logging
from collections import deque
from collections.abc import Mapping
from contextlib import aclosing, suppress
from inspect import isawaitable
from typing import NamedTuple

from karyo._native import Host
from karyo.creature import core
from karyo.creature.core import Refuse, Run, ToolCall

_log = logging.getLogger(__name__)


class Temporary(Exception):
    """Raise it when the model does not answer and that may pass: with ``retry`` it is asked again.

    Without it the kernel sees for itself that it may: a line that was lost, a time that ran out,
    and whatever has a ``status_code`` of 408, 409, 425, 429 or 500 and more.
    """


class Retry(NamedTuple):
    """When the model is asked again, in seconds: after ``first``, then after twice as long each
    time, up to ``longest``. When it has waited for ``in_all`` without an answer the turn fails.
    """

    first: float = 1
    longest: float = 60
    in_all: float = 600


_PASSES = frozenset({408, 409, 425, 429})
#: What the clients of HTTP raise when the line is lost, where that is no ``OSError``.
_LOST_LINE = frozenset({"TransportError", "APIConnectionError", "ClientConnectionError"})
_NEVER_PASSES = frozenset({"UnsupportedProtocol", "LocalProtocolError"})


def _may_pass(fault, depth=0):
    if fault is None or depth > 4:
        return False
    if isinstance(fault, Temporary):
        return True
    for one in (fault, getattr(fault, "response", None)):
        status = getattr(one, "status_code", None) or getattr(one, "status", None)
        if isinstance(status, int):
            return status >= 500 or status in _PASSES
    names = {kind.__name__ for kind in type(fault).__mro__}
    if names & _NEVER_PASSES:
        return False
    if isinstance(fault, OSError) or names & _LOST_LINE:
        return True
    return _may_pass(fault.__cause__, depth + 1)


def _said(why):
    return f"{type(why).__name__}: {why}" if isinstance(why, BaseException) else str(why)


def _again(after):
    return "" if after is None else f"; it is made again in {after:g} s"


async def _called(work):
    result = work()
    return await result if isawaitable(result) else result


class _Want:
    """``cancelled`` is set when nobody needs it any more."""

    def __init__(self, kernel, number):
        self._kernel, self._want = kernel, number
        self.cancelled = asyncio.Event()
        self._task = None

    def start(self, work, patience=5.0):
        """Have ``work`` do it in a task that ends when this is cancelled: a coroutine, or a
        function that is called in that task and may be ``async``.

        A fault of it is reported. ``patience``: so many seconds after that the kernel goes on
        without work that does not end.
        """
        self._task = self._kernel._start(self, self._made(work), patience)
        if self.cancelled.is_set():
            self._task.cancel()

    def _made(self, work):
        """The coroutine of it."""
        if callable(work):
            return _called(work)
        if asyncio.iscoroutine(work):
            return work
        raise TypeError(f"start takes a coroutine or a function, not {type(work).__name__}")

    def _cancel(self):
        self.cancelled.set()
        if self._task is not None:
            self._task.cancel()

    def _answer(self, answer, why=None):
        """``why``: what a request failed of, or why it is not made."""
        self._kernel._answer(self._want, answer, why)

    def _ended(self, task):
        """The work is over."""
        if task.cancelled():
            fault, how, content = None, "stopped", None
        elif (fault := task.exception()) is not None:
            how, content = "error", _said(fault)
        else:
            how, content = "ok", self._brought(task.result())
            if content is None and self.cancelled.is_set():
                how = "stopped"
        was_open = self._kernel._over(self._want, how, content, _may_pass(fault), fault)
        needs = was_open and not self.cancelled.is_set()
        if needs and fault is not None and (what := self._what()) is not None:
            self._kernel._work_failed(what, fault)

    def _brought(self, result):
        """What the kernel hears of the result of the work."""

    def _what(self):
        """What it is about, for one who hears that the work for it has failed. None for a request,
        whose failure is told by itself.
        """


class AskModel(_Want):
    """Ask the model for the next answer.

    ``messages``: the conversation, a new list each time. ``new_input``: something was said since
    the last request. ``half_answer``: the last message is half an answer that is to go on. With
    ``retry`` there is none: half an answer is taken back, and the request made again as it was.

    The end of a call in the background comes as a message with the role ``user`` too: it has a
    ``sender``, a ``call_id`` and ``how`` it ended, and the user's have none. The answer to a call
    that failed has ``how`` too, such as ``error``, or ``lost`` when the program ended while it
    ran.
    """

    __match_args__ = ("messages",)

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self.line = one.line
        self.new_input, self.half_answer = one.new_input, one.half_answer
        self._request = one.request

    @property
    def messages(self):
        return self.line[:]

    def answer(self, piece):
        """The next piece: a text, or a ``ToolCall``, about which ``MayCall`` asks then."""
        kind = core.ModelCalled if isinstance(piece, ToolCall) else core.ModelSaid
        self._kernel.step(kind(self._request, piece))

    async def answer_all(self, pieces):
        """Take every piece of an async generator, and then the end.

        A fault of it comes out of here for you to catch. One that you let pass within ``start``
        ends the request, and ``TurnOver`` says why.
        """
        async with aclosing(pieces):
            async for piece in pieces:
                self.answer(piece)
        self.end()

    def end(self, *, instead=None, ask_again=False):
        """The answer is whole. ``instead`` replaces its text; ``ask_again``: ask once more."""
        self._answer(core.ModelDone(self._request, instead, ask_again))

    def fail(self, why, *, temporary=None, instead=None):
        """The request failed. ``temporary``: it may pass, and with ``retry`` it is made again;
        without it ``why`` says so, when that is an exception. ``instead`` replaces its words.
        """
        if temporary is None:
            temporary = isinstance(why, BaseException) and _may_pass(why)
        self._answer(core.ModelFailed(self._request, temporary, instead), why)

    def refuse(self, why=None, *, suspend=False):
        """The model is not asked and the turn ends. ``suspend``: it goes on in a later one."""
        how = "suspended" if suspend else "refused"
        self._answer(core.ModelNotAsked(self._request, how), why)

    def skip(self):
        """The model is not asked, for nothing is left to do: the turn ends as ``ok``."""
        self._answer(core.ModelNotAsked(self._request, "ok"))


class MayCall(_Want):
    """The model wants to call ``name``: may it, and how?

    Until this is decided the answer of the model is not over: what it wrote behind the call waits,
    and so does whatever is put meanwhile. Whoever wants to talk on while a person thinks lets the
    call ``run()`` at once and asks that person inside the tool.
    """

    __match_args__ = ("name", "args")

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self.id, self.name, self.args = one.tool_call.id, one.tool_call.name, one.tool_call.args
        self.extra = one.tool_call.extra
        self._question = one.question

    def run(
        self,
        name=None,
        args=None,
        *,
        ordered=False,
        background=False,
        notify=True,
        after=(),
    ):
        """It runs, perhaps as another one. What the model wrote behind it waits for this.

        ``ordered``: not beside other such calls of the answer. ``after``: the ids of earlier calls
        of the answer that it waits for. ``background``: the turn goes on
        without it. ``notify``: the model hears of its end then.
        """
        args = self.args if args is None else args
        self._decide(Run(name or self.name, args, ordered, background, notify, list(after)))

    def refuse(self, why):
        """It does not run, and the model reads why."""
        self._decide(Refuse(why))

    def _decide(self, decision):
        self._answer(core.CallDecided(self._question, decision))

    def _what(self):
        return f"the decision about the tool {self.name}"


class CallTool(_Want):
    """Run this: ``start({"look": look})`` does, with a function for each name.

    ``id`` is what the model calls it, and stays. ``call`` is its number while this program runs;
    a program that goes on with it later has another one.
    """

    __match_args__ = ("name", "args")

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self.call, self.id = one.call, one.id
        self.name, self.args = one.run.name, one.run.args

    def start(self, work, patience=5.0):
        """Have ``work`` do it: a coroutine, a function without arguments, or a dict of all tools.

        Of a dict the function with this ``name`` is called with ``args``, and may be ``async``.
        All of it happens in a task: the model reads of a name that is not there, of arguments that
        do not fit and of whatever the function raises, and may try once more. So the short way
        ``start(tools)`` is the safe one: with ``start(tools[name](**args))`` a wrong name raises
        in the loop that reads the wants, and ends it.

        A tool that is told to stop may catch ``CancelledError`` and return how far it came: that
        is the result then, and ``how`` is ``stopped``. ``patience`` is as for the other wants.
        """
        super().start(work, patience)

    def _made(self, work):
        return self._from(work) if isinstance(work, Mapping) else super()._made(work)

    async def _from(self, tools):
        if self.name not in tools:
            there = ", ".join(map(str, tools)) or "none"
            raise LookupError(f"there is no tool {self.name!r}; there are: {there}")
        args = self.args or {}
        if not isinstance(args, Mapping):
            raise TypeError(f"the arguments of {self.name} have no names: {args!r}")
        return await _called(lambda: tools[self.name](**args))

    def done(self, content):
        self._report(content, "ok")

    def fail(self, why):
        self._report(why, "error")

    def stopped(self, content=None):
        """It was stopped. ``content`` says how far it came; without one ``halfway_text`` does."""
        if content is None:
            self._kernel._over(self._want, "stopped", None, False, None)
        else:
            self._report(content, "stopped")

    def _report(self, content, how):
        try:
            self._answer(core.ToolResult(self.call, content, how))
        except ValueError:  # no content that can be kept
            self._answer(core.ToolResult(self.call, str(content), how))

    def _brought(self, result):
        return result

    def _what(self):
        return f"the tool {self.name}"


class ChooseEvents(_Want):
    """Which of these ``events`` does the agent take in now? With ``choose``.

    ``at``: ``idle``, when no turn runs; ``running``, when a person has spoken while calls run;
    ``calls``, when those of an answer are over and the model is asked next; ``end``, when the
    turn would end. Each event has ``content``, ``sender``, ``tag``, which is what ``put``
    returned, ``kind`` and ``when``, and ``how`` when it is the end of a call.
    """

    __match_args__ = ("at", "events")

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self._number = one.ticket
        self.at, self.events = one.at, one.events

    def take(self, *events):
        """These, in this order. The others wait on, and have no effect until they are taken."""
        self._answer(core.EventsChosen(self._number, [one.event for one in events]))

    def _what(self):
        return "the choice of events"


class ComposeMessages(_Want):
    """Make the messages of these ``events``. With ``compose``.

    ``now_in_background``: the calls that went there, each of which needs a text.
    ``cut_requests``: what a stop left unfinished. ``busy``: the turn had something to do besides.
    """

    __match_args__ = ("events",)

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self._number = one.ticket
        self.events, self.now_in_background = one.events, one.now_in_background
        self.cut_requests, self.busy = one.cut_requests, one.busy

    def write(self, *messages, background_texts=(), drop_events=False, also=(), ask_anyway=False):
        """One message for all events, or one for each.

        ``also``: events that still wait, as ``put`` returned them, and that stand in the messages
        too.

        ``drop_events``: they say nothing and get none. Then the model is asked only if the
        conversation owes an answer, or with ``ask_anyway``.
        """
        texts = list(background_texts)
        more = {"also": list(also), "ask_anyway": ask_anyway}
        one = core.MessagesComposed(self._number, list(messages), texts, drop_events, **more)
        self._answer(one)

    def _what(self):
        return "the making of messages"


class WrapUpTurn(_Want):
    """The turn is about to end so. ``background``: its calls that go on. With ``wrap_up``."""

    __match_args__ = ("how",)

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self._number = one.ticket
        self.how, self.background = one.how, one.background

    def done(self):
        """Now it may end."""
        self._answer(core.TurnWrappedUp(self._number))

    def _what(self):
        return "the end of a turn"


class WaitForModel(_Want):
    """The service of the model does not answer, for a program that waits itself: with ``wait``.
    ``retry`` does it for you.

    With ``start(asyncio.sleep(10))`` the model is asked again after that.
    """

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self._request = one.request

    def over(self, why="time"):
        """Ask the model again. ``why``: time, new_model, or gave_up, which ends the turn."""
        self._answer(core.WaitOver(self._request, why))

    def _what(self):
        return "the wait for the model"


class TurnOver:
    """The turn has ended: ok, stopped, failed, refused or suspended.

    ``why``: what it failed of, or why the model was not asked; else None. ``fault``: the exception
    of that, if it was one.
    """

    __match_args__ = ("how", "why")

    def __init__(self, how, why=None, fault=None):
        self.how, self.why, self.fault = how, why, fault

    def __repr__(self):
        return f"TurnOver({self.how!r}{'' if self.why is None else f', {self.why!r}'})"


class RequestFailed(NamedTuple):
    """A request to the model has failed, for its service or for a fault of the program.

    ``again``: it is made again after so many seconds; None when the turn fails, or when
    ``WaitForModel`` comes. ``fault``: the exception, if it was one. When half an answer was taken
    back, ``AnswerTakenBack`` says so before.
    """

    why: str
    again: float | None
    fault: BaseException | None = None


class WorkFailed(NamedTuple):
    """The work that another want was started with has raised ``fault``. ``what`` says which one,
    such as ``the tool look``, whose fault the model reads too.
    """

    what: str
    why: str
    fault: BaseException


class RunningCall(NamedTuple):
    """A call that runs, or waits for its turn. ``call`` is its number while this program runs,
    ``id`` what the model calls it, which stays.
    """

    call: int
    id: str
    name: str


_WANTS = {
    core.AskModel: AskModel,
    core.MayCall: MayCall,
    core.CallTool: CallTool,
    core.ChooseEvents: ChooseEvents,
    core.ComposeMessages: ComposeMessages,
    core.WrapUpTurn: WrapUpTurn,
    core.WaitForModel: WaitForModel,
}


class Kernel:
    """One agent: what happens goes in, and ``async for`` gives what it wants.

    With a ``session`` everything is written under ``name``, and it goes on where that name
    stands. ``rerun(run)``: whether a call without a result is called again then, such as a
    question to the user, also one that runs in the background; the model hears that the others
    were lost. Without ``start`` it hears so with the next turn, and an unfinished turn does
    not go on by itself.

    ``on_notice(one)`` gets what may be shown besides: ``TurnBegan``, ``CallWaits``,
    ``CallInBackground``, ``EventSettled``, ``LineSwitched``, ``AnswerTakenBack``,
    ``RequestFailed``, ``WorkFailed``, and ``RowsNotCommitted`` when the disk refuses. The last
    three are written to the log too, with the traceback of what is no fault of a service. When
    the disk has refused, no call begins whose row is not on disk, and
    it is tried again after a while, or at once with ``commit_again()``.
    ``skip_commit()`` goes on without, and with ``skip_commits`` that is always so; the rows go to
    the disk when it takes them again.

    ``retry=True`` asks the model again when it does not answer and that may pass, such as after a
    dropped connection: after 1 s, 2 s, 4 s and so on, for ten minutes, or as a ``Retry`` says. A
    word of the user ends the wait at once, and so does ``stop``. Without it the turn fails.

    ``options`` are those of ``Core``. With ``compose``, ``wrap_up``, ``wait`` or ``choose``
    the wants ``ComposeMessages``, ``WrapUpTurn``, ``WaitForModel`` and ``ChooseEvents`` come too.
    """

    def __init__(
        self,
        session=None,
        name="agent",
        *,
        rerun=None,
        on_notice=None,
        start=True,
        skip_commits=False,
        retry=False,
        **options,
    ):
        if retry:
            retry = Retry() if retry is True else Retry(*retry)
            options["wait"] = True
        if session is None:
            self._core = core.Core(**options)
        else:
            point = session.resume_point(name)
            for one in point.open_calls:
                one.rerun = rerun is not None and rerun(one.run)
            self._core = core.Core(point, session.writer(name), **options)
        self.session, self.name = session, name
        self._on_notice = on_notice or (lambda one: None)
        self._host = Host(self._core, skip_commits, retry or None)
        self._wants, self._open, self._tasks = asyncio.Queue(), {}, set()
        self._left, self._drains, self._ended = deque(), False, False
        self._turns, self._refused, self._quiet = set(), None, asyncio.Event()
        self._fault = None  # what the last request failed of
        self._host.start() if start else self._host.step()
        self._do()

    # ── what is there ──

    @property
    def line(self):
        """The conversation as it stands now."""
        return self._core.line

    @property
    def last_answer(self):
        """What the model has said last. None when something else stands at the end, such as the
        user's own message after a failure.
        """
        line = self.line
        return line[-1].content if len(line) and line[-1].role == "assistant" else None

    @property
    def in_turn(self):
        """Whether a turn runs. Without one, calls may still run: see ``open_calls``."""
        return self._core.in_turn

    @property
    def open_calls(self):
        """The calls that run or wait, each a ``RunningCall``."""
        return [RunningCall(*one) for one in self._core.open_calls]

    @property
    def commit_error(self):
        """Why the session is not on disk, when the last try failed, or None."""
        return self._refused

    @property
    def waiting_events(self):
        """What no turn has taken yet, as the values that ``put`` returned."""
        return self._core.waiting_events

    # ── what happens ──

    def put(self, content, sender="user", **how):
        """Something came in. What is returned can be awaited: how its turn ended, or
        ``suspended`` when the kernel was closed or killed before. It is there as soon as the turn
        is over, perhaps before the loop has come to its ``TurnOver``.

        ``how``: ``own_turn``, ``first``, ``wakes`` and ``kind``, as ``Event`` has them.
        """
        over = self._turn()
        self.step(core.Event(content, sender, tag=over, **how))
        return over

    def stop(self, call=None):
        """End the turn, but not its calls in the background, which ``stop_all`` ends too; or end
        only ``call``.

        Every call moves to the background when the user speaks while it runs. Those that go on come
        back, and each can be given to ``stop``. ``call`` is such a ``RunningCall``, a ``CallTool``,
        its number, or the id that the model gave it and that a message has as ``call_id``. One that
        is over needs nothing.
        """
        self.step(*([core.StopTurn()] if call is None else map(core.StopCall, self._meant(call))))
        return [one for one in self.open_calls if not self._host.stops(one.call)]

    def stop_all(self):
        """End the turn and every call. The model reads of their ends with the next message and is
        not asked because of them. What was put and no turn has taken waits on.
        """
        self.step(core.StopAll())

    def drop(self, *events, stop=False):
        """Take back what ``put`` returned, if no turn has it. ``stop``: else stop that turn."""
        self.step(*[core.DropEvent(one, stop) for one in events])

    def to_background(self, *calls):
        """The turn waits for these calls no longer, each as ``stop`` takes it; without any, for
        none.
        """
        meant = [no for one in calls or self.open_calls for no in self._meant(one)]
        self.step(*map(core.MoveToBackground, meant))

    def _meant(self, call):
        """The numbers of the open calls that are meant."""
        if isinstance(call, str):
            return [one.call for one in self.open_calls if one.id == call]
        number = call[0] if isinstance(call, tuple) else getattr(call, "call", call)
        if not isinstance(number, int):
            raise TypeError(f"no call: {call!r}")
        return [one.call for one in self.open_calls if one.call == number]

    def switch(
        self,
        line,
        content=None,
        sender="user",
        *,
        ask_again=False,
        any_origin=False,
        keep_turn=False,
    ):
        """Go on with another line, one that was grown from the present one.

        With ``content`` that is said there at once, before everything that waits; what is
        returned can be awaited then. With ``ask_again`` its end is answered once more.
        ``any_origin``: whatever line it was grown from. ``keep_turn``: the running turn goes on,
        whatever the line ends with.
        """
        switch = core.SwitchLine(line, any_origin, keep_turn)
        if content is None:
            self.step(switch, *([core.AskAgain()] if ask_again else []))
            return None
        over = self._turn()
        self.step(switch, core.Event(content, sender, tag=over, first=True))
        return over

    def commit_again(self):
        """Try now to put on disk what it has refused."""
        self._host.commit_again()
        self._do()

    def skip_commit(self):
        """Go on although some rows are not on disk. They go there with the next commit."""
        self._host.skip_commit()
        self._do()

    def add(self, role, content):
        """Put a message behind the line while no turn runs, such as a system prompt."""
        self._core.add(role, content)

    def step(self, *inputs):
        """Anything else that happened, all of it in one moment."""
        if self._ended:
            return
        try:
            self._host.step(*inputs)
        finally:  # what stood before something that does not fit holds
            self._do()

    async def all_done(self):
        """Wait until nothing runs any more: no turn, and no call in the background."""
        await self._quiet.wait()

    async def close(self, patience=5.0):
        """End everything that runs, write it down, and free the name for another kernel.

        Raises ``OSError`` when the disk refuses. The rows are in the session still, whose
        ``commit`` can try again.
        """
        self.step(core.Close(stop=True))
        with suppress(asyncio.TimeoutError):
            await asyncio.wait_for(self.all_done(), patience)
        self._end()
        if (writer := self._core.writer) is not None:
            try:
                await asyncio.to_thread(writer.commit)
            finally:
                writer.close()

    def kill(self):
        """Leave everything as it is, as the end of the program would. The name is free, and so is
        the file of the session when nobody else here writes to it.
        """
        self._end()
        if (writer := self._core.writer) is not None:
            writer.close()

    def _end(self):
        self._ended = True
        self._host.kill()
        for task in self._tasks:
            task.cancel()
        for over in list(self._turns):
            if not over.done():
                over.set_result("suspended")
        self._quiet.set()
        self._wants.put_nowait(None)

    # ── what it wants ──

    def __aiter__(self):
        return self

    async def __anext__(self):
        while (want := await self._wants.get()) is not None and not self._ended:
            if isinstance(want, _Want):
                if want.cancelled.is_set():
                    continue
                self._host.taken(want._want)
            return want
        self._wants.put_nowait(None)
        raise StopAsyncIteration

    def _do(self):
        """What a step wants comes behind what the steps before it wanted."""
        self._left.extend(self._host.acts())
        if self._drains:
            return
        self._drains = True
        try:
            while self._left:
                self._carry(*self._left.popleft())
        finally:
            self._drains = False

    def _carry(self, act, *what):
        match act, *what:
            case "over", how, why:
                self._wants.put_nowait(TurnOver(how, why, why and self._fault))
                self._fault = None
            case "give", number, one:
                want = self._open[number] = _WANTS[type(one)](self, number, one)
                self._wants.put_nowait(want)
            case "cancel", number:
                if (want := self._open.pop(number, None)) is not None:
                    want._cancel()
            case "commit", up_to:
                self._task(self._commit(up_to), lambda task: None)
            case "refused", up_to, again:
                self._on_notice(core.RowsNotCommitted(up_to, str(self._refused)))
                if again is not None:
                    self._wake(*again)
            case "failed", why, again:
                after = None
                if again is not None:
                    self._wake(*again)
                    after = again[1]
                fault = self._fault
                trace = None if _may_pass(fault) else fault
                _log.warning("the request failed: %s%s", why, _again(after), exc_info=trace)
                self._on_notice(RequestFailed(why, after, fault))
            case "wake", timer, after:
                self._wake(timer, after)
            case "tell", core.EventSettled(tag=over, how=how) as one:
                if isinstance(over, asyncio.Future) and not over.done():
                    over.set_result(how)
                self._on_notice(one)
            case "tell", one:
                self._on_notice(one)
            case "quiet", is_quiet:
                self._quiet.set() if is_quiet else self._quiet.clear()

    def _turn(self):
        """A future for how the turn of an event ends."""
        over = asyncio.get_running_loop().create_future()
        if self._ended:
            over.set_result("suspended")
        else:
            self._turns.add(over)
            over.add_done_callback(self._turns.discard)
        return over

    def _wake(self, timer, after):
        asyncio.get_running_loop().call_later(after, self._woke, timer)

    def _woke(self, timer):
        self._host.woke(timer)
        self._do()

    async def _commit(self, up_to):
        try:
            on_disk = await asyncio.to_thread(self._core.writer.commit, up_to)
        except OSError as fault:
            if self._ended:
                return
            if self._refused is None:
                _log.error("the session cannot be written: %s", fault)
            self._refused = fault
            self._host.not_committed(up_to)
        else:
            self._refused = None
            self._host.committed(on_disk)
        self._do()

    def _answer(self, number, answer, why):
        try:
            if why is not None:
                self._because(number, _said(why), why if isinstance(why, BaseException) else None)
            was_open = self._host.answer(number, answer)
            if was_open:
                self._open.pop(number, None)
        finally:
            self._do()

    def _because(self, number, why, fault):
        """A request fails, or is not made."""
        if isinstance(self._open.get(number), AskModel):
            self._host.because(number, why)
            self._fault = fault

    def _work_failed(self, what, fault):
        _log.warning("%s failed: %s", what, _said(fault), exc_info=fault)
        self._on_notice(WorkFailed(what, _said(fault), fault))

    def _over(self, number, how, content, temporary, fault):
        """The work of a want has ended. Whether nobody had answered it."""
        if how == "error":
            self._because(number, str(content), fault)
        self._open.pop(number, None)
        try:
            was_open = self._host.ended(number, how, content, temporary)
        except ValueError:  # no content that can be kept
            was_open = self._host.ended(number, how, str(content), temporary)
        self._do()
        return was_open

    def _start(self, want, work, patience):
        self._host.started(want._want, patience)
        task = self._task(work, want._ended)
        self._do()
        return task

    def _task(self, work, ended):
        task = asyncio.create_task(work)
        self._tasks.add(task)

        def is_over(task):
            self._tasks.discard(task)
            if not self._ended:
                ended(task)
            elif not task.cancelled():
                task.exception()  # nobody else will look at it

        task.add_done_callback(is_over)
        return task
