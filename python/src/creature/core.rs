//! The core for Python.

use std::collections::HashMap;
use std::time::Duration;

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use pyo3::IntoPyObjectExt;

use super::conversation::{Origin, PyLine, PyMessage};
use super::faults::value_error;
use super::protocol as classes;
use super::session::{PyResumePoint, PySession, PyWriter};
use super::vocab::{small, PyContent, Run as PyRun, ToolCall as PyToolCall};
use karyo::creature::conversation::Line;
use karyo::creature::core::{Core, Misuse as Fault, Options, Texts};
use karyo::creature::host::{Act, End, Host, Retry, Words};
use karyo::creature::protocol::{
    Input, NoRecorder, Notice, Recorder, ResumePoint, TurnEvent, WaitingEvent, Want,
};
use karyo::creature::vocab::{Decision, Named, StopFor, Work};

create_exception!(karyo.creature.core, Misuse, PyException, "What cannot have happened.");

/// The names that the host gives to events, and their numbers.
struct Tags {
    numbers: Py<PyDict>,
    names: HashMap<u64, PyObject>,
    last: u64,
}

impl Tags {
    /// The number of a name, whether its event is there or still to come.
    fn number(&mut self, name: &Bound<'_, PyAny>) -> PyResult<u64> {
        let numbers = self.numbers.bind(name.py());
        if let Some(number) = numbers.get_item(name)? {
            return number.extract();
        }
        self.last += 1;
        numbers.set_item(name, self.last)?;
        self.names.insert(self.last, name.clone().unbind());
        Ok(self.last)
    }

    /// The number of a name that was given to an event; 0 when there is no such event.
    fn known(&self, py: Python<'_>, name: &PyObject) -> PyResult<u64> {
        let number = self.numbers.bind(py).get_item(name)?;
        number.map_or(Ok(0), |number| number.extract())
    }

    fn all(&self, py: Python<'_>, names: &[PyObject]) -> PyResult<Vec<u64>> {
        names.iter().map(|name| self.known(py, name)).collect()
    }

    fn name(&self, py: Python<'_>, number: Option<u64>) -> Option<PyObject> {
        self.names.get(&number?).map(|name| name.clone_ref(py))
    }

    /// Nobody speaks of this event any more.
    fn forget(&mut self, py: Python<'_>, number: u64) -> PyResult<Option<PyObject>> {
        let name = self.names.remove(&number);
        if let Some(name) = &name {
            self.numbers.bind(py).del_item(name)?;
        }
        Ok(name)
    }
}

/// The core of one agent. What happened goes in, what it wants done comes out, in order.
///
/// `compose`, `wrap_up`, `wait`, `choose`: whether the host carries out `ComposeMessages`,
/// `WrapUpTurn`, `WaitForModel` and `ChooseEvents`. Without `compose` an event is said as it is, with its sender in front unless that is `user`.
#[pyclass(name = "Core", module = "karyo.creature.core")]
pub(crate) struct PyCore {
    inner: Core<PyContent>,
    tags: Tags,
    writer: Option<PyWriter>,
}

