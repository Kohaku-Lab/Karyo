//! The decisions of a turn, over numbers alone. What they say is the matter of the core.

mod act;
mod opening;
mod rounds;
mod running;
mod state;
mod stop;

pub(super) use act::Act;
pub(super) use state::{Course, Phase};
pub(super) use stop::Stops;
