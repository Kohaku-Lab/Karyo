//! The calls for Python, by their numbers.

use pyo3::prelude::*;

use super::vocab::small;
use karyo::creature::calls::{Calls, Started};
use karyo::creature::vocab::Named;

#[pyclass(name = "Calls", module = "karyo.creature")]
#[derive(Default)]
pub(crate) struct PyCalls(Calls);

#[pymethods]
impl PyCalls {
    #[new]
    fn new() -> Self {
        Self::default()
    }

    /// Returns the number of the call. One that is refused has ended with that.
    /// `after`: earlier calls of this answer that it waits for, whether they are ordered or not.
    #[pyo3(signature = (answer = 0, *, ordered = false, notify = true, refused = false, after = Vec::new()))]
    fn add(
        &mut self,
        answer: u64,
        ordered: bool,
        notify: bool,
        refused: bool,
        after: Vec<u64>,
    ) -> u64 {
        self.0.add(answer, ordered, notify, refused, after)
    }

    /// The calls of an answer that waited and run from now on, and pairs of those that wait and
    /// what they wait for, as far as that is new.
    #[pyo3(signature = (answer = 0))]
    fn start_ready(&mut self, answer: u64) -> (Vec<u64>, Vec<(u64, u64)>) {
        let (mut runs, mut waits) = (Vec::new(), Vec::new());
        for turned in self.0.start_ready(answer) {
            match turned {
                Started::Runs(call) => runs.push(call),
                Started::Waits { call, behind } => waits.push((call, behind)),
            }
        }
        (runs, waits)
    }

    /// Have no turn wait for it. With `unblock` the calls behind it do not either.
    #[pyo3(signature = (call, unblock = true))]
    fn move_to_background(&mut self, call: u64, unblock: bool) {
        self.0.move_to_background(call, unblock);
    }

    fn unblock_behind(&mut self, call: u64) {
        self.0.unblock_behind(call);
    }

    /// False when the end of the call is known already.
    #[pyo3(signature = (call, how = "ok"))]
    fn end(&mut self, call: u64, how: &str) -> PyResult<bool> {
        Ok(self.0.end(call, small("end of a call", how)?).is_some())
    }

    fn is_waiting(&self, call: u64) -> bool {
        self.0.is_waiting(call)
    }

    /// The calls that are over and to be answered, each given once, with how they ended.
    fn take_ended(&mut self) -> Vec<(u64, &'static str)> {
        self.0
            .take_ended()
            .into_iter()
            .map(|(call, how)| (call, how.name()))
            .collect()
    }

    #[getter]
    fn blocks_turn(&self) -> bool {
        self.0.blocks_turn()
    }
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyCalls>()
}
