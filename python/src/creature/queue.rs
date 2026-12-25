//! The queue for Python. Its events are of the class `Event`.

use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::vocab::Event;
use karyo::creature::queue::{JoinLimits, Queue, QueuedEvent};

#[pyclass(name = "Queue", module = "karyo.creature")]
#[derive(Default)]
pub(crate) struct PyQueue {
    queue: Queue,
    all: BTreeMap<u64, Py<Event>>,
    last: u64,
}

impl PyQueue {
    fn number(&self, one: &Bound<'_, Event>) -> Option<u64> {
        self.all
            .iter()
            .find(|(_, other)| other.is(one))
            .map(|(no, _)| *no)
    }

    fn numbers(&self, all: &Bound<'_, PyTuple>) -> PyResult<Vec<u64>> {
        let mut found = Vec::new();
        for one in all {
            found.extend(self.number(one.downcast::<Event>()?));
        }
        Ok(found)
    }

    fn out(&mut self, events: Vec<QueuedEvent>) -> Vec<Py<Event>> {
        events
            .iter()
            .filter_map(|one| self.all.remove(&one.no))
            .collect()
    }
}

#[pymethods]
impl PyQueue {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// Put an event. Returns it, to name it afterwards.
    #[pyo3(signature = (
        content, sender = String::from("user"), kind = None, own_turn = false, first = false,
        wakes = true,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn put(
        &mut self,
        py: Python<'_>,
        content: PyObject,
        sender: String,
        kind: Option<String>,
        own_turn: bool,
        first: bool,
        wakes: bool,
    ) -> PyResult<Py<Event>> {
        let one = Event { content, sender, tag: None, kind, own_turn, first, wakes };
        self.last += 1;
        let (kind, when) = (one.kind()?, one.when());
        self.queue
            .put(QueuedEvent::new(self.last, kind, Some(one.sender.clone()), when));
        let one = Py::new(py, one)?;
        self.all.insert(self.last, one.clone_ref(py));
        Ok(one)
    }

    /// What the next turn opens with; empty when nothing opens one.
    fn claim(&mut self) -> Vec<Py<Event>> {
        let events = self.queue.claim();
        self.out(events)
    }

    /// What may join a running turn.
    fn claim_more(&mut self) -> Vec<Py<Event>> {
        let events = self.queue.claim_more(JoinLimits::default());
        self.out(events)
    }

    /// Let this event open the next turn alone.
    fn open_next_with(&mut self, event: &Bound<'_, Event>) -> bool {
        self.number(event)
            .is_some_and(|no| self.queue.open_next_with(no))
    }

    /// Let events that came with `wakes=False` open a turn.
    #[pyo3(signature = (*events))]
    fn wake_for(&mut self, events: &Bound<'_, PyTuple>) -> PyResult<()> {
        self.queue.wake_for(&self.numbers(events)?);
        Ok(())
    }

    /// Let these open no turn; the next one takes them along.
    #[pyo3(signature = (*events))]
    fn dont_wake_for(&mut self, events: &Bound<'_, PyTuple>) -> PyResult<()> {
        self.queue.dont_wake_for(&self.numbers(events)?);
        Ok(())
    }

    #[pyo3(signature = (*events))]
    fn remove(&mut self, events: &Bound<'_, PyTuple>) -> PyResult<Vec<Py<Event>>> {
        let nos = self.numbers(events)?;
        let gone = self.queue.remove(|one| nos.contains(&one.no));
        Ok(self.out(gone))
    }

    /// Everything that waits, oldest first.
    fn waiting(&self, py: Python<'_>) -> Vec<Py<Event>> {
        let waiting = self.queue.waiting();
        waiting
            .iter()
            .filter_map(|one| Some(self.all.get(&one.no)?.clone_ref(py)))
            .collect()
    }

    fn __len__(&self) -> usize {
        self.all.len()
    }
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyQueue>()
}
