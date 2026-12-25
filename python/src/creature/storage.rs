//! Storages for Python, and storages written in Python.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

use super::faults::os_error;
use karyo::creature::storage::{Item, MemoryStorage, Storage, StorageError};
use karyo_vault::VaultStorage;

/// A session that lives as long as the program.
#[pyclass(name = "MemoryStorage", module = "karyo.creature", frozen)]
pub(crate) struct PyMemoryStorage(Arc<MemoryStorage>);

#[pymethods]
impl PyMemoryStorage {
    #[new]
    fn new() -> Self {
        PyMemoryStorage(Arc::default())
    }
}

/// A session in one KohakuVault file.
#[pyclass(name = "VaultStorage", module = "karyo.creature", frozen)]
pub(crate) struct PyVaultStorage(Arc<VaultStorage>);

#[pymethods]
impl PyVaultStorage {
    #[new]
    fn new(py: Python<'_>, path: std::path::PathBuf) -> PyResult<Self> {
        let path = path.to_string_lossy().into_owned();
        Ok(PyVaultStorage(Arc::new(
            py.allow_threads(|| VaultStorage::open(&path))
                .map_err(os_error)?,
        )))
    }
}

/// Any object with `write(rows, states)`, `rows(after)` and `state(name, key)`.
struct Own(PyObject);

type Row = (u64, String, Vec<u8>);

impl Storage for Own {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        Python::with_gil(|py| {
            let (mut rows, mut states) = (Vec::new(), Vec::new());
            for item in batch {
                match *item {
                    Item::Row { no, name, bytes } => rows.push((no, name, PyBytes::new(py, bytes))),
                    Item::State { name, key, bytes } => {
                        states.push((name, key, PyBytes::new(py, bytes)));
                    }
                }
            }
            self.0
                .call_method1(py, "write", (rows, states))
                .map(drop)
                .map_err(why)
        })
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        // All are read first, so that `each` waits for nobody.
        let read = |py: Python<'_>| -> PyResult<Vec<Row>> {
            let rows = self.0.call_method1(py, "rows", (after,))?;
            let all = rows.bind(py).try_iter()?;
            all.map(|row| row?.downcast::<PyTuple>()?.extract())
                .collect()
        };
        for (no, name, bytes) in Python::with_gil(read).map_err(why)? {
            each(no, &name, &bytes);
        }
        Ok(())
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        Python::with_gil(|py| self.0.call_method1(py, "state", (name, key))?.extract(py))
            .map_err(why)
    }
}

fn why(fault: PyErr) -> StorageError {
    StorageError(fault.to_string())
}

/// The storage behind a Python object; without one a session lives in memory.
pub(crate) fn storage_of(one: Option<Bound<'_, PyAny>>) -> Arc<dyn Storage> {
    let Some(one) = one else {
        return Arc::new(MemoryStorage::default());
    };
    if let Ok(memory) = one.downcast::<PyMemoryStorage>() {
        return memory.get().0.clone();
    }
    if let Ok(vault) = one.downcast::<PyVaultStorage>() {
        return vault.get().0.clone();
    }
    Arc::new(Own(one.unbind()))
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyVaultStorage>()?;
    module.add_class::<PyMemoryStorage>()
}
