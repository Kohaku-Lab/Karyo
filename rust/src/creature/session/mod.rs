//! What several writers put down, in one order, and where each of them stands.
//!
//! `log` keeps the bytes and their numbers and knows only a [`Storage`](crate::creature::storage::Storage).
//! `agent` knows what the rows of a core say. Neither knows a core.

mod agent;
mod log;
#[cfg(test)]
mod tests;

pub use agent::{blocks, content, content_row, NameTaken, Writer};
pub use log::{Session, VERSION};