#[pymethods]
impl PyCore {
    #[new]
    #[pyo3(signature = (
        resume = None, writer = None, *, compose = false, wrap_up = false, wait = false, choose = false,
        background_on_message = true, retry_on_message = true, background_text = None, stopped_text = None,
        halfway_text = None, lost_text = None,
    ))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        resume: Option<&PyResumePoint>,
        writer: Option<PyRef<'_, PyWriter>>,
        compose: bool,
        wrap_up: bool,
        wait: bool,
        choose: bool,
        background_on_message: bool,
        retry_on_message: bool,
        background_text: Option<PyContent>,
        stopped_text: Option<PyContent>,
        halfway_text: Option<PyContent>,
        lost_text: Option<PyContent>,
    ) -> PyResult<Self> {
        let plain = Texts::<String>::default();
        let texts = Texts {
            background_text: background_text
                .unwrap_or_else(|| PyContent::text(plain.background_text)),
            stopped_text: stopped_text.unwrap_or_else(|| PyContent::text(plain.stopped_text)),
            halfway_text: halfway_text.unwrap_or_else(|| PyContent::text(plain.halfway_text)),
            lost_text: lost_text.unwrap_or_else(|| PyContent::text(plain.lost_text)),
        };
        let mut tags = Tags { numbers: PyDict::new(py).unbind(), names: HashMap::new(), last: 0 };
        let mut from = ResumePoint::default();
        if let Some(resume) = resume {
            from = resume.point.clone();
            for (one, told) in from.unread_events.iter_mut().zip(&resume.unread_events) {
                if let Some(tag) = &told.borrow(py).tag {
                    one.tag = Some(tags.number(tag.bind(py))?);
                }
            }
            for (one, told) in from.open_calls.iter_mut().zip(&resume.open_calls) {
                one.rerun = told.borrow(py).rerun;
            }
        }
        let writer = writer.map(|writer| writer.clone());
        let to: Box<dyn Recorder<PyContent> + Send + Sync> = match &writer {
            Some(writer) => Box::new(writer.clone()),
            None => Box::new(NoRecorder),
        };
        let options =
            Options { compose, wrap_up, wait, choose, background_on_message, retry_on_message };
        Ok(PyCore { inner: Core::new(from, to, texts, options), tags, writer })
    }

    /// The core of `name`, as the session has it.
    #[classmethod]
    #[pyo3(signature = (session, name, **options))]
    fn open<'py>(
        kind: &Bound<'py, PyType>,
        session: &Bound<'py, PySession>,
        name: &str,
        options: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let resume = session.call_method1("resume_point", (name,))?;
        let writer = session.call_method1("writer", (name,))?;
        kind.call((resume, writer), options)
    }

    /// Go on by itself with what was not done when the program ended. Without it the model hears
    /// of that with the next turn.
    fn start(&mut self, py: Python<'_>) -> PyResult<Vec<PyObject>> {
        let wants = self.inner.start();
        self.wants(py, wants)
    }

    /// These things happened, all in one moment. What cannot have happened raises `Misuse`,
    /// whose `wants` are those of the things before it, and `at` is its place among them.
    #[pyo3(signature = (*inputs))]
    fn step(&mut self, py: Python<'_>, inputs: &Bound<'_, PyTuple>) -> PyResult<Vec<PyObject>> {
        let inputs = inputs
            .iter()
            .map(|one| self.input(&one))
            .collect::<PyResult<Vec<_>>>()?;
        match self.inner.step_all(inputs) {
            Ok(wants) => self.wants(py, wants),
            Err((misuse, wants)) => {
                let at = misuse.at;
                let fault = misuse_of(misuse);
                fault.value(py).setattr("wants", self.wants(py, wants)?)?;
                fault.value(py).setattr("at", at)?;
                Err(fault)
            }
        }
    }

    /// Put a message behind the line while no turn runs, such as a system prompt.
    #[pyo3(signature = (role, content = None, calls = Vec::new(), tool_call_id = None))]
    fn add(
        &mut self,
        py: Python<'_>,
        role: &str,
        content: Option<PyContent>,
        calls: Vec<Py<PyToolCall>>,
        tool_call_id: Option<String>,
    ) -> PyResult<()> {
        let message =
            PyMessage::new(py, role, content, calls, tool_call_id, Vec::new(), Vec::new())?;
        self.inner.add(message.message()).map_err(value_error)
    }

    /// The conversation as it stands now.
    #[getter]
    fn line(&self) -> PyLine {
        PyLine::of(self.inner.line().clone())
    }

    /// The writer it writes with.
    #[getter]
    fn writer(&self) -> Option<PyWriter> {
        self.writer.clone()
    }

    /// Whether a turn runs. Without one, calls may still run in the background: see `open_calls`.
    #[getter]
    fn in_turn(&self) -> bool {
        self.inner.in_turn()
    }

    /// The tags of the events that no turn has taken, oldest first.
    #[getter]
    fn waiting_events(&self, py: Python<'_>) -> Vec<PyObject> {
        let waiting = self.inner.waiting_events();
        waiting
            .into_iter()
            .filter_map(|tag| self.tags.name(py, Some(tag)))
            .collect()
    }

    /// The calls that run or wait: number, id and name.
    #[getter]
    fn open_calls(&self) -> Vec<(u64, String, String)> {
        let all = self.inner.open_calls();
        all.into_iter()
            .map(|(call, id, name)| (call, id.into(), name.into()))
            .collect()
    }
}

