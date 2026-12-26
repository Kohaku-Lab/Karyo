"""The kernel for asyncio: ``async for want in kernel`` gives what it wants, one after the other.

The kernel holds the course of a turn. Whoever reads its wants carries them to a model or a tool
and brings back what came of them.
"""

import asyncio
import logging
from collections import deque
from contextlib import aclosing, suppress

from karyo._native import Host
from karyo.creature import core
from karyo.creature.core import Refuse, Run, ToolCall

_log = logging.getLogger(__name__)


class _Want:
    """``cancelled`` is set when nobody needs it any more."""

    def __init__(self, kernel, number):
        self._kernel, self._want = kernel, number
        self.cancelled = asyncio.Event()
        self._task = None

    def start(self, work, patience=5.0):
        """Have ``work``, a coroutine, do it in a task that ends when this is cancelled.

        A fault of it is reported. ``patience``: so many seconds after that the kernel goes on
        without work that does not end.
        """
        self._task = self._kernel._start(self, work, patience)
        if self.cancelled.is_set():
            self._task.cancel()

    def _cancel(self):
        self.cancelled.set()
        if self._task is not None:
            self._task.cancel()

    def _answer(self, answer):
        """Whether the kernel still waited for one."""
        return self._kernel._answer(self._want, answer)

    def _ended(self, task):
        """The work is over."""
        if task.cancelled():
            fault, how, content = None, "stopped", None
        elif (fault := task.exception()) is not None:
            how, content = "error", f"{type(fault).__name__}: {fault}"
        else:
            how, content = "ok", self._brought(task.result())
        if self._kernel._over(self._want, how, content, isinstance(fault, OSError)):
            self._told(how, fault)

    def _brought(self, result):
        """What the kernel hears of the result of the work."""

    def _told(self, how, fault):
        """The want has ended with its work, and nobody had answered it."""


