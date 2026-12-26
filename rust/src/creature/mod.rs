//! One agent, in parts that can be used alone.
//!
//! [`core`] joins them: something happens, and it says what it wants done. [`kernel`] is that
//! with the loop around it, which most programs want. [`host`] is what the loops of all languages
//! have in common, and [`wire`] is `core` and `host` over bytes, for other languages.

pub mod calls;
pub mod conversation;
pub mod core;
pub mod host;
pub mod kernel;
pub mod packed;
pub mod protocol;
pub mod queue;
pub mod session;
pub mod storage;
pub mod vocab;
pub mod wire;

pub use kernel::{Kernel, Want};
