//! Words as classes that `match` can take apart.

use pyo3::prelude::*;

use super::{small, PyContent};
use karyo::creature::vocab::{self, EventKind, When};

/// A class with its fields, and the signature of its constructor.
macro_rules! classes {
    ($($(#[$doc:meta])* $name:ident { $($field:ident : $kind:ty),* $(,)? } ($($sign:tt)*);)+) => {
        $(
            $(#[$doc])*
            #[pyclass(module = "karyo.creature.core", get_all, set_all)]
            pub(crate) struct $name { $(pub $field: $kind),* }

            #[pymethods]
            impl $name {
                #[classattr]
                fn __match_args__(py: Python<'_>) -> PyResult<Py<pyo3::types::PyTuple>> {
                    let names: &[&str] = &[$(stringify!($field)),*];
                    Ok(pyo3::types::PyTuple::new(py, names)?.unbind())
                }

                #[new]
                #[pyo3(signature = ($($sign)*))]
                #[allow(clippy::too_many_arguments)]
                fn new($($field: $kind),*) -> Self {
                    $name { $($field),* }
                }

                fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
                    $crate::creature::vocab::show(slf.as_any(), stringify!($name), &[$(stringify!($field)),*])
                }
            }
        )+

        pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
            $(module.add_class::<$name>()?;)+
            Ok(())
        }
    };
}

pub(crate) fn show(one: &Bound<'_, PyAny>, name: &str, fields: &[&str]) -> PyResult<String> {
    let mut shown = Vec::with_capacity(fields.len());
    for field in fields {
        shown.push(format!("{field}={}", one.getattr(*field)?.repr()?));
    }
    Ok(format!("{name}({})", shown.join(", ")))
}

pub(crate) use classes;

classes! {
    /// A call as the model wrote it. `extra`: what its service wants back with it. `id`: empty
    /// for one that stands in the text of the answer; its end comes with `ComposeMessages`.
    ToolCall {
        id: String, name: String, args: PyObject, extra: Option<PyObject>,
    } (id, name, args, extra = None);
    /// A call as it runs. `ordered`: not beside other such calls of the answer. `background`:
    /// the turn does not wait for it. `notify`: the model hears of its end. `after`: the ids of
    /// earlier calls of the answer that it waits for, whether they are ordered or not.
    Run {
        name: String, args: PyObject, ordered: bool, background: bool, notify: bool,
        after: Vec<String>,
    } (name, args, ordered = false, background = false, notify = true, after = Vec::new());
    /// Why a call does not run.
    Refuse { why: PyObject } (why);

    /// An event. `kind`: person, drive, startup or other; without it a person is who has the
    /// name "user". `tag`: any value that names it afterwards.
    /// `wakes`: it opens a turn; without that it goes along with the next one.
    Event {
        content: PyObject, sender: String, tag: Option<PyObject>, kind: Option<String>,
        own_turn: bool, first: bool, wakes: bool,
    } (content, sender = String::from("user"), tag = None, kind = None, own_turn = false,
       first = false, wakes = true);
}

impl Event {
    pub fn kind(&self) -> PyResult<EventKind> {
        match &self.kind {
            Some(kind) => small("kind of event", kind),
            None if self.sender == "user" => Ok(EventKind::Person),
            None => Ok(EventKind::Other),
        }
    }

    pub fn when(&self) -> When {
        match (self.first, self.own_turn, self.wakes) {
            (true, ..) => When::First,
            (_, true, _) => When::OwnTurn,
            (.., false) => When::NoWake,
            _ => When::Shared,
        }
    }
}

impl ToolCall {
    pub fn read(&self, py: Python<'_>) -> PyResult<vocab::ToolCall<PyContent>> {
        let args = self.args.extract(py)?;
        let extra = self
            .extra
            .as_ref()
            .map(|extra| extra.extract(py))
            .transpose()?;
        Ok(vocab::ToolCall { extra, ..vocab::ToolCall::new(&*self.id, &*self.name, args) })
    }

    pub fn of(py: Python<'_>, one: &vocab::ToolCall<PyContent>) -> PyResult<Py<Self>> {
        let (args, extra) = (one.args.object(py), one.extra.as_ref().map(|extra| extra.object(py)));
        Py::new(py, ToolCall { id: one.id.clone(), name: one.name.clone(), args, extra })
    }
}

impl Run {
    pub fn read(&self, py: Python<'_>) -> PyResult<vocab::Run<PyContent>> {
        let (ordered, background, notify) = (self.ordered, self.background, self.notify);
        let args = self.args.extract(py)?;
        let after = self.after.clone();
        Ok(vocab::Run { name: self.name.clone(), args, ordered, background, notify, after })
    }

    pub fn of(py: Python<'_>, one: vocab::Run<PyContent>) -> PyResult<Py<Self>> {
        let vocab::Run { name, args, ordered, background, notify, after } = one;
        Py::new(py, Run { name, args: args.object(py), ordered, background, notify, after })
    }
}
