//! Events that wait, and which of them a turn may take. It knows of nothing else.

mod claim;
mod line;
#[cfg(test)]
mod tests;

pub use claim::JoinLimits;
pub use line::{Queue, QueuedEvent};
