"""The kernel for asyncio: ``async for want in kernel`` gives what it wants, one after the other.

The kernel holds the course of a turn. Whoever reads its wants carries them to a model or a tool
and brings back what came of them.
"""

import asyncio
import logging
from collections import deque
from contextlib import aclosing, suppress

from karyo.creature import core
from karyo.creature.core import Refuse, Run, ToolCall

_log = logging.getLogger(__name__)

# Seconds until a refused commit is tried again: at first, and at most.
FIRST_PAUSE, LONGEST_PAUSE = 1.0, 30.0


class _Want:
    """``cancelled`` is set when nobody needs it any more."""

    def __init__(self, kernel, key):
        self._kernel, self._key = kernel, key
        self.cancelled = asyncio.Event()
        self._given, self._task = False, None

    def start(self, work, patience=5.0):
        """Have ``work``, a coroutine, do it in a task that ends when this is cancelled.

        A fault of it is reported. ``patience``: so many seconds after that the kernel goes on
        without work that does not end.
        """
        self._patience = patience
        self._task = self._kernel._start(work, self._ended)
        if self.cancelled.is_set():
            self._cancel()

    @property
    def _is_open(self):
        """Whether the kernel still waits for an answer to it."""
        return self._key in self._kernel._at_work

    def _cancel(self):
        self.cancelled.set()
        if self._task is not None:
            self._task.cancel()
            asyncio.get_running_loop().call_later(self._patience, self._give_up)
        elif not self._given:
            self._give_up()

    def _ended(self, task):
        """The work is over."""

    def _give_up(self):
        """The work does not end, or nobody ever began it."""


class AskModel(_Want):
    """Ask the model for the next answer.

    ``messages``: the conversation, a new list each time. ``new_input``: something was said since
    the last request. ``half_answer``: the last message is half an answer that is to go on.
    """

    __match_args__ = ("messages",)

    def __init__(self, kernel, one):
        super().__init__(kernel, ("request", one.request))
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
        self._finish(core.ModelDone(self._request, instead, ask_again))

    def fail(self, why, *, temporary=False, instead=None):
        """The request failed. ``temporary``: waiting may help. ``instead`` replaces its words."""
        if self._is_open:
            _log.warning("the model did not answer: %s", why)
        self._finish(core.ModelFailed(self._request, temporary, instead))

    def refuse(self, why=None, *, suspend=False):
        """The model is not asked and the turn ends. ``suspend``: it goes on in a later one."""
        if why is not None and self._is_open:
            _log.info("the model is not asked: %s", why)
        self._finish(core.ModelNotAsked(self._request, "suspended" if suspend else "refused"))

    def skip(self):
        """The model is not asked, for nothing is left to do: the turn ends as ``ok``."""
        self._finish(core.ModelNotAsked(self._request, "ok"))

    def _finish(self, last):
        if not self._is_open:
            return
        self._kernel._is_done(self._key)
        self._kernel.step(last)

    def _ended(self, task):
        if task.cancelled():
            self.fail("its work was cancelled")
        elif (fault := task.exception()) is not None:
            self.fail(fault, temporary=isinstance(fault, OSError))
        else:
            self.end()


class MayCall(_Want):
    """The model wants to call ``name``: may it, and how?"""

    __match_args__ = ("name", "args")

    def __init__(self, kernel, one):
        super().__init__(kernel, ("question", one.question))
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
        if not self._is_open:
            return
        self._kernel._is_done(self._key)
        self._kernel.step(core.CallDecided(self._question, decision))

    def _ended(self, task):
        fault = None if task.cancelled() else task.exception()
        why = "nobody said whether it may run"
        self.refuse(why if fault is None else f"{type(fault).__name__}: {fault}")


class CallTool(_Want):
    """Run this. ``id`` is what the model calls it."""

    __match_args__ = ("name", "args")

    def __init__(self, kernel, one):
        super().__init__(kernel, ("call", one.call))
        self.call, self.id = one.call, one.id
        self.name, self.args = one.run.name, one.run.args

    def done(self, content):
        self._report(content, "ok")

    def fail(self, why):
        self._report(why, "error")

    def stopped(self, content="[stopped]"):
        self._report(content, "stopped")

    def _report(self, content, how):
        if not self._is_open:
            return
        self._kernel._is_done(self._key)
        try:
            self._kernel.step(core.ToolResult(self.call, content, how))
        except ValueError:  # no content that can be kept
            self._kernel.step(core.ToolResult(self.call, str(content), how))

    def _ended(self, task):
        if task.cancelled():
            self.stopped()
        elif (fault := task.exception()) is not None:
            self.fail(f"{type(fault).__name__}: {fault}")
        else:
            self.done(task.result())

    def _give_up(self):
        if self._task is None:
            self.stopped()
        elif not self._task.done():
            self._report("[told to stop, and still running]", "ignored_stop")


