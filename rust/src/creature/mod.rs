//! One agent, in parts that can be used alone.
//!
//! [`core`] joins them: something happens, and it says what it wants done.

pub mod calls;
pub mod conversation;
pub mod core;
pub mod protocol;
pub mod queue;
pub mod session;
pub mod storage;
pub mod vocab;
