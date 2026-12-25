//! Small words, which are strings in Python.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use karyo::creature::vocab::Named;

/// The word with this name. `what` it is, for a report.
pub(crate) fn small<T: Named>(what: &str, name: &str) -> PyResult<T> {
    T::named(name).ok_or_else(|| PyValueError::new_err(format!("there is no {what} {name:?}")))
}
