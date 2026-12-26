//! Sessions, writers and resume points for Python.
//!
//! Whoever asks the storage lets go of the interpreter first, so that nobody holds one of the
//! two while waiting for the other.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use super::conversation::PyLine;
use super::faults::{os_error, value_error};
use super::storage::storage_of;
use super::vocab::{plain, PyContent, Run as PyRun};
use karyo::creature::protocol::{Recorder, ResumePoint, Row};
use karyo::creature::session::{blocks, content, content_row, NoWriter, Session, Writer};
use karyo::creature::storage::StorageError;
use karyo::creature::vocab::{Named, Reader, RowNo};

/// The types of rows that a core writes.
const TAKEN: [&str; 9] = [
    "event",
    "events_dropped",
    "requests_cut",
    "message",
    "line",
    "call",
    "call_ended",
    "turn_began",
    "turn_over",
];

#[pyclass(name = "Session", module = "karyo.creature", frozen)]
pub(crate) struct PySession(Session);

impl PySession {
    /// The contents that messages among `found` say without having them, by their rows.
    fn words(
        &self,
        name: Option<&str>,
        after: RowNo,
        found: &[(RowNo, String, Vec<u8>)],
    ) -> Result<HashMap<RowNo, Vec<u8>>, StorageError> {
        let wanted: HashSet<RowNo> = found
            .iter()
            .filter_map(|(.., bytes)| content_row(bytes))
            .collect();
        let mut words = HashMap::new();
        let mut look = |no, _: &str, bytes: &[u8]| {
            if wanted.contains(&no) {
                words.extend(content(bytes).map(|bytes| (no, bytes.to_vec())));
            }
        };
        found
            .iter()
            .for_each(|(no, name, bytes)| look(*no, name, bytes));
        // Some may stand before the first row that was asked for.
        if let Some(first) = wanted.iter().min().filter(|first| **first <= after) {
            self.0.rows(name, first - 1, &mut look)?;
        }
        Ok(words)
    }
}

#[pymethods]
impl PySession {
    /// `storage`: `MemoryStorage`, `VaultStorage`, or an object with `write(rows, states)`, `rows(after)`
    /// and `state(name, key)`.
    #[new]
    #[pyo3(signature = (storage = None))]
    fn new(py: Python<'_>, storage: Option<Bound<'_, PyAny>>) -> PyResult<Self> {
        let storage = storage_of(storage);
        Ok(PySession(
            py.allow_threads(|| Session::open(storage))
                .map_err(os_error)?,
        ))
    }

    /// The one writer of this name. Raises `OSError` when another program writes to the session.
    fn writer(&self, py: Python<'_>, name: &str) -> PyResult<PyWriter> {
        let writer = py.allow_threads(|| self.0.writer(name));
        let writer = writer.map_err(|why| match why {
            NoWriter::Storage(why) => os_error(why),
            taken => value_error(taken),
        })?;
        let writer = Arc::new(Mutex::new(Some(writer)));
        Ok(PyWriter { writer, session: self.0.clone() })
    }

    /// Put on disk what waits, at least up to a row. It may wait; other threads go on.
    #[pyo3(signature = (up_to = 0))]
    fn commit(&self, py: Python<'_>, up_to: u64) -> PyResult<u64> {
        py.allow_threads(|| self.0.commit(up_to)).map_err(os_error)
    }

