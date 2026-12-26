from collections.abc import Iterable, Sequence
from os import PathLike
from typing import Any, Protocol, SupportsIndex

# Text, numbers, bytes, None, and lists and dicts of them; or an object of your own whose
# method ``__content__()`` gives one of these. A session keeps what it gives.
Content = Any

class Misuse(Exception):
    """What was reported cannot have happened, and changed nothing. ``at``: which thing of the
    step it was, counted from 0. ``wants``: those of the things before it.
    """

    at: int
    wants: list[Any]

# ── a call ──

class ToolCall:
    """A call as the model wrote it. ``id``: empty for one that stands in the text of the answer;
    its end comes with ``ComposeMessages``."""

    id: str
    name: str
    args: Content
    extra: Content
    def __init__(self, id: str, name: str, args: Content, extra: Content = None) -> None: ...

class Run:
    """A call as it runs."""

    name: str
    args: Content
    ordered: bool
    background: bool
    notify: bool
    after: list[str]
    def __init__(
        self,
        name: str,
        args: Content,
        ordered: bool = False,
        background: bool = False,
        notify: bool = True,
        after: Sequence[str] = ...,
    ) -> None: ...

class Refuse:
    """Why a call does not run."""

    why: Content
    def __init__(self, why: Content) -> None: ...

# ── what goes into a core ──

class Event:
    """An event. ``kind``: person, drive, startup or other. Without ``wakes`` it opens no turn."""

    content: Content
    sender: str
    tag: Any
    kind: str | None
    own_turn: bool
    first: bool
    wakes: bool
    def __init__(
        self,
        content: Content,
        sender: str = "user",
        tag: Any = None,
        kind: str | None = None,
        own_turn: bool = False,
        first: bool = False,
        wakes: bool = True,
    ) -> None: ...

class AskAgain:
    """Answer the end of the line once more."""

    def __init__(self) -> None: ...

class WakeFor:
    """Events that came with ``wakes=False`` open a turn now."""

    tags: list[Any]
    def __init__(self, tags: list[Any]) -> None: ...

class DontWakeFor:
    """These open no turn; the next one takes them along."""

    tags: list[Any]
    def __init__(self, tags: list[Any]) -> None: ...

class DropEvent:
    """Drop the event if no turn has it. ``stop_turn``: when one has it, stop that turn."""

    tag: Any
    stop_turn: bool
    def __init__(self, tag: Any, stop_turn: bool = False) -> None: ...

class ModelSaid:
    """The next piece of the answer."""

    request: int
    content: Content
    def __init__(self, request: int, content: Content) -> None: ...

class ModelCalled:
    """The model wrote a call. ``decision`` is a ``Run`` or a ``Refuse``. Without it the core asks
    with ``MayCall``, and what comes behind waits for that.
    """

    request: int
    tool_call: ToolCall
    decision: Run | Refuse | None
    def __init__(
        self, request: int, tool_call: ToolCall, decision: Run | Refuse | None = None
    ) -> None: ...

class CallDecided:
    """What becomes of the call of a ``MayCall``: a ``Run`` or a ``Refuse``."""

    question: int
    decision: Run | Refuse
    def __init__(self, question: int, decision: Run | Refuse) -> None: ...

class ModelDone:
    """The answer is whole."""

    request: int
    instead: Content
    ask_again: bool
    def __init__(self, request: int, instead: Content = None, ask_again: bool = False) -> None: ...

class ModelFailed:
    """The request failed. ``temporary``: waiting may help. ``instead`` replaces what was said.
    ``forget``: what was said is taken back, when no call stands in it.
    """

    request: int
    temporary: bool
    instead: Content
    forget: bool
    def __init__(
        self,
        request: int,
        temporary: bool = False,
        instead: Content = None,
        forget: bool = False,
    ) -> None: ...

class ModelNotAsked:
    """The turn ends so: ok when there is nothing left to do, refused, failed, or suspended when it
    goes on in a later one.
    """

    request: int
    how: str
    def __init__(self, request: int, how: str = "refused") -> None: ...

