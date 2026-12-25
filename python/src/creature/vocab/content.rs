//! A content is any Python value that a session can keep: text, numbers, bytes, lists and dicts
//! of them, and objects whose `__content__()` gives one of these.

use std::sync::{Arc, OnceLock};

use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

use karyo::creature::vocab::{Content, Packer, Reader, Value};

/// How deep lists and dicts may lie in each other.
const DEPTH: usize = 100;

pub(crate) struct Said {
    text: String,
    /// The same for Python, once it was asked for.
    object: OnceLock<Py<PyString>>,
}

#[derive(Clone)]
pub(crate) enum PyContent {
    /// It grows without Python.
    Text(Arc<Said>),
    Object(Arc<PyObject>),
}

impl PyContent {
    pub fn text(text: String) -> Self {
        PyContent::Text(Arc::new(Said { text, object: OnceLock::new() }))
    }

    /// A dict with nothing in it.
    pub fn nothing() -> Self {
        Python::with_gil(|py| PyContent::Object(Arc::new(PyDict::new(py).into_any().unbind())))
    }

    pub fn object(&self, py: Python<'_>) -> PyObject {
        match self {
            PyContent::Text(said) => {
                let object = said
                    .object
                    .get_or_init(|| PyString::new(py, &said.text).unbind());
                object.clone_ref(py).into_any()
            }
            PyContent::Object(object) => object.clone_ref(py),
        }
    }

    /// All of these as one: a text when all are text, or else a list of their parts.
    pub fn joined(all: impl IntoIterator<Item = Self>) -> Option<Self> {
        all.into_iter().reduce(|mut said, more| {
            if let Err(more) = said.append(more) {
                Python::with_gil(|py| {
                    let parts = [said.parts(py), more.parts(py)].concat();
                    if let Ok(list) = PyList::new(py, parts) {
                        said = PyContent::Object(Arc::new(list.into_any().unbind()));
                    }
                });
            }
            said
        })
    }

    /// The parts, when it is a list, or else itself.
    fn parts<'py>(&self, py: Python<'py>) -> Vec<Bound<'py, PyAny>> {
        let object = self.object(py).into_bound(py);
        match object.downcast::<PyList>() {
            Ok(list) => list.iter().collect(),
            Err(_) => vec![object],
        }
    }
}

impl<'py> FromPyObject<'py> for PyContent {
    fn extract_bound(from: &Bound<'py, PyAny>) -> PyResult<Self> {
        match from.downcast::<PyString>() {
            // Half a character, as a broken file name has it, is replaced.
            Ok(text) => Ok(Self::text(text.to_string_lossy().into_owned())),
            Err(_) => {
                walk(from, None, DEPTH)?;
                Ok(PyContent::Object(Arc::new(from.clone().unbind())))
            }
        }
    }
}

impl Content for PyContent {
    fn headed(&self, head: &str) -> Self {
        let all = [Self::text(format!("{head} ")), self.clone()];
        Self::joined(all).unwrap_or_else(|| self.clone())
    }

    fn append(&mut self, more: Self) -> Result<(), Self> {
        let (PyContent::Text(said), PyContent::Text(next)) = (&mut *self, &more) else {
            return Err(more);
        };
        match Arc::get_mut(said) {
            Some(said) => {
                said.text += &next.text;
                said.object = OnceLock::new();
            }
            None => *self = Self::text([said.text.as_str(), &next.text].concat()),
        }
        Ok(())
    }

    fn pack(&self, to: &mut Vec<u8>) {
        let object = match self {
            PyContent::Text(said) => return Packer(to).str(&said.text),
            PyContent::Object(object) => object,
        };
        Python::with_gil(|py| {
            let (object, begin) = (object.bind(py), to.len());
            // It was looked through when it came in. Whoever changed it since gets its text.
            if walk(object, Some(to), DEPTH).is_err() {
                to.truncate(begin);
                Packer(to).str(&object.to_string());
            }
        });
    }

