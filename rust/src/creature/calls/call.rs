//! The record of one call.

use crate::creature::vocab::{CallEnd, CallNo};

/// How far a call is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// It runs once this call is out of its way.
    Waiting(CallNo),
    Running,
    Ended(CallEnd),
    /// Answered as still running; its real end changes nothing.
    Abandoned,
}

/// Who waits for a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitedBy {
    /// The turn.
    Turn,
    /// Nobody; its end is an event.
    Background,
    /// No turn any more, but the conversation needs its answer before it goes on.
    Line,
    /// Nobody, and nobody hears of its end.
    Nobody,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub no: CallNo,
    /// The answer of the model that has it. Order counts within one answer.
    pub answer: u64,
    pub ordered: bool,
    /// Calls of the same answer that go before it, whether they are ordered or not.
    pub after: Vec<CallNo>,
    pub notify: bool,
    pub stage: Stage,
    pub waited_by: WaitedBy,
    /// The calls behind it need not wait for it any more.
    pub passed: bool,
}

impl Call {
    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Ended(_) | Stage::Abandoned)
    }
}
