//! Messages and lines for Python.

use std::sync::Arc;

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyList, PySlice, PyTuple};

use super::faults::value_error;
use super::vocab::{small, PyContent, ToolCall as PyToolCall};
use karyo::creature::conversation::{rebase, Block, Line, Message, Piece, Role};
use karyo::creature::vocab::Named;

/// It never changes.
#[pyclass(name = "Message", module = "karyo.creature", frozen)]
pub(crate) struct PyMessage(Arc<Message<PyContent>>);

impl PyMessage {
    pub fn message(&self) -> Message<PyContent> {
        (*self.0).clone()
    }
}

#[pymethods]
impl PyMessage {
    #[classattr]
    fn __match_args__() -> (&'static str, &'static str) {
        ("role", "content")
    }

    /// `tool_call_id`: the call whose result it is. `source_rows`: of what it holds. `blocks`:
    /// contents and calls in their order, in the place of `content` and `calls`.
    #[new]
    #[pyo3(signature = (
        role, content = None, calls = Vec::new(), tool_call_id = None, source_rows = Vec::new(), *,
        blocks = Vec::new(),
    ))]
    pub fn new(
        py: Python<'_>,
        role: &str,
        content: Option<PyContent>,
        calls: Vec<Py<PyToolCall>>,
        tool_call_id: Option<String>,
        source_rows: Vec<u64>,
        blocks: Vec<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let role = small::<Role>("role", role)?;
        let mut calls = calls
            .iter()
            .map(|one| one.borrow(py).read(py))
            .collect::<PyResult<Vec<_>>>()?;
        let mut said: Vec<_> = content.into_iter().map(|content| (0, content)).collect();
        if !blocks.is_empty() && !(calls.is_empty() && said.is_empty()) {
            return Err(PyValueError::new_err("blocks stand in the place of content and calls"));
        }
        for one in blocks {
            match one.downcast::<PyToolCall>() {
                Ok(call) => calls.push(call.borrow().read(py)?),
                Err(_) => said.push((calls.len(), one.extract()?)),
            }
        }
        Ok(PyMessage(Arc::new(Message {
            said,
            calls,
            tool_call_id,
            source_rows,
            ..Message::empty(role)
        })))
    }

    /// The same message with another content or other calls: a turn that runs goes on when it
    /// stands in the place of this one, and calls still belong to it. The calls keep their ids.
    #[pyo3(signature = (*, content = None, calls = None))]
    fn changed(
        &self,
        py: Python<'_>,
        content: Option<PyContent>,
        calls: Option<Vec<Py<PyToolCall>>>,
    ) -> PyResult<Self> {
        let said = content.map_or_else(|| self.0.said.clone(), |content| vec![(0, content)]);
        let calls = match calls {
            Some(calls) => calls
                .iter()
                .map(|one| one.borrow(py).read(py))
                .collect::<PyResult<Vec<_>>>()?,
            None => self.0.calls.clone(),
        };
        if !calls
            .iter()
            .map(|one| &one.id)
            .eq(self.0.calls.iter().map(|one| &one.id))
        {
            return Err(PyValueError::new_err("the calls of a changed message keep their ids"));
        }
        Ok(PyMessage(Arc::new(self.0.changed(said, calls))))
    }

    /// Whether both are one message, whatever was changed on it since.
    fn is_same(&self, other: &Self) -> bool {
        self.0.mark.is(&other.0.mark)
    }

    #[getter]
    fn role(&self) -> &'static str {
        self.0.role.name()
    }

    /// All that it says as one: a text, or a list when some of it is no text.
    #[getter]
    fn content(&self, py: Python<'_>) -> Option<PyObject> {
        let all = self.0.said.iter().map(|(_, content)| content.clone());
        PyContent::joined(all).map(|content| content.object(py))
    }

    /// What it says and calls, in the order in which the model wrote it.
    #[getter]
    fn blocks(&self, py: Python<'_>) -> PyResult<Vec<PyObject>> {
        let object = |one| match one {
            Block::Said(content) => Ok(PyContent::object(content, py)),
            Block::Call(call) => Ok(PyToolCall::of(py, call)?.into_any()),
        };
        self.0.blocks().map(object).collect()
    }

    /// The calls it makes, as the model wrote them.
    #[getter]
    fn calls(&self, py: Python<'_>) -> PyResult<Vec<Py<PyToolCall>>> {
        self.0
            .calls
            .iter()
            .map(|one| PyToolCall::of(py, one))
            .collect()
    }

    /// The rows of these calls.
    #[getter]
    fn call_rows(&self) -> Vec<u64> {
        self.0.call_rows.clone()
    }

    #[getter]
    fn tool_call_id(&self) -> Option<&str> {
        self.0.tool_call_id.as_deref()
    }

    /// Who says it, when it has the role of the user and is not the user's: the sender of its
    /// event, or the name of a call that has ended in the background. Else None.
    #[getter]
    fn sender(&self) -> Option<&str> {
        self.0.sender.as_deref()
    }

    /// How the call ended that it tells of, as its answer or later from the background: ok, error,
    /// refused, stopped, ignored_stop, or lost when the program ended while it ran. Else None.
    #[getter]
    fn how(&self) -> Option<&'static str> {
        self.0.how.map(Named::name)
    }

    /// The id of the call that has ended in the background, when it tells of that.
    #[getter]
    fn call_id(&self) -> Option<&str> {
        self.0.call_id.as_deref()
    }

    #[getter]
    fn source_rows(&self) -> Vec<u64> {
        self.0.source_rows.clone()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let content = match self.content(py) {
            Some(content) => content.bind(py).repr()?.to_string(),
            None => "None".into(),
        };
        let calls: Vec<&str> = self.0.calls.iter().map(|one| one.name.as_str()).collect();
        let calls = if calls.is_empty() {
            String::new()
        } else {
            format!(", calls={calls:?}")
        };
        Ok(format!("Message({:?}, {content}{calls})", self.role()))
    }
}

