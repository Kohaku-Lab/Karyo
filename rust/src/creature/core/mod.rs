//! The course of a turn: something happened, what is to be done now?
//!
//! It joins [`queue`](crate::creature::queue), [`calls`](crate::creature::calls) and
//! [`conversation`](crate::creature::conversation), and writes to a
//! [`Recorder`](crate::creature::protocol::Recorder). It knows no session.

mod acts;
mod asking;
mod check;
mod course;
mod cut;
mod events;
mod keeping;
mod lines;
mod step;
mod talk;
#[cfg(test)]
mod tests;

pub use check::Misuse;
pub use step::{Core, Options, Texts, Wants};
