//! A core over bytes: every input, want and row is MessagePack. The C door and the WebAssembly
//! door are this and nothing else. [The format](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md) says
//! what the bytes hold.

mod door;
mod raw;
mod read;
mod shelf;
mod write;

pub use door::{Wire, WireError, FORMAT};
pub use raw::Raw;
