//! What a decision leads to.

use crate::creature::queue::QueuedEvent;
use crate::creature::vocab::{Boundary, CallEnd, CallNo, RequestNo, TicketNo, TurnEnd, Work};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// The turn takes these events, and these calls go on in the background.
    Compose {
        ticket: TicketNo,
        events: Vec<u64>,
        now_in_background: Vec<CallNo>,
        cut_requests: Vec<u64>,
        busy: bool,
    },
    /// Which of these does it take?
    Choose {
        ticket: TicketNo,
        at: Boundary,
        events: Vec<QueuedEvent>,
    },
    TurnBegan,
    AskModel {
        request: RequestNo,
        new_input: bool,
        half_answer: bool,
    },
    /// What the model has said becomes a message.
    CloseAnswer,
    WaitForModel(RequestNo),
    Start(CallNo),
    CallWaits {
        call: CallNo,
        behind: CallNo,
    },
    CallInBackground {
        call: CallNo,
        still_blocks: bool,
    },
    Cancel(Work),
    /// The call is stopped and was never started.
    NeverRan(CallNo),
    /// The conversation gets the answer to this call.
    Answer {
        call: CallNo,
        how: CallEnd,
    },
    /// The end of a call in the background waits as this event.
    Reports {
        event: u64,
        call: CallNo,
        how: CallEnd,
    },
    WrapUp {
        ticket: TicketNo,
        how: TurnEnd,
        background: Vec<CallNo>,
    },
    TurnOver(TurnEnd),
    /// Which requests a stop left unfinished has changed.
    Cut,
    /// Nobody has to care for this event any more.
    Settle {
        event: u64,
        how: TurnEnd,
    },
}