class _Ticket(_Want):
    """One of the questions that come only when an option asks for them."""

    def __init__(self, kernel, one):
        super().__init__(kernel, ("ticket", one.ticket))
        self._number = one.ticket

    def _answer(self, answer):
        if not self._is_open:
            return
        self._kernel._is_done(self._key)
        try:
            self._kernel.step(answer)
        except core.Misuse:
            self._kernel._at_work[self._key] = self  # it still waits for a right one
            raise


class ChooseEvents(_Ticket):
    """Which of these ``events`` does the agent take in now? With ``choose``.

    ``at``: ``idle``, when no turn runs; ``running``, when a person has spoken while calls run;
    ``calls``, when those of an answer are over and the model is asked next; ``end``, when the
    turn would end. Each event has ``content``, ``sender``, ``tag``, which is what ``put``
    returned, ``kind`` and ``when``, and ``how`` when it is the end of a call.
    """

    __match_args__ = ("at", "events")

    def __init__(self, kernel, one):
        super().__init__(kernel, one)
        self.at, self.events = one.at, one.events

    def take(self, *events):
        """These, in this order. The others wait on, and have no effect until they are taken."""
        self._answer(core.EventsChosen(self._number, [one.event for one in events]))


class ComposeMessages(_Ticket):
    """Make the messages of these ``events``. With ``compose``.

    ``now_in_background``: the calls that went there, each of which needs a text.
    ``cut_requests``: what a stop left unfinished. ``busy``: the turn had something to do besides.
    """

    __match_args__ = ("events",)

    def __init__(self, kernel, one):
        super().__init__(kernel, one)
        self.events, self.now_in_background = one.events, one.now_in_background
        self.cut_requests, self.busy = one.cut_requests, one.busy

    def write(self, *messages, background_texts=(), drop_events=False):
        """One message for all events, or one for each.

        ``drop_events``: they say nothing and get none. Then the model is asked only if the
        conversation owes an answer.
        """
        texts = list(background_texts)
        self._answer(core.MessagesComposed(self._number, list(messages), texts, drop_events))


class WrapUpTurn(_Ticket):
    """The turn is about to end so. ``background``: its calls that go on. With ``wrap_up``."""

    __match_args__ = ("how",)

    def __init__(self, kernel, one):
        super().__init__(kernel, one)
        self.how, self.background = one.how, one.background

    def done(self):
        """Now it may end."""
        self._answer(core.TurnWrappedUp(self._number))

    def _ended(self, task):
        if not task.cancelled() and (fault := task.exception()) is not None:
            _log.error("the end of a turn: %s: %s", type(fault).__name__, fault)
        self.done()


class WaitForModel(_Want):
    """The service of the model does not answer. With ``wait``.

    With ``start(asyncio.sleep(10))`` the model is asked again after that.
    """

    def __init__(self, kernel, one):
        super().__init__(kernel, ("wait", one.request))
        self._request = one.request

    def over(self, why="time"):
        """Ask the model again. ``why``: time, new_model, or gave_up, which ends the turn."""
        if self._is_open:
            self._kernel._is_done(self._key)
            self._kernel.step(core.WaitOver(self._request, why))

    def _ended(self, task):
        if task.cancelled():
            return
        if (fault := task.exception()) is not None:
            _log.error("while waiting for the model: %s: %s", type(fault).__name__, fault)
        self.over("time" if fault is None else "gave_up")


