//! What the rows of an agent say, and where it stands by them.

mod reading;
mod rows;
mod writer;

pub use reading::{blocks, content, content_row};
pub use writer::{NameTaken, Writer};