/// `$one` as each of the classes, until one fits.
macro_rules! as_one_of {
    ($one:ident { $($name:ident => $work:expr,)+ }) => {
        $(if let Ok($one) = $one.downcast::<classes::$name>() {
            let $one = $one.borrow();
            return Ok($work);
        })+
    };
}

impl PyCore {
    fn input(&mut self, one: &Bound<'_, PyAny>) -> PyResult<Input<PyContent>> {
        let py = one.py();
        let contents = |all: &[PyObject]| -> PyResult<Vec<PyContent>> {
            all.iter().map(|content| content.extract(py)).collect()
        };
        as_one_of!(one {
            ModelSaid => Input::ModelSaid { request: one.request, content: one.content.extract(py)? },
            ModelCalled => {
                let decision = one.decision.as_ref().map(|one| decision_of(py, one)).transpose()?;
                Input::ModelCalled { request: one.request, tool_call: one.tool_call.borrow(py).read(py)?, decision }
            },
            CallDecided => Input::CallDecided { question: one.question, decision: decision_of(py, &one.decision)? },
            ToolResult => Input::ToolResult {
                call: one.call,
                content: one.content.extract(py)?,
                how: small("end of a call", &one.how)?,
            },
            RowsCommitted => Input::RowsCommitted(one.up_to),
            RowsNotCommitted => Input::RowsNotCommitted(one.up_to),
            CommitAgain => { let _ = &one; Input::CommitAgain },
            SkipCommit => { let _ = &one; Input::SkipCommit },
            Event => {
                let (kind, when, sender) = (one.kind()?, one.when(), one.sender.clone());
                let content = one.content.extract(py)?;
                let tag = match &one.tag {
                    Some(tag) => self.tags.number(tag.bind(py))?,
                    None => {
                        self.tags.last += 1;
                        self.tags.last
                    }
                };
                Input::Event { tag, content, kind, sender, when }
            },
            ModelDone => {
                let instead = one.instead.as_ref().map(|said| said.extract(py)).transpose()?;
                Input::ModelDone { request: one.request, instead, ask_again: one.ask_again }
            },
            ModelFailed => {
                let instead = one.instead.as_ref().map(|said| said.extract(py)).transpose()?;
                Input::ModelFailed { request: one.request, temporary: one.temporary, instead, forget: one.forget }
            },
            ModelNotAsked => Input::ModelNotAsked { request: one.request, how: small("end of a turn", &one.how)? },
            MessagesComposed => Input::MessagesComposed {
                ticket: one.ticket,
                messages: contents(&one.messages)?,
                background_texts: contents(&one.background_texts)?,
                drop_events: one.drop_events,
                also: self.tags.all(py, &one.also)?,
                ask_anyway: one.ask_anyway,
            },
            EventsChosen => Input::EventsChosen { ticket: one.ticket, events: one.events.clone() },
            TurnWrappedUp => Input::TurnWrappedUp(one.ticket),
            WaitOver => Input::WaitOver { request: one.request, why: small("end of a wait", &one.why)? },
            StopTurn => Input::StopTurn(match (&one.for_event, one.for_waiting, one.not_needed) {
                (Some(tag), ..) => StopFor::Event(self.tags.number(tag.bind(py))?),
                (_, true, _) => StopFor::Waiting,
                (.., true) => StopFor::NotNeeded,
                _ => StopFor::Nothing,
            }),
            StopCall => Input::StopCall(one.call),
            StopAll => { let _ = &one; Input::StopAll },
            MoveToBackground => Input::MoveToBackground(one.call),
            UnblockBehind => Input::UnblockBehind(one.call),
            SwitchLine => {
                let Origin { from, pieces } = one.line.borrow(py).origin();
                Input::SwitchLine { from, pieces, any_origin: one.any_origin, keep_turn: one.keep_turn }
            },
            AskAgain => { let _ = &one; Input::AskAgain },
            WakeFor => Input::WakeFor(self.tags.all(py, &one.tags)?),
            DontWakeFor => Input::DontWakeFor(self.tags.all(py, &one.tags)?),
            DropEvent => Input::DropEvent { tag: self.tags.known(py, &one.tag)?, stop_turn: one.stop_turn },
            HoldEvents => Input::HoldEvents { let_waiting_join: one.let_waiting_join },
            ReleaseEvents => { let _ = &one; Input::ReleaseEvents },
            PauseTurns => { let _ = &one; Input::PauseTurns },
            ResumeTurns => { let _ = &one; Input::ResumeTurns },
            Close => Input::Close { stop: one.stop },
        });
        let what = one.get_type().name()?;
        Err(PyTypeError::new_err(format!("{what} is nothing that can happen to a core")))
    }

