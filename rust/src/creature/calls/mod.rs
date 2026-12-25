//! The calls of a model: which runs when, who waits for whom, and that each is answered once.

mod call;
mod ends;
mod order;
#[cfg(test)]
mod tests;

pub use call::{Call, Stage, WaitedBy};
pub use order::{Calls, Started};
