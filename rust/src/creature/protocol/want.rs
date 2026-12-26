//! What comes out.

use crate::creature::vocab::{
    Boundary, CallEnd, CallNo, EventKind, QuestionNo, RequestNo, RowNo, Run, Tag, TicketNo,
    ToolCall, TurnEnd, When, Work,
};

/// One thing that the kernel wants done. The list of a step is carried out in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want<C> {
    /// Send the line to the model. `new_input`: something was said since the last request.
    /// `half_answer`: the line ends with half an answer, which goes on.
    AskModel {
        request: RequestNo,
        new_input: bool,
        half_answer: bool,
    },
    /// May this call run, and how? Nothing of it is written down yet.
    MayCall {
        question: QuestionNo,
        tool_call: ToolCall<C>,
    },
    /// Run this now. Its record is on disk, unless the host goes on without. `id` is what the
    /// model calls it.
    CallTool {
        call: CallNo,
        id: String,
        run: Run<C>,
    },
    /// End this. The end of a call is reported all the same.
    Cancel(Work),
    /// The words for these events, and for calls that go on in the background. `cut_requests`:
    /// what a stop left unfinished. `busy`: the turn had something to do besides.
    ComposeMessages {
        ticket: TicketNo,
        events: Vec<TurnEvent<C>>,
        now_in_background: Vec<CallNo>,
        cut_requests: Vec<C>,
        busy: bool,
    },
    /// Which of these are taken in here? What is not chosen waits on.
    ChooseEvents {
        ticket: TicketNo,
        at: Boundary,
        events: Vec<WaitingEvent<C>>,
    },
    /// Everything up to this row is to be on disk.
    CommitRows(RowNo),
    /// The turn is about to end. `background`: calls in the background whose end the model
    /// has not heard of.
    WrapUpTurn {
        ticket: TicketNo,
        how: TurnEnd,
        background: Vec<CallNo>,
    },
    /// The service does not answer: wait, then `WaitOver`.
    WaitForModel(RequestNo),
    Tell(Notice),
}

/// An event as a turn takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnEvent<C> {
    /// None for an end of a call, and for what was there before the program began, unless the
    /// host gave it one.
    pub tag: Option<Tag>,
    /// The call that has ended, if it was one of this life of the program.
    pub call: Option<CallNo>,
    /// How it ended. None for an event that is no end of a call.
    pub how: Option<CallEnd>,
    /// Who sent it, or the name of the call.
    pub sender: String,
    pub content: C,
}

/// An event that no turn has taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingEvent<C> {
    /// Its number, for `EventsChosen`.
    pub event: u64,
    pub kind: EventKind,
    pub when: When,
    pub what: TurnEvent<C>,
}

/// What may be shown. Nobody has to answer it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    TurnBegan,
    CallWaits {
        call: CallNo,
        behind: CallNo,
    },
    /// It goes on in the background. `still_blocks`: the calls behind it still wait for it.
    CallInBackground {
        call: CallNo,
        still_blocks: bool,
    },
    TurnOver(TurnEnd),
    /// The turn that took this event has ended so.
    EventSettled {
        tag: Tag,
        how: TurnEnd,
    },
    /// Another line is in use.
    LineSwitched(RowNo),
    /// What the model has said in this request was taken back, as before the request is made
    /// again. It stands nowhere any more: a screen that shows it takes it away.
    AnswerTakenBack(RequestNo),
}