class TurnOver:
    """The turn has ended: ok, stopped, failed, refused or suspended."""

    __match_args__ = ("how",)

    def __init__(self, how):
        self.how = how

    def __repr__(self):
        return f"TurnOver({self.how!r})"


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

    ``on_want(want)`` gets each want in the step that wants it, for a host that needs them so. Then
    nothing comes from ``async for``.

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
        on_want=None,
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
        self._on_want = on_want
        self._wants, self._at_work, self._tasks = asyncio.Queue(), {}, set()
        self._left, self._drains, self._ended = deque(), False, False
        self._skips, self._refused, self._pause = skip_commits, None, FIRST_PAUSE
        self._quiet, self._next_try = asyncio.Event(), None
        self._take(self._core.start() if start else self._core.step())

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
        """Something came in. What is returned can be awaited: how its turn ended.

        ``how``: ``own_turn``, ``first``, ``wakes`` and ``kind``, as ``Event`` has them.
        """
        over = asyncio.get_running_loop().create_future()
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
        over = asyncio.get_running_loop().create_future()
        self.step(switch, core.Event(content, sender, tag=over, first=True))
        return over

    def commit_again(self):
        """Try now to put on disk what it has refused."""
        self._decide(core.CommitAgain())

    def skip_commit(self):
        """Go on although some rows are not on disk. They go there with the next commit."""
        self._decide(core.SkipCommit())

    def add(self, role, content):
        """Put a message behind the line while no turn runs, such as a system prompt."""
        self._core.add(role, content)

    def step(self, *inputs):
        """Anything else that happened, all of it in one moment."""
        if not self._ended:
            self._take(self._core.step(*inputs))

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
        if self._next_try is not None:
            self._next_try.cancel()
        for task in self._tasks:
            task.cancel()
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
                want._given = True
            return want
        self._wants.put_nowait(None)
        raise StopAsyncIteration

    def _give(self, want):
        if self._on_want is None:
            return self._wants.put_nowait(want)
        if isinstance(want, _Want):
            want._given = True
        self._on_want(want)

    def _take(self, wants):
        """What a step wants comes behind what the steps before it wanted."""
        self._left.extend(wants)
        if self._drains:
            return
        self._drains = True
        try:
            while self._left:
                self._carry(self._left.popleft())
        finally:
            self._drains = False
            self._look()

    def _carry(self, one):
        match one:
            case core.AskModel():
                want = self._at_work["request", one.request] = AskModel(self, one)
                self._give(want)
            case core.CallTool():
                want = self._at_work["call", one.call] = CallTool(self, one)
                self._give(want)
            case core.MayCall():
                want = self._at_work["question", one.question] = MayCall(self, one)
                self._give(want)
            case core.Cancel(call=int(call)):
                # It is at work until its end is reported.
                self._at_work["call", call]._cancel()
            case core.Cancel(request=request, question=question, wait=wait):
                key = next(
                    (kind, number)
                    for kind, number in (
                        ("request", request),
                        ("question", question),
                        ("wait", wait),
                    )
                    if number is not None
                )
                if (want := self._at_work.pop(key, None)) is not None:
                    want._cancel()
            case core.CommitRows(up_to=up_to):
                self._at_work["commit"] = up_to
                self._start(self._commit(up_to), lambda task: None)
            case core.TurnBegan():
                self._no_ticket()
                self._on_notice(one)
            case core.TurnOver(how=how):
                self._no_ticket()
                self._give(TurnOver(how))
            case core.WaitForModel():
                want = self._at_work["wait", one.request] = WaitForModel(self, one)
                self._give(want)
            case core.ComposeMessages() | core.WrapUpTurn() | core.ChooseEvents():
                self._no_ticket()
                kind = {
                    core.ComposeMessages: ComposeMessages,
                    core.WrapUpTurn: WrapUpTurn,
                    core.ChooseEvents: ChooseEvents,
                }[type(one)]
                want = self._at_work["ticket", one.ticket] = kind(self, one)
                self._give(want)
            case core.EventSettled(tag=over, how=how):
                if isinstance(over, asyncio.Future) and not over.done():
                    over.set_result(how)
                self._on_notice(one)
            case _:
                self._on_notice(one)

    async def _commit(self, up_to):
        try:
            on_disk = await asyncio.to_thread(self._core.writer.commit, up_to)
        except OSError as fault:
            self._at_work.pop("commit", None)
            if not self._ended:
                self._not_committed(up_to, fault)
            return
        self._at_work.pop("commit", None)
        self._refused, self._pause = None, FIRST_PAUSE
        self.step(core.RowsCommitted(on_disk))

    def _not_committed(self, up_to, fault):
        if self._refused is None:
            _log.error("the session cannot be written: %s", fault)
        self._refused, refused = fault, core.RowsNotCommitted(up_to, str(fault))
        self.step(refused)
        self._next_try = asyncio.get_running_loop().call_later(self._pause, self.commit_again)
        self._pause = min(self._pause * 2, LONGEST_PAUSE)
        self._on_notice(refused)
        if self._skips:
            self.skip_commit()

    def _decide(self, how):
        if self._next_try is not None:
            self._next_try.cancel()
            self._next_try = None
        self.step(how)

    def _start(self, work, ended):
        task = asyncio.create_task(work)
        self._tasks.add(task)

        def is_over(task):
            self._tasks.discard(task)
            if not self._ended:
                ended(task)
                self._look()
            elif not task.cancelled():
                task.exception()  # nobody else will look at it

        task.add_done_callback(is_over)
        return task

    def _no_ticket(self):
        """The core has gone on without an answer to its last question."""
        for key in [key for key in self._at_work if key[0] == "ticket"]:
            self._at_work.pop(key)._cancel()

    def _is_done(self, key):
        self._at_work.pop(key, None)

    def _look(self):
        """Whether anything still runs."""
        if not self._core.in_turn:
            self._no_ticket()
        works = self._at_work or self._tasks or self._core.open_calls or self._core.in_turn
        if self._ended or not works:
            self._quiet.set()
        else:
            self._quiet.clear()