    fn wants(&mut self, py: Python<'_>, wants: Vec<Want<PyContent>>) -> PyResult<Vec<PyObject>> {
        wants
            .into_iter()
            .map(|want| self.want(py, want, None))
            .collect()
    }

    fn want(
        &mut self,
        py: Python<'_>,
        want: Want<PyContent>,
        line: Option<Line<PyContent>>,
    ) -> PyResult<PyObject> {
        /// The class with these fields as an object.
        macro_rules! object {
            ($name:ident { $($fields:tt)* }) => {
                Py::new(py, classes::$name { $($fields)* })?.into_any()
            };
        }
        Ok(match want {
            Want::AskModel { request, new_input, half_answer } => {
                object!(AskModel {
                    request,
                    line: Py::new(
                        py,
                        PyLine::of(line.unwrap_or_else(|| self.inner.line().clone()))
                    )?,
                    new_input,
                    half_answer
                })
            }
            Want::MayCall { question, tool_call } => {
                object!(MayCall { question, tool_call: PyToolCall::of(py, &tool_call)? })
            }
            Want::CallTool { call, id, run } => {
                object!(CallTool { call, id, run: PyRun::of(py, run)? })
            }
            Want::Cancel(work) => {
                let (mut request, mut call, mut wait, mut question) = (None, None, None, None);
                match work {
                    Work::Ask(no) => request = Some(no),
                    Work::Call(no) => call = Some(no),
                    Work::Wait(no) => wait = Some(no),
                    Work::May(no) => question = Some(no),
                }
                object!(Cancel { request, call, wait, question })
            }
            Want::ComposeMessages { ticket, events, now_in_background, cut_requests, busy } => {
                let heard = |one: TurnEvent<PyContent>| {
                    let (tag, content) = (self.tags.name(py, one.tag), one.content.object(py));
                    let (call, how) = (one.call, one.how.map(|how| how.name().to_string()));
                    Py::new(py, classes::TurnEvent { content, sender: one.sender, tag, call, how })
                };
                let events = events.into_iter().map(heard).collect::<PyResult<_>>()?;
                let cut_requests = cut_requests.iter().map(|one| one.object(py)).collect();
                object!(ComposeMessages { ticket, events, now_in_background, cut_requests, busy })
            }
            Want::ChooseEvents { ticket, at, events } => {
                let waiting = |one: WaitingEvent<PyContent>| {
                    let WaitingEvent { event, kind, when, what } = one;
                    let (tag, content) = (self.tags.name(py, what.tag), what.content.object(py));
                    let how = what.how.map(|how| how.name().to_string());
                    let (kind, when) = (kind.name().into(), when.name().into());
                    let (sender, call) = (what.sender, what.call);
                    Py::new(
                        py,
                        classes::WaitingEvent {
                            event,
                            content,
                            sender,
                            tag,
                            call,
                            how,
                            kind,
                            when,
                        },
                    )
                };
                let events = events.into_iter().map(waiting).collect::<PyResult<_>>()?;
                object!(ChooseEvents { ticket, at: at.name().into(), events })
            }
            Want::CommitRows(up_to) => object!(CommitRows { up_to }),
            Want::WrapUpTurn { ticket, how, background } => {
                object!(WrapUpTurn { ticket, how: how.name().into(), background })
            }
            Want::WaitForModel(request) => object!(WaitForModel { request }),
            Want::Tell(told) => match told {
                Notice::TurnBegan => object!(TurnBegan {}),
                Notice::CallWaits { call, behind } => object!(CallWaits { call, behind }),
                Notice::CallInBackground { call, still_blocks } => {
                    object!(CallInBackground { call, still_blocks })
                }
                Notice::TurnOver(how) => object!(TurnOver { how: how.name().into() }),
                Notice::EventSettled { tag, how } => {
                    object!(EventSettled {
                        tag: self.tags.forget(py, tag)?,
                        how: how.name().into()
                    })
                }
                Notice::LineSwitched(line) => object!(LineSwitched { line }),
                Notice::AnswerTakenBack(request) => object!(AnswerTakenBack { request }),
            },
        })
    }
}

