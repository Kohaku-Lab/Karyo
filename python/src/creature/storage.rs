//! Storages for Python, and storages written in Python.

use std::sync::Arc;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

use super::faults::os_error;
use karyo::creature::storage::{FileStorage, Item, MemoryStorage, Storage, StorageError};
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

/// A session in one KohakuVault file. While a kernel is open on it a second program that writes a
/// session there gets an `OSError`, which says who has it. `lock=False` is for a program that sees to that
/// itself; Karyo's lock is the file `<path>.lock`.
#[pyclass(name = "VaultStorage", module = "karyo.creature", frozen)]
pub(crate) struct PyVaultStorage(Arc<VaultStorage>);

#[pymethods]
impl PyVaultStorage {
    #[new]
    #[pyo3(signature = (path, *, lock = true))]
    fn new(py: Python<'_>, path: std::path::PathBuf, lock: bool) -> PyResult<Self> {
        let path = path.to_string_lossy().into_owned();
        let storage = py
            .allow_threads(|| VaultStorage::open(&path))
            .map_err(os_error)?;
        Ok(PyVaultStorage(Arc::new(match lock {
            true => storage,
            false => storage.without_lock(),
        })))
    }
}

/// A session in one file that only grows, which Rust and Node read too. What was committed is on
/// the disk itself, also when the power fails. One program at a time writes to it: while a kernel is
/// open on it another one raises `OSError`, which says who has it. When the program ends, also when it
/// is killed, the file is free.
#[pyclass(name = "FileStorage", module = "karyo.creature", frozen)]
pub(crate) struct PyFileStorage(Arc<FileStorage>);

#[pymethods]
impl PyFileStorage {
    #[new]
    fn new(py: Python<'_>, path: std::path::PathBuf) -> PyResult<Self> {
        let storage = py.allow_threads(|| FileStorage::open(path));
        Ok(PyFileStorage(Arc::new(storage.map_err(os_error)?)))
    }

    fn write(
        &self,
        py: Python<'_>,
        rows: Vec<Row>,
        states: Vec<(String, String, Vec<u8>)>,
    ) -> PyResult<()> {
        let states = states
            .iter()
            .map(|(name, key, bytes)| Item::State { name, key, bytes });
        let rows = rows
            .iter()
            .map(|(no, name, bytes)| Item::Row { no: *no, name, bytes });
        let batch: Vec<Item<'_>> = states.chain(rows).collect();
        py.allow_threads(|| self.0.write(&batch)).map_err(os_error)
    }

    #[pyo3(signature = (after = 0))]
    fn rows<'py>(
        &self,
        py: Python<'py>,
        after: u64,
    ) -> PyResult<Vec<(u64, String, Bound<'py, PyBytes>)>> {
        let read = || {
            let mut all: Vec<Row> = Vec::new();
            let mut each =
                |no, name: &str, bytes: &[u8]| all.push((no, name.into(), bytes.to_vec()));
            self.0.rows(after, &mut each).map(|()| all)
        };
        let all = py.allow_threads(read).map_err(os_error)?.into_iter();
        Ok(all
            .map(|(no, name, bytes)| (no, name, PyBytes::new(py, &bytes)))
            .collect())
    }

    fn state<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        key: &str,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        let found = self.0.state(name, key).map_err(os_error)?;
        Ok(found.map(|bytes| PyBytes::new(py, &bytes)))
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
    if let Ok(file) = one.downcast::<PyFileStorage>() {
        return file.get().0.clone();
    }
    Arc::new(Own(one.unbind()))
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyFileStorage>()?;
    module.add_class::<PyVaultStorage>()?;
    module.add_class::<PyMemoryStorage>()
}
