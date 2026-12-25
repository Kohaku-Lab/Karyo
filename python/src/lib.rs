//! The compiled module of the package `karyo`.

use pyo3::prelude::*;

mod creature;

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    creature::add(module)
}