/// The stepped part of a `Kernel`: which wants are open, and what follows when their work ends.
/// `acts` says what the loop has to do.
#[pyclass(name = "Host", module = "karyo._native")]
pub(crate) struct PyHost {
    core: Py<PyCore>,
    inner: Host<PyContent>,
}

#[pymethods]
impl PyHost {
    /// `retry`: when the model is asked again, as `first`, `longest` and `in_all` in seconds.
    #[new]
    #[pyo3(signature = (core, skips_commits, retry = None))]
    fn new(core: Py<PyCore>, skips_commits: bool, retry: Option<(f64, f64, f64)>) -> Self {
        let words = Words::plain().map(PyContent::text);
        let retry = retry.map(|(first, longest, in_all)| Retry {
            first: duration(first),
            longest: duration(longest),
            in_all: duration(in_all),
        });
        PyHost { core, inner: Host::new(words, skips_commits).with_retry(retry) }
    }

    fn start(&mut self, py: Python<'_>) {
        self.inner.start(&mut self.core.borrow_mut(py).inner);
    }

    #[pyo3(signature = (*inputs))]
    fn step(&mut self, py: Python<'_>, inputs: &Bound<'_, PyTuple>) -> PyResult<()> {
        let mut core = self.core.borrow_mut(py);
        let inputs = inputs
            .iter()
            .map(|one| core.input(&one))
            .collect::<PyResult<Vec<_>>>()?;
        self.inner.step(&mut core.inner, inputs).map_err(misuse_of)
    }

    /// False when the want needs no answer any more.
    fn answer(&mut self, py: Python<'_>, no: u64, input: &Bound<'_, PyAny>) -> PyResult<bool> {
        let mut core = self.core.borrow_mut(py);
        let input = core.input(input)?;
        self.inner
            .answer(&mut core.inner, no, input)
            .map_err(misuse_of)
    }

    fn taken(&mut self, no: u64) {
        self.inner.taken(no);
    }

    fn started(&mut self, no: u64, patience: f64) {
        self.inner.started(no, duration(patience));
    }

    /// Why the model did not answer or is not asked. To be said before `answer` or `ended`.
    fn because(&mut self, no: u64, why: String) {
        self.inner.because(no, why);
    }

    /// Whether a call that has not ended was told to stop.
    fn stops(&self, call: u64) -> bool {
        self.inner.stops(call)
    }

