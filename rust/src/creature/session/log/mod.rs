//! Rows and states of many writers in one order. It carries bytes and does not know what they say.

mod format;
mod numbers;

pub use format::VERSION;
pub(super) use numbers::Kept;
pub use numbers::Session;
