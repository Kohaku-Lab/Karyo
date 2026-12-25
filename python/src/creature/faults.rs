//! What the parts refuse, as Python raises it.

use std::fmt::Display;

use karyo::creature::storage::StorageError;
use pyo3::exceptions::{PyOSError, PyValueError};
use pyo3::PyErr;

/// Something that was given does not fit.
pub(crate) fn value_error(why: impl Display) -> PyErr {
    PyValueError::new_err(why.to_string())
}

/// The disk, or whatever keeps the bytes.
pub(crate) fn os_error(why: StorageError) -> PyErr {
    PyOSError::new_err(why.0)
}
