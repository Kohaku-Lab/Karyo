//! What goes into a core, what comes out, and what is written down of it.

mod input;
mod resume;
mod row;
mod want;

pub use input::Input;
pub use resume::{HalfAnswer, OpenCall, ResumePoint, UnreadEvent};
pub use row::{NoRecorder, Row};
pub use want::{Notice, TurnEvent, WaitingEvent, Want};

use crate::creature::vocab::{Content, RowNo};

/// Where rows go. It keeps them in their order and waits for nothing.
pub trait Recorder<C: Content> {
    /// The number of the row; 0 when it is not kept.
    fn row(&mut self, row: Row<'_, C>) -> RowNo;
}
