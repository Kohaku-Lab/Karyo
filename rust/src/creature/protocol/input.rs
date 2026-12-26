//! What goes in.

use crate::creature::conversation::{Line, Piece};
use crate::creature::vocab::{
    CallEnd, CallNo, Decision, EventKind, QuestionNo, RequestNo, RowNo, StopFor, Tag, TicketNo,
    ToolCall, TurnEnd, WaitEnd, When,
};

/// One thing that happened.
#[derive(Clone, Debug)]
pub enum Input<C> {
    // Events.
    Event {
        tag: Tag,
        content: C,
        kind: EventKind,
        sender: String,
        when: When,
    },
    /// Answer what stands at the end of the line once more.
    AskAgain,
    /// What came for later opens a turn now.
    WakeFor(Vec<Tag>),
    /// These open no turn; the next one takes them along.
    DontWakeFor(Vec<Tag>),
    /// Drop it if no turn has it yet. `stop_turn`: when one has it, stop that turn.
    DropEvent {
        tag: Tag,
        stop_turn: bool,
    },

    // What comes of `AskModel`.
    /// The next piece. The first one says that the request has begun.
    ModelSaid {
        request: RequestNo,
        content: C,
    },
    /// A call, and what becomes of it. Without a `decision` the
    /// kernel asks with `Want::MayCall`, and what the model writes behind it waits for that.
    ModelCalled {
        request: RequestNo,
        tool_call: ToolCall<C>,
        decision: Option<Decision<C>>,
    },
    /// The answer is whole. `instead` replaces all that was said, and stands before the calls;
    /// `ask_again`: ask once more.
    ModelDone {
        request: RequestNo,
        instead: Option<C>,
        ask_again: bool,
    },
    /// The request failed. `temporary`: waiting may help. `instead` replaces what was said.
    /// `forget`: what was said is taken back, when no call stands in it.
    ModelFailed {
        request: RequestNo,
        temporary: bool,
        instead: Option<C>,
        forget: bool,
    },
    /// The model was not asked, and the turn ends so: ok when there is nothing left to do,
    /// refused, failed, or suspended when it goes on in a later one.
    ModelNotAsked {
        request: RequestNo,
        how: TurnEnd,
    },

    // What comes of the other wants.
    /// What becomes of the call of a `MayCall`.
    CallDecided {
        question: QuestionNo,
        decision: Decision<C>,
    },
    ToolResult {
        call: CallNo,
        content: C,
        how: CallEnd,
    },
    /// The messages that the events make, and a text for each call that is in the
    /// background now; that of a call without an id is not used. `drop_events`: the events say
    /// nothing and get no message. Then the model is asked only if the line owes an answer,
    /// or with `ask_anyway`.
    /// `also`: events that still waited and that these messages hold too, behind the others.
    MessagesComposed {
        ticket: TicketNo,
        messages: Vec<C>,
        background_texts: Vec<C>,
        drop_events: bool,
        also: Vec<Tag>,
        ask_anyway: bool,
    },
    /// The answer to a `ChooseEvents`: which events the turn takes in, in this order.
    EventsChosen {
        ticket: TicketNo,
        events: Vec<u64>,
    },
    TurnWrappedUp(TicketNo),
    RowsCommitted(RowNo),
    /// The disk refused. Calls that wait for these rows go on waiting until the host has said
    /// `CommitAgain` or `SkipCommit`.
    RowsNotCommitted(RowNo),
    /// Try again to put on disk what it refused.
    CommitAgain,
    /// Go on although these rows are not on disk. They go there with the next commit.
    SkipCommit,
    WaitOver {
        request: RequestNo,
        why: WaitEnd,
    },

    // What a person or the host decides.
    StopTurn(StopFor),
    StopCall(CallNo),
    /// Stop the turn and every call, those in the background too. The model reads of their ends
    /// with the next turn, and is not asked because of them.
    StopAll,
    /// This call goes on in the background from now on.
    MoveToBackground(CallNo),
    /// The calls behind this one have waited long enough for it.
    UnblockBehind(CallNo),
    /// Go on with a line made of `pieces` of `from`. When the core has left `from` meanwhile,
    /// nothing happens, unless it is `any_origin`. A running turn goes on when both lines end
    /// with the same message, and always with `keep_turn`.
    SwitchLine {
        from: Line<C>,
        pieces: Vec<Piece<C>>,
        any_origin: bool,
        keep_turn: bool,
    },
    /// No turn opens. `let_waiting_join`: what is there already may still join the running one.
    HoldEvents {
        let_waiting_join: bool,
    },
    ReleaseEvents,
    /// Turns wait until `ResumeTurns`; the running one goes on.
    PauseTurns,
    ResumeTurns,
    /// No turn opens any more. `stop`: the running one and all calls end too.
    Close {
        stop: bool,
    },
}

impl<C> Input<C> {
    /// Its name and the number it is about, for a report.
    pub fn brief(&self) -> (&'static str, u64) {
        match self {
            Input::Event { tag, .. } => ("Event", *tag),
            Input::AskAgain => ("AskAgain", 0),
            Input::WakeFor(tags) => ("WakeFor", tags.len() as u64),
            Input::DontWakeFor(tags) => ("DontWakeFor", tags.len() as u64),
            Input::DropEvent { tag, .. } => ("DropEvent", *tag),
            Input::ModelSaid { request, .. } => ("ModelSaid", *request),
            Input::ModelCalled { request, .. } => ("ModelCalled", *request),
            Input::ModelDone { request, .. } => ("ModelDone", *request),
            Input::ModelFailed { request, .. } => ("ModelFailed", *request),
            Input::ModelNotAsked { request, .. } => ("ModelNotAsked", *request),
            Input::CallDecided { question, .. } => ("CallDecided", *question),
            Input::ToolResult { call, .. } => ("ToolResult", *call),
            Input::MessagesComposed { ticket, .. } => ("MessagesComposed", *ticket),
            Input::EventsChosen { ticket, .. } => ("EventsChosen", *ticket),
            Input::TurnWrappedUp(ticket) => ("TurnWrappedUp", *ticket),
            Input::RowsCommitted(row) => ("RowsCommitted", *row),
            Input::RowsNotCommitted(row) => ("RowsNotCommitted", *row),
            Input::CommitAgain => ("CommitAgain", 0),
            Input::SkipCommit => ("SkipCommit", 0),
            Input::WaitOver { request, .. } => ("WaitOver", *request),
            Input::StopTurn(_) => ("StopTurn", 0),
            Input::StopCall(call) => ("StopCall", *call),
            Input::StopAll => ("StopAll", 0),
            Input::MoveToBackground(call) => ("MoveToBackground", *call),
            Input::UnblockBehind(call) => ("UnblockBehind", *call),
            Input::SwitchLine { from: of, .. } => ("SwitchLine", of.row()),
            Input::HoldEvents { .. } => ("HoldEvents", 0),
            Input::ReleaseEvents => ("ReleaseEvents", 0),
            Input::PauseTurns => ("PauseTurns", 0),
            Input::ResumeTurns => ("ResumeTurns", 0),
            Input::Close { .. } => ("Close", 0),
        }
    }
}