class ToolResult:
    """``how``: ok, error, stopped or ignored_stop."""

    call: int
    content: Content
    how: str
    def __init__(self, call: int, content: Content, how: str = "ok") -> None: ...

class MessagesComposed:
    """``messages`` for the events of a ``ComposeMessages``, ``background_texts`` for the calls that
    are in the background now. ``drop_events``: the events say nothing and get no message.
    ``also``: the tags of events that still waited and that these messages hold too.
    ``ask_anyway``: the model is asked also when no message was written.
    """

    ticket: int
    messages: list[Content]
    background_texts: list[Content]
    drop_events: bool
    also: list[Any]
    ask_anyway: bool
    def __init__(
        self,
        ticket: int,
        messages: list[Content],
        background_texts: list[Content] = ...,
        drop_events: bool = False,
        also: Sequence[Any] = ...,
        ask_anyway: bool = False,
    ) -> None: ...

class EventsChosen:
    """The answer to a ``ChooseEvents``: the events that are taken in, in this order."""

    ticket: int
    events: list[int]
    def __init__(self, ticket: int, events: Sequence[int] = ...) -> None: ...

class TurnWrappedUp:
    ticket: int
    def __init__(self, ticket: int) -> None: ...

class RowsCommitted:
    up_to: int
    def __init__(self, up_to: int) -> None: ...

class RowsNotCommitted:
    """The disk refused, and ``why``. Calls wait until ``CommitAgain`` or ``SkipCommit``."""

    up_to: int
    why: str
    def __init__(self, up_to: int, why: str = "") -> None: ...

class CommitAgain:
    """Try again to put on disk what it refused."""

    def __init__(self) -> None: ...

class SkipCommit:
    """Go on although these rows are not on disk. They go there with the next commit."""

    def __init__(self) -> None: ...

class WaitOver:
    """``why``: time, person, new_model or gave_up."""

    request: int
    why: str
    def __init__(self, request: int, why: str = "time") -> None: ...

class StopTurn:
    """``for_event``: the tag of an event that the turn makes way for. ``for_waiting``: the same for
    all that waits. ``not_needed``: nobody waits for the result.
    """

    for_event: Any
    for_waiting: bool
    not_needed: bool
    def __init__(
        self, for_event: Any = None, for_waiting: bool = False, not_needed: bool = False
    ) -> None: ...

class StopCall:
    call: int
    def __init__(self, call: int) -> None: ...

class StopAll:
    """Stop the turn and every call, those in the background too. The model reads of their ends
    with the next turn, and is not asked because of them.
    """

    def __init__(self) -> None: ...

class MoveToBackground:
    call: int
    def __init__(self, call: int) -> None: ...

class UnblockBehind:
    """The calls behind this one wait no longer."""

    call: int
    def __init__(self, call: int) -> None: ...

class SwitchLine:
    """Go on with this line: one that was grown from the present one, or with ``any_origin`` any
    line. When the core has left the line it was grown from, nothing happens. A running turn goes
    on when both lines end with the same message, and always with ``keep_turn``.
    """

    line: Line
    any_origin: bool
    keep_turn: bool
    def __init__(self, line: Line, any_origin: bool = False, keep_turn: bool = False) -> None: ...

class HoldEvents:
    """No turn opens. ``let_waiting_join``: what is there may still join the running one."""

    let_waiting_join: bool
    def __init__(self, let_waiting_join: bool = False) -> None: ...

class ReleaseEvents:
    def __init__(self) -> None: ...

class PauseTurns:
    """Turns wait until ``ResumeTurns``; the running one goes on."""

    def __init__(self) -> None: ...

class ResumeTurns:
    def __init__(self) -> None: ...

class Close:
    stop: bool
    def __init__(self, stop: bool = False) -> None: ...

# ── what a core wants ──

