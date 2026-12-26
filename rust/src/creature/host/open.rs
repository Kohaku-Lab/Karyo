//! A want that waits for its answer.

use std::time::Duration;

use super::{WantNo, PATIENCE};
use crate::creature::vocab::{TicketNo, Work};

/// What the core calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Work(Work),
    /// `ComposeMessages` and `ChooseEvents`.
    Ticket(TicketNo),
    /// `WrapUpTurn`.
    End(TicketNo),
}

pub struct Open {
    pub no: WantNo,
    pub key: Key,
    /// Whether the program has it in its hands.
    pub is_given: bool,
    pub is_cancelled: bool,
    /// Whether work for it has begun and not ended.
    pub runs: bool,
    pub patience: Duration,
}

impl Open {
    pub fn new(no: WantNo, key: Key) -> Self {
        Open { no, key, is_given: false, is_cancelled: false, runs: false, patience: PATIENCE }
    }
}