    /// Every row behind `after`, as a dict with its fields, its number `row`, the name of its
    /// `writer` and its `type`. A message always has all that it says as its `content`, also when
    /// it has it from its `content_row`, or in `blocks`.
    #[pyo3(signature = (name = None, after = 0))]
    fn rows<'py>(
        &self,
        py: Python<'py>,
        name: Option<&str>,
        after: u64,
    ) -> PyResult<Vec<Bound<'py, PyDict>>> {
        let (found, words) = py
            .allow_threads(|| {
                let mut found: Vec<(u64, String, Vec<u8>)> = Vec::new();
                let mut each = |no, name: &str, bytes: &[u8]| {
                    found.push((no, name.to_string(), bytes.to_vec()));
                };
                self.0.rows(name, after, &mut each)?;
                let words = self.words(name, after, &found)?;
                Ok::<_, StorageError>((found, words))
            })
            .map_err(os_error)?;
        let mut rows = Vec::with_capacity(found.len());
        for (no, name, bytes) in found {
            let row = PyDict::new(py);
            if let Some(facts) = plain(py, &mut Reader(&bytes)) {
                let facts = facts.bind(py).downcast::<PyDict>()?;
                if let Some(content) = content_row(&bytes).and_then(|row| words.get(&row)) {
                    facts.set_item("content", plain(py, &mut Reader(content)))?;
                }
                let blocks: Option<Vec<PyContent>> = blocks(&bytes);
                if let Some(content) = blocks.and_then(PyContent::joined) {
                    facts.set_item("content", content.object(py))?;
                }
                let kind = facts.get_item("type")?;
                let is_own = kind.is_some_and(|kind| {
                    kind.extract::<&str>()
                        .is_ok_and(|kind| !TAKEN.contains(&kind))
                });
                match facts.get_item("content")? {
                    Some(own) if is_own => row.update(own.downcast::<PyDict>()?.as_mapping())?,
                    _ => {}
                }
                if is_own {
                    facts.del_item("content")?;
                }
                row.update(facts.as_mapping())?;
            }
            row.set_item("row", no)?;
            row.set_item("writer", name)?;
            rows.push(row);
        }
        Ok(rows)
    }

    /// The names that have written, in the order of their first rows.
    fn names(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        py.allow_threads(|| self.0.names()).map_err(os_error)
    }

    /// Where to go on with this name, by its rows.
    fn resume_point(&self, py: Python<'_>, name: &str) -> PyResult<PyResumePoint> {
        PyResumePoint::new(
            py,
            py.allow_threads(|| self.0.resume_point(name))
                .map_err(os_error)?,
        )
    }

    /// The value that this name has set for a key.
    fn get(&self, py: Python<'_>, name: &str, key: &str) -> PyResult<Option<PyObject>> {
        let found: Option<PyContent> = py
            .allow_threads(|| self.0.get(name, key))
            .map_err(os_error)?;
        Ok(found.map(|content| content.object(py)))
    }
}

/// One who writes into a session. A core writes with it, and others may do so too.
#[pyclass(name = "Writer", module = "karyo.creature", frozen)]
#[derive(Clone)]
pub(crate) struct PyWriter {
    /// None once it is closed.
    writer: Arc<Mutex<Option<Writer>>>,
    session: Session,
}

impl PyWriter {
    fn with(&self, write: impl FnOnce(&mut Writer) -> RowNo) -> RowNo {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        writer.as_mut().map_or(0, write)
    }
}

impl Recorder<PyContent> for PyWriter {
    fn row(&mut self, row: Row<'_, PyContent>) -> RowNo {
        self.with(|writer| writer.row(row))
    }
}

#[pymethods]
impl PyWriter {
    /// Write a row of a type of your own, with any fields. Returns its number; `commit` puts it
    /// on disk.
    #[pyo3(name = "write", signature = (r#type, /, **fields))]
    fn write_own(&self, r#type: &str, fields: Option<Bound<'_, PyDict>>) -> PyResult<u64> {
        let kind = r#type;
        if TAKEN.contains(&kind) {
            return Err(PyValueError::new_err(format!("rows of the type {kind:?} are of a core")));
        }
        let content = match fields {
            Some(fields) => {
                for name in ["row", "writer", "type"] {
                    if fields.contains(name)? {
                        let why = format!("every row has a field {name:?} already");
                        return Err(PyValueError::new_err(why));
                    }
                }
                fields.extract()?
            }
            None => PyContent::nothing(),
        };
        Ok(self.with(|writer| writer.row(Row::Other { kind, content: &content })))
    }