class AskModel:
    """Send the line to the model. ``new_input``: something was said since the last request.
    ``half_answer``: the line ends with half an answer, which goes on.
    """

    request: int
    line: Line
    new_input: bool
    half_answer: bool
    def __init__(self, request: int, line: Line, new_input: bool, half_answer: bool) -> None: ...

class MayCall:
    """May this call run, and how?"""

    question: int
    tool_call: ToolCall
    def __init__(self, question: int, tool_call: ToolCall) -> None: ...

class CallTool:
    """Run this. ``id`` is what the model calls it."""

    call: int
    id: str
    run: Run
    def __init__(self, call: int, id: str, run: Run) -> None: ...

class Cancel:
    """End a request, a call or a wait, or take back a question about a call."""

    request: int | None
    call: int | None
    wait: int | None
    question: int | None
    def __init__(
        self,
        request: int | None = None,
        call: int | None = None,
        wait: int | None = None,
        question: int | None = None,
    ) -> None: ...

class ComposeMessages:
    """Make the messages of these events, and the texts of the calls that are in the background now.
    ``cut_requests``: what a stop left unfinished.
    """

    ticket: int
    events: list[TurnEvent]
    now_in_background: list[int]
    cut_requests: list[Content]
    busy: bool
    def __init__(
        self,
        ticket: int,
        events: list[TurnEvent],
        now_in_background: list[int],
        cut_requests: list[Content],
        busy: bool,
    ) -> None: ...

class WaitingEvent:
    """An event that no turn has taken. ``event``: its number, for ``EventsChosen``.

    ``when``: shared, own_turn or no_wake.
    """

    event: int
    content: Content
    sender: str
    tag: Any
    call: int | None
    how: str | None
    kind: str
    when: str
    def __init__(
        self,
        event: int,
        content: Content,
        sender: str,
        tag: Any,
        call: int | None,
        how: str | None,
        kind: str,
        when: str,
    ) -> None: ...

class ChooseEvents:
    """Which of these are taken in here? What is not chosen waits on.

    ``at``: idle, when no turn runs; running, when a person has spoken while calls run, which go
    on in the background if something is taken; calls, when those of an answer are over and the
    model is asked next; end, when the turn would end.
    """

    ticket: int
    at: str
    events: list[WaitingEvent]
    def __init__(self, ticket: int, at: str, events: list[WaitingEvent]) -> None: ...

class CommitRows:
    """Have the rows up to this one written."""

    up_to: int
    def __init__(self, up_to: int) -> None: ...

class WrapUpTurn:
    """The turn is about to end. ``background``: calls in the background that have not ended."""

    ticket: int
    how: str
    background: list[int]
    def __init__(self, ticket: int, how: str, background: list[int]) -> None: ...

class WaitForModel:
    """Wait for the service of the model."""

    request: int
    def __init__(self, request: int) -> None: ...

class TurnBegan:
    def __init__(self) -> None: ...

class CallWaits:
    call: int
    behind: int
    def __init__(self, call: int, behind: int) -> None: ...

class CallInBackground:
    """A call goes on in the background. ``still_blocks``: those behind it still wait."""

    call: int
    still_blocks: bool
    def __init__(self, call: int, still_blocks: bool) -> None: ...

class TurnOver:
    how: str
    def __init__(self, how: str) -> None: ...

class EventSettled:
    """The turn that took the event ``tag`` has ended."""

    tag: Any
    how: str
    def __init__(self, tag: Any, how: str) -> None: ...

class LineSwitched:
    """Another line is in use."""

    line: int
    def __init__(self, line: int) -> None: ...

class AnswerTakenBack:
    """What the model has said in this request was taken back, as before the request is made
    again. It stands nowhere any more: a screen that shows it takes it away.
    """

    request: int
    def __init__(self, request: int) -> None: ...

class TurnEvent:
    """An event as a turn takes it. ``call`` and ``how``: the end of a call, whose name is
    ``sender``.
    """

    content: Content
    sender: str
    tag: Any
    call: int | None
    how: str | None
    def __init__(
        self,
        content: Content,
        sender: str,
        tag: Any = None,
        call: int | None = None,
        how: str | None = None,
    ) -> None: ...

