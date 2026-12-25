//! Messages that never change, and lines of them. Every call has its answer directly behind it.

mod line;
mod message;
mod pieces;
#[cfg(test)]
mod tests;

pub use line::{Line, LineError};
pub use message::{Block, Mark, Message, Role};
pub use pieces::{rebase, Piece};

use crate::creature::vocab::{Content, RowNo};

/// Where a line is written down. Both give the number of the row; 0 when it is not kept.
pub trait LineRecorder<C: Content> {
    /// A new line, made of pieces of `of`; 0 for the first line of all.
    fn line(&mut self, of: RowNo, pieces: &[Piece<C>]) -> RowNo;
    fn message(&mut self, line: RowNo, message: &Message<C>) -> RowNo;
}