class AskModel(_Want):
    """Ask the model for the next answer.

    ``messages``: the conversation, a new list each time. ``new_input``: something was said since
    the last request. ``half_answer``: the last message is half an answer that is to go on.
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
        """Take every piece of an async generator, and then the end."""
        async with aclosing(pieces):
            async for piece in pieces:
                self.answer(piece)
        self.end()

    def end(self, *, instead=None, ask_again=False):
        """The answer is whole. ``instead`` replaces its text; ``ask_again``: ask once more."""
        self._answer(core.ModelDone(self._request, instead, ask_again))

    def fail(self, why, *, temporary=False, instead=None):
        """The request failed. ``temporary``: waiting may help. ``instead`` replaces its words."""
        if self._answer(core.ModelFailed(self._request, temporary, instead)):
            _log.warning("the model did not answer: %s", why)

    def refuse(self, why=None, *, suspend=False):
        """The model is not asked and the turn ends. ``suspend``: it goes on in a later one."""
        how = "suspended" if suspend else "refused"
        if self._answer(core.ModelNotAsked(self._request, how)) and why is not None:
            _log.info("the model is not asked: %s", why)

    def skip(self):
        """The model is not asked, for nothing is left to do: the turn ends as ``ok``."""
        self._answer(core.ModelNotAsked(self._request, "ok"))

    def _told(self, how, fault):
        if how != "ok":
            why = "its work was cancelled" if fault is None else fault
            _log.warning("the model did not answer: %s", why)


class MayCall(_Want):
    """The model wants to call ``name``: may it, and how?"""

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


class CallTool(_Want):
    """Run this. ``id`` is what the model calls it."""

    __match_args__ = ("name", "args")

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self.call, self.id = one.call, one.id
        self.name, self.args = one.run.name, one.run.args

    def done(self, content):
        self._report(content, "ok")

    def fail(self, why):
        self._report(why, "error")

    def stopped(self, content="[stopped]"):
        self._report(content, "stopped")

    def _report(self, content, how):
        try:
            self._answer(core.ToolResult(self.call, content, how))
        except ValueError:  # no content that can be kept
            self._answer(core.ToolResult(self.call, str(content), how))

    def _brought(self, result):
        return result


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

    def _told(self, how, fault):
        if fault is not None:
            _log.error("the end of a turn: %s: %s", type(fault).__name__, fault)


class WaitForModel(_Want):
    """The service of the model does not answer. With ``wait``.

    With ``start(asyncio.sleep(10))`` the model is asked again after that.
    """

    def __init__(self, kernel, number, one):
        super().__init__(kernel, number)
        self._request = one.request

    def over(self, why="time"):
        """Ask the model again. ``why``: time, new_model, or gave_up, which ends the turn."""
        self._answer(core.WaitOver(self._request, why))

    def _told(self, how, fault):
        if fault is not None:
            _log.error("while waiting for the model: %s: %s", type(fault).__name__, fault)


class TurnOver:
    """The turn has ended: ok, stopped, failed, refused or suspended."""

    __match_args__ = ("how",)

    def __init__(self, how):
        self.how = how

    def __repr__(self):
        return f"TurnOver({self.how!r})"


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
    ``CallInBackground``, ``EventSettled``, ``LineSwitched``, and ``RowsNotCommitted`` when the
    disk refuses. Then no call begins whose row is not on disk, and it is tried again after a
    while, or at once with ``commit_again()``.
    ``skip_commit()`` goes on without, and with ``skip_commits`` that is always so; the rows go to
    the disk when it takes them again.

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
        **options,
    ):
        if session is None:
            self._core = core.Core(**options)
        else:
            point = session.resume_point(name)
            for one in point.open_calls:
                one.rerun = rerun is not None and rerun(one.run)
            self._core = core.Core(point, session.writer(name), **options)
        self.session, self.name = session, name
        self._on_notice = on_notice or (lambda one: None)
        self._host = Host(self._core, skip_commits)
        self._wants, self._open, self._tasks = asyncio.Queue(), {}, set()
        self._left, self._drains, self._ended = deque(), False, False
        self._turns, self._refused, self._quiet = set(), None, asyncio.Event()
        self._host.start() if start else self._host.step()
        self._do()

    # ── what is there ──

    @property
    def line(self):
        """The conversation as it stands now."""
        return self._core.line

    @property
    def in_turn(self):
        """Whether a turn runs. Without one, calls may still run: see ``open_calls``."""
        return self._core.in_turn

    @property
    def open_calls(self):
        """The calls that run or wait: number, id and name."""
        return self._core.open_calls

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
        ``suspended`` when the kernel was closed or killed before.

        ``how``: ``own_turn``, ``first``, ``wakes`` and ``kind``, as ``Event`` has them.
        """
        over = self._turn()
        self.step(core.Event(content, sender, tag=over, **how))
        return over

    def stop(self, call=None):
        """End the turn, or only this call."""
        self.step(core.StopTurn() if call is None else core.StopCall(call))

    def drop(self, *events, stop=False):
        """Take back what ``put`` returned, if no turn has it. ``stop``: else stop that turn."""
        self.step(*[core.DropEvent(one, stop) for one in events])

    def to_background(self, *calls):
        """The turn waits for these calls no longer, by their numbers; without any, for none."""
        if not calls:
            calls = [number for number, *_ in self.open_calls]
        self.step(*[core.MoveToBackground(call) for call in calls])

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
        self.kill()
        if (writer := self._core.writer) is not None:
            try:
                await asyncio.to_thread(writer.commit)
            finally:
                writer.close()

    def kill(self):
        """Leave everything as it is, as the end of the program would."""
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
            case "give", _, core.TurnOver(how=how):
                self._wants.put_nowait(TurnOver(how))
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

    def _answer(self, number, answer):
        try:
            was_open = self._host.answer(number, answer)
            if was_open:
                self._open.pop(number, None)
        finally:
            self._do()
        return was_open

    def _over(self, number, how, content, temporary):
        """The work of a want has ended. Whether nobody had answered it."""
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