# ── the parts ──

class Core:
    def __init__(
        self,
        resume: ResumePoint | None = None,
        writer: Writer | None = None,
        *,
        compose: bool = False,
        wrap_up: bool = False,
        wait: bool = False,
        choose: bool = False,
        background_on_message: bool = True,
        retry_on_message: bool = True,
        background_text: Content = None,
        stopped_text: Content = None,
        halfway_text: Content = None,
        lost_text: Content = None,
    ) -> None: ...
    @classmethod
    def open(cls, session: Session, name: str, **options: Any) -> Core: ...
    def start(self) -> list[Any]: ...
    def step(self, *inputs: Any) -> list[Any]: ...
    def add(
        self,
        role: str,
        content: Content = None,
        calls: Sequence[ToolCall] = ...,
        tool_call_id: str | None = None,
    ) -> None: ...
    @property
    def line(self) -> Line: ...
    @property
    def writer(self) -> Writer | None: ...
    @property
    def in_turn(self) -> bool: ...
    @property
    def waiting_events(self) -> list[Any]: ...
    @property
    def open_calls(self) -> list[tuple[int, str, str]]: ...

class Queue:
    def __init__(self) -> None: ...
    def put(
        self,
        content: Content,
        sender: str = "user",
        kind: str | None = None,
        own_turn: bool = False,
        first: bool = False,
        wakes: bool = True,
    ) -> Event: ...
    def claim(self) -> list[Event]: ...
    def claim_more(self) -> list[Event]: ...
    def open_next_with(self, event: Event) -> bool: ...
    def wake_for(self, *events: Event) -> None: ...
    def dont_wake_for(self, *events: Event) -> None: ...
    def remove(self, *events: Event) -> list[Event]: ...
    def waiting(self) -> list[Event]: ...
    def __len__(self) -> int: ...

class Calls:
    def __init__(self) -> None: ...
    def add(
        self,
        answer: int = 0,
        *,
        ordered: bool = False,
        notify: bool = True,
        refused: bool = False,
        after: Sequence[int] = ...,
    ) -> int: ...
    def start_ready(self, answer: int = 0) -> tuple[list[int], list[tuple[int, int]]]: ...
    def move_to_background(self, call: int, unblock: bool = True) -> None: ...
    def unblock_behind(self, call: int) -> None: ...
    def end(self, call: int, how: str = "ok") -> bool: ...
    def is_waiting(self, call: int) -> bool: ...
    def take_ended(self) -> list[tuple[int, str]]: ...
    @property
    def blocks_turn(self) -> bool: ...

class Message:
    """It never changes. ``changed`` gives another one that still counts as the same: calls belong
    to it, and a turn goes on when it stands in the place of the old one."""

    def __init__(
        self,
        role: str,
        content: Content = None,
        calls: Sequence[ToolCall] = ...,
        tool_call_id: str | None = None,
        source_rows: Sequence[int] = ...,
        *,
        blocks: Sequence[Any] = ...,
    ) -> None: ...
    def changed(
        self, *, content: Content = None, calls: Sequence[ToolCall] | None = None
    ) -> Message: ...
    def is_same(self, other: Message) -> bool: ...
    @property
    def blocks(self) -> list[Any]: ...
    @property
    def role(self) -> str: ...
    @property
    def content(self) -> Content: ...
    @property
    def calls(self) -> list[ToolCall]: ...
    @property
    def call_rows(self) -> list[int]: ...
    @property
    def tool_call_id(self) -> str | None: ...
    @property
    def sender(self) -> str | None: ...
    @property
    def how(self) -> str | None: ...
    @property
    def call_id(self) -> str | None: ...
    @property
    def source_rows(self) -> list[int]: ...