/// What a line is grown from: another line, and its pieces of that.
#[derive(Clone)]
pub(crate) struct Origin {
    pub from: Line<PyContent>,
    pub pieces: Vec<Piece<PyContent>>,
}

/// A list of messages that only grows. Every call has its answer directly behind it.
#[pyclass(name = "Line", module = "karyo.creature")]
pub(crate) struct PyLine {
    pub line: Line<PyContent>,
    origin: Option<Origin>,
}

impl PyLine {
    pub fn of(line: Line<PyContent>) -> Self {
        PyLine { line, origin: None }
    }

    /// As pieces of a line that a core may have. Of a line that nobody grew it is all.
    pub fn origin(&self) -> Origin {
        self.origin.clone().unwrap_or_else(|| Origin {
            from: self.line.clone(),
            pieces: vec![Piece::Old { from: 0, to: None }],
        })
    }

    /// A slice or a message as a piece of this line.
    fn piece(&self, one: &Bound<'_, PyAny>) -> PyResult<Piece<PyContent>> {
        if let Ok(message) = one.downcast::<PyMessage>() {
            return Ok(Piece::New(message.get().message()));
        }
        let Ok(slice) = one.downcast::<PySlice>() else {
            return Err(PyValueError::new_err("a piece is a slice or a Message"));
        };
        let is = slice.indices(self.line.messages().len() as isize)?;
        if is.step != 1 {
            return Err(PyValueError::new_err("a piece has no steps"));
        }
        let to = is.stop.max(is.start) as usize;
        let is_open = slice.getattr("stop")?.is_none();
        Ok(Piece::Old { from: is.start as usize, to: (!is_open).then_some(to) })
    }
}

#[pymethods]
impl PyLine {
    #[new]
    fn new() -> Self {
        PyLine::of(Line::default())
    }

    /// Put a message behind it. A core has a line of its own: this one stays by itself.
    #[pyo3(signature = (role, content = None, calls = Vec::new(), tool_call_id = None))]
    fn add(
        &mut self,
        py: Python<'_>,
        role: &str,
        content: Option<PyContent>,
        calls: Vec<Py<PyToolCall>>,
        tool_call_id: Option<String>,
    ) -> PyResult<()> {
        self.line
            .push(PyMessage::new(py, role, content, calls, tool_call_id, Vec::new(), Vec::new())?.0)
            .map_err(value_error)?;
        self.origin = None;
        Ok(())
    }

    /// A new line of slices of this one and of messages. A slice without an end takes along what
    /// has come to the line when a core goes on with it.
    #[pyo3(signature = (*pieces))]
    fn grow(&self, pieces: &Bound<'_, PyTuple>) -> PyResult<Self> {
        let pieces = pieces
            .iter()
            .map(|one| self.piece(&one))
            .collect::<PyResult<Vec<_>>>()?;
        let line = self.line.grow_unrecorded(&pieces).map_err(value_error)?;
        let origin = match &self.origin {
            Some(Origin { from, pieces: inner }) => Origin {
                from: from.clone(),
                pieces: rebase(from, inner, &pieces).map_err(value_error)?,
            },
            None => Origin { from: self.line.clone(), pieces },
        };
        Ok(PyLine { line, origin: Some(origin) })
    }

    /// The row it began with; 0 while it has none.
    #[getter]
    fn row(&self) -> u64 {
        self.line.row()
    }

    /// The ids of the calls at its end that have no answer yet.
    #[getter]
    fn open_calls(&self) -> Vec<String> {
        self.line.open_calls().to_vec()
    }

    fn __len__(&self) -> usize {
        self.line.messages().len()
    }

    fn __getitem__(&self, py: Python<'_>, at: &Bound<'_, PyAny>) -> PyResult<PyObject> {
        let messages = self.line.messages();
        let one = |at: isize| Py::new(py, PyMessage(messages[at as usize].clone()));
        let count = messages.len() as isize;
        if let Ok(slice) = at.downcast::<PySlice>() {
            let is = slice.indices(count)?;
            let found: Vec<Py<PyMessage>> = (0..is.slicelength as isize)
                .map(|step| one(is.start + step * is.step))
                .collect::<PyResult<_>>()?;
            return Ok(PyList::new(py, found)?.into_any().unbind());
        }
        let at: isize = at.extract()?;
        let at = if at < 0 { at + count } else { at };
        if !(0..count).contains(&at) {
            return Err(PyIndexError::new_err("the line has no such message"));
        }
        Ok(one(at)?.into_any())
    }

    fn __repr__(&self) -> String {
        format!("<Line {} with {} messages>", self.line.row(), self.line.messages().len())
    }
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyMessage>()?;
    module.add_class::<PyLine>()
}
