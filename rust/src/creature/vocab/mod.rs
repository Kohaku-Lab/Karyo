//! Numbers and names, which all parts use. It uses none of them.

mod names;
mod pack;
#[cfg(test)]
pub(crate) mod testing;

pub(crate) use names::names;
pub use names::{
    Boundary, CallEnd, CallNo, Decision, EventKind, Named, QuestionNo, RequestNo, RowNo, Run,
    StopFor, Tag, TicketNo, ToolCall, TurnEnd, WaitEnd, When, Work,
};
pub use pack::{Packer, Reader, Value};

/// What a message, a call or a result says. The kernel carries it and never looks inside.
pub trait Content: Clone {
    /// Take in the next piece of an answer, or give it back when it is something else and
    /// stands by itself, such as text behind a thought.
    fn append(&mut self, more: Self) -> Result<(), Self>;
    /// The same with a few words in front, such as who says it.
    fn headed(&self, head: &str) -> Self;
    /// Add it to `to` as one value of MessagePack.
    fn pack(&self, to: &mut Vec<u8>);
    fn unpack(from: &[u8]) -> Option<Self>;
}

/// A program whose model, tools and people only speak in text needs no type of its own.
impl Content for String {
    fn append(&mut self, more: Self) -> Result<(), Self> {
        self.push_str(&more);
        Ok(())
    }

    fn headed(&self, head: &str) -> Self {
        format!("{head} {self}")
    }

    fn pack(&self, to: &mut Vec<u8>) {
        Packer(to).str(self);
    }

    fn unpack(from: &[u8]) -> Option<Self> {
        Reader(from).str().map(str::to_string)
    }
}