    /// Keep a value that replaces the last one of this key.
    fn set(&self, key: &str, value: PyContent) -> u64 {
        self.with(|writer| writer.set(key, &value))
    }

    /// The same as `commit` of the session.
    #[pyo3(signature = (up_to = 0))]
    fn commit(&self, py: Python<'_>, up_to: u64) -> PyResult<u64> {
        py.allow_threads(|| self.session.commit(up_to))
            .map_err(os_error)
    }

    /// Write no more: the name is free for another writer.
    fn close(&self) {
        self.writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

/// An event, or the end of a call, that no message holds.
#[pyclass(name = "UnreadEvent", module = "karyo.creature", get_all)]
pub(crate) struct PyUnreadEvent {
    row: u64,
    content: PyObject,
    sender: String,
    kind: &'static str,
    /// How the call ended, if it is the end of one.
    how: Option<&'static str>,
    /// Any value that names the event afterwards.
    #[pyo3(set)]
    pub tag: Option<PyObject>,
}

/// A call without a result. `rerun`: call it again and wait for its answer.
#[pyclass(name = "OpenCall", module = "karyo.creature", get_all)]
pub(crate) struct PyOpenCall {
    row: u64,
    run: Py<PyRun>,
    /// Whether it ran in the background. Its end is an event then.
    background: bool,
    #[pyo3(set)]
    pub rerun: bool,
}

/// Where to go on with a name. What is set in `unread_events` and `open_calls` counts when a core begins with it.
#[pyclass(name = "ResumePoint", module = "karyo.creature", frozen)]
pub(crate) struct PyResumePoint {
    pub point: ResumePoint<PyContent>,
    #[pyo3(get)]
    pub unread_events: Vec<Py<PyUnreadEvent>>,
    #[pyo3(get)]
    pub open_calls: Vec<Py<PyOpenCall>>,
}

impl PyResumePoint {
    fn new(py: Python<'_>, point: ResumePoint<PyContent>) -> PyResult<Self> {
        let unread_events = point.unread_events.iter().map(|one| {
            let (sender, kind) = (one.sender.clone(), one.kind.name());
            let how = one.call.map(|(_, how)| how.name());
            let content = one.content.object(py);
            Py::new(py, PyUnreadEvent { row: one.row, content, sender, kind, how, tag: None })
        });
        let unread_events = unread_events.collect::<PyResult<_>>()?;
        let open_calls = point.open_calls.iter().map(|one| {
            let run = PyRun::of(py, one.run.clone())?;
            Py::new(
                py,
                PyOpenCall { row: one.row, run, background: one.background, rerun: one.rerun },
            )
        });
        let open_calls = open_calls.collect::<PyResult<_>>()?;
        Ok(PyResumePoint { point, unread_events, open_calls })
    }
}

#[pymethods]
impl PyResumePoint {
    #[getter]
    fn line(&self) -> PyLine {
        PyLine::of(self.point.line.clone())
    }

    /// The requests that a stop left unfinished and that the model has yet to hear of.
    #[getter]
    fn cut_requests(&self, py: Python<'_>) -> Vec<PyObject> {
        self.point
            .cut_requests
            .iter()
            .map(|(_, one)| one.object(py))
            .collect()
    }

    /// The names of calls that ran in the background, and whose end nobody saw.
    #[getter]
    fn lost_calls(&self) -> Vec<String> {
        let beside = self.point.open_calls.iter().filter(|one| one.background);
        beside.map(|one| one.name.clone()).collect()
    }
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PySession>()?;
    module.add_class::<PyWriter>()?;
    module.add_class::<PyResumePoint>()?;
    module.add_class::<PyUnreadEvent>()?;
    module.add_class::<PyOpenCall>()
}
