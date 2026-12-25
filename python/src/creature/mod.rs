//! One agent for Python. Each file is one part.

use pyo3::prelude::*;

mod calls;
mod conversation;
mod core;
mod faults;
mod protocol;
mod queue;
mod session;
mod storage;
mod vocab;

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    vocab::add(module)?;
    protocol::add(module)?;
    queue::add(module)?;
    calls::add(module)?;
    conversation::add(module)?;
    storage::add(module)?;
    session::add(module)?;
    core::add(module)
}