    /// `how`: ok with a `content`, stopped, or error with why. False when the want had an answer.
    #[pyo3(signature = (no, how, content = None, temporary = false))]
    fn ended(
        &mut self,
        py: Python<'_>,
        no: u64,
        how: &str,
        content: Option<PyObject>,
        temporary: bool,
    ) -> PyResult<bool> {
        let content: PyContent = content.unwrap_or_else(|| py.None()).extract(py)?;
        let end = match how {
            "ok" => End::Done(Some(content)),
            "stopped" => End::Cancelled,
            _ => End::Failed { why: content, temporary },
        };
        let mut core = self.core.borrow_mut(py);
        Ok(self.inner.ended(&mut core.inner, no, end))
    }

    fn woke(&mut self, py: Python<'_>, timer: u64) {
        self.inner.woke(&mut self.core.borrow_mut(py).inner, timer);
    }

    fn committed(&mut self, py: Python<'_>, up_to: u64) {
        self.inner
            .committed(&mut self.core.borrow_mut(py).inner, up_to);
    }

    fn not_committed(&mut self, py: Python<'_>, up_to: u64) {
        self.inner
            .not_committed(&mut self.core.borrow_mut(py).inner, up_to);
    }

    fn commit_again(&mut self, py: Python<'_>) {
        self.inner.commit_again(&mut self.core.borrow_mut(py).inner);
    }

    fn skip_commit(&mut self, py: Python<'_>) {
        self.inner.skip_commit(&mut self.core.borrow_mut(py).inner);
    }

    fn kill(&mut self) {
        self.inner.kill();
    }

    /// Whether rows are being written.
    #[getter]
    fn commits(&self) -> bool {
        self.inner.commits()
    }

    /// Everything that is to be done now, each a tuple that begins with its name.
    fn acts(&mut self, py: Python<'_>) -> PyResult<Vec<PyObject>> {
        let mut core = self.core.borrow_mut(py);
        let mut all = Vec::new();
        while let Some(act) = self.inner.next(&mut core.inner) {
            let seconds = |after: Duration| after.as_secs_f64();
            all.push(match act {
                Act::Give { no, want, line } => {
                    ("give", no, core.want(py, want, line)?).into_py_any(py)?
                }
                Act::Cancel(no) => ("cancel", no).into_py_any(py)?,
                Act::Commit(up_to) => ("commit", up_to).into_py_any(py)?,
                Act::CommitRefused { up_to, again } => {
                    let again = again.map(|(timer, after)| (timer, seconds(after)));
                    ("refused", up_to, again).into_py_any(py)?
                }
                Act::RequestFailed { why, again } => {
                    let again = again.map(|(timer, after)| (timer, seconds(after)));
                    ("failed", why, again).into_py_any(py)?
                }
                Act::TurnOver { how, why } => ("over", how.name(), why).into_py_any(py)?,
                Act::Wake { timer, after } => ("wake", timer, seconds(after)).into_py_any(py)?,
                Act::Tell(notice) => {
                    let one = core.want(py, Want::Tell(notice), None)?;
                    ("tell", one).into_py_any(py)?
                }
                Act::Quiet(is_quiet) => ("quiet", is_quiet).into_py_any(py)?,
            });
        }
        Ok(all)
    }
}

fn duration(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::MAX)
}

/// A `Run` or a `Refuse`.
fn decision_of(py: Python<'_>, one: &PyObject) -> PyResult<Decision<PyContent>> {
    match one.downcast_bound::<PyRun>(py) {
        Ok(run) => Ok(Decision::Run(run.borrow().read(py)?)),
        Err(_) => {
            let refuse = one.extract::<PyRef<'_, classes::Refuse>>(py)?;
            Ok(Decision::Refuse(refuse.why.extract(py)?))
        }
    }
}

fn misuse_of(misuse: Fault) -> PyErr {
    Misuse::new_err(misuse.to_string())
}

pub(crate) fn add(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("Misuse", module.py().get_type::<Misuse>())?;
    module.add_class::<PyHost>()?;
    module.add_class::<PyCore>()
}