class Line:
    """A list of messages that only grows."""

    def __init__(self) -> None: ...
    def add(
        self,
        role: str,
        content: Content = None,
        calls: Sequence[ToolCall] = ...,
        tool_call_id: str | None = None,
    ) -> None: ...
    def grow(self, *pieces: slice | Message) -> Line: ...
    @property
    def row(self) -> int: ...
    @property
    def open_calls(self) -> list[str]: ...
    def __len__(self) -> int: ...
    def __getitem__(self, at: SupportsIndex | slice) -> Any: ...

class Storage(Protocol):
    """What a session asks of a storage of your own. Not a class of the module."""

    def write(
        self, rows: list[tuple[int, str, bytes]], states: list[tuple[str, str, bytes]]
    ) -> None:
        """All of it is on disk when this returns, or none of it and it raises."""

    def rows(self, after: int) -> Iterable[tuple[int, str, bytes]]: ...
    def state(self, name: str, key: str) -> bytes | None: ...

class MemoryStorage:
    def __init__(self) -> None: ...

class FileStorage:
    """One file that only grows, which Rust and Node read too. What was committed is on the disk
    itself, also when the power fails. One program at a time writes to it."""

    def __init__(self, path: str | PathLike[str]) -> None: ...
    def write(
        self, rows: Sequence[tuple[int, str, bytes]], states: Sequence[tuple[str, str, bytes]]
    ) -> None: ...
    def rows(self, after: int = 0) -> list[tuple[int, str, bytes]]: ...
    def state(self, name: str, key: str) -> bytes | None: ...

class VaultStorage:
    """One KohakuVault file. One program at a time writes a session to it, which `lock=False` leaves
    to yours."""

    def __init__(self, path: str | PathLike[str], *, lock: bool = True) -> None: ...

class Session:
    def __init__(
        self, storage: MemoryStorage | FileStorage | VaultStorage | Storage | None = None
    ) -> None: ...
    def writer(self, name: str) -> Writer: ...
    def commit(self, up_to: int = 0) -> int: ...
    def rows(self, name: str | None = None, after: int = 0) -> list[dict[str, Any]]: ...
    def names(self) -> list[str]: ...
    def resume_point(self, name: str) -> ResumePoint: ...
    def get(self, name: str, key: str) -> Content: ...

class Writer:
    def write(self, type: str, /, **fields: Content) -> int: ...
    def set(self, key: str, value: Content) -> int: ...
    def commit(self, up_to: int = 0) -> int: ...
    def close(self) -> None: ...

class ResumePoint:
    @property
    def line(self) -> Line: ...
    @property
    def unread_events(self) -> list[UnreadEvent]: ...
    @property
    def open_calls(self) -> list[OpenCall]: ...
    @property
    def lost_calls(self) -> list[str]: ...
    @property
    def cut_requests(self) -> list[Content]: ...

class UnreadEvent:
    row: int
    content: Content
    sender: str
    kind: str
    how: str | None
    tag: Any

class OpenCall:
    row: int
    run: Run
    background: bool
    rerun: bool

class Host:
    """The stepped part of ``Kernel``: which wants are open, and what follows when their work ends.

    It is no part of the public face.
    """

    commits: bool
    def __init__(
        self,
        core: Core,
        skips_commits: bool,
        retry: tuple[float, float, float] | None = None,
    ) -> None: ...
    def start(self) -> None: ...
    def step(self, *inputs: Any) -> None: ...
    def answer(self, no: int, input: Any) -> bool: ...
    def taken(self, no: int) -> None: ...
    def started(self, no: int, patience: float) -> None: ...
    def because(self, no: int, why: str) -> None: ...
    def stops(self, call: int) -> bool: ...
    def ended(
        self, no: int, how: str, content: Content = None, temporary: bool = False
    ) -> bool: ...
    def woke(self, timer: int) -> None: ...
    def committed(self, up_to: int) -> None: ...
    def not_committed(self, up_to: int) -> None: ...
    def commit_again(self) -> None: ...
    def skip_commit(self) -> None: ...
    def kill(self) -> None: ...
    def acts(self) -> list[tuple[Any, ...]]: ...