    fn unpack(from: &[u8]) -> Option<Self> {
        let mut from = Reader(from);
        if let Some(Value::Str(text)) = Reader(from.0).any() {
            return Some(Self::text(text.to_string()));
        }
        Python::with_gil(|py| Some(PyContent::Object(Arc::new(plain(py, &mut from)?))))
    }
}

/// Look through a value, and pack it when there is something to pack into.
fn walk(one: &Bound<'_, PyAny>, mut to: Option<&mut Vec<u8>>, depth: usize) -> PyResult<()> {
    if depth == 0 {
        return Err(PyValueError::new_err("the content is too deep"));
    }
    let mut put = |write: &dyn Fn(&mut Packer<'_>)| {
        if let Some(to) = to.as_deref_mut() {
            write(&mut Packer(to));
        }
    };
    if one.is_none() {
        put(&|to| to.nil());
    } else if let Ok(value) = one.downcast::<PyBool>() {
        put(&|to| to.bool(value.is_true()));
    } else if let Ok(value) = one.downcast::<PyString>() {
        put(&|to| to.str(&value.to_string_lossy()));
    } else if let Ok(value) = one.downcast::<PyBytes>() {
        put(&|to| to.bin(value.as_bytes()));
    } else if let Ok(value) = one.downcast::<PyFloat>() {
        put(&|to| to.float(value.value()));
    } else if one.is_instance_of::<PyInt>() {
        match one.extract::<i64>() {
            Ok(value) => put(&|to| to.int(value)),
            Err(_) => {
                let value: u64 = one.extract()?;
                put(&|to| to.uint(value));
            }
        }
    } else if let Ok(all) = one.downcast::<PyDict>() {
        put(&|to| to.map(all.len()));
        for (key, value) in all {
            walk(&key, to.as_deref_mut(), depth - 1)?;
            walk(&value, to.as_deref_mut(), depth - 1)?;
        }
    } else if let Ok(all) = one.downcast::<PyList>() {
        put(&|to| to.list(all.len()));
        for value in all {
            walk(&value, to.as_deref_mut(), depth - 1)?;
        }
    } else if let Ok(all) = one.downcast::<PyTuple>() {
        put(&|to| to.list(all.len()));
        for value in all {
            walk(&value, to.as_deref_mut(), depth - 1)?;
        }
    } else if one.get_type().hasattr(intern!(one.py(), "__content__"))? {
        // What it gives is asked for when it is written.
        if to.is_some() {
            let given = one.call_method0(intern!(one.py(), "__content__"))?;
            walk(&given, to, depth - 1)?;
        }
    } else {
        let what = one.get_type().name()?;
        return Err(PyValueError::new_err(format!(
            "a content is made of text, numbers, bytes, lists and dicts, or has a method \
             __content__ that gives one of these; {what} has not"
        )));
    }
    Ok(())
}

/// The next value as Python knows it.
pub(crate) fn plain(py: Python<'_>, from: &mut Reader<'_>) -> Option<PyObject> {
    let object = match from.any()? {
        Value::Nil => py.None(),
        Value::Bool(value) => value.into_pyobject(py).ok()?.to_owned().into_any().unbind(),
        Value::Uint(value) => value.into_pyobject(py).ok()?.into_any().unbind(),
        Value::Int(value) => value.into_pyobject(py).ok()?.into_any().unbind(),
        Value::Float(value) => value.into_pyobject(py).ok()?.into_any().unbind(),
        Value::Str(value) => PyString::new(py, value).into_any().unbind(),
        Value::Bin(value) => PyBytes::new(py, value).into_any().unbind(),
        Value::List(count) => {
            let all = PyList::empty(py);
            for _ in 0..count {
                all.append(plain(py, from)?).ok()?;
            }
            all.into_any().unbind()
        }
        Value::Map(count) => {
            let all = PyDict::new(py);
            for _ in 0..count {
                all.set_item(plain(py, from)?, plain(py, from)?).ok()?;
            }
            all.into_any().unbind()
        }
    };
    Some(object)
}
