//! What cannot have happened. What merely comes too late is no fault.

use std::fmt;

use super::course::Phase;
use super::Core;
use crate::creature::protocol::Input;
use crate::creature::vocab::{CallEnd, Content, Decision, Named, QuestionNo, TurnEnd};

/// The host reported what cannot have happened. The core is as it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misuse {
    pub what: String,
    /// Which of the things of the step it was, counted from 0.
    pub at: usize,
    /// The last things that went in, each with the number it was about.
    pub lately: Vec<(&'static str, u64)>,
}

impl fmt::Display for Misuse {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "{}; before that:", self.what)?;
        self.lately
            .iter()
            .try_for_each(|(name, no)| write!(to, " {name}({no})"))
    }
}

impl std::error::Error for Misuse {}

impl<C: Content> Core<C> {
    pub(super) fn check(&self, input: &Input<C>) -> Result<(), String> {
        let refuse =
            |is_so: bool, why: &dyn Fn() -> String| if is_so { Err(why()) } else { Ok(()) };
        match input {
            Input::Event { tag, .. } => {
                refuse(self.tags.contains_key(tag), &|| format!("an event {tag} is there already"))
            }
            Input::ModelSaid { request, .. }
            | Input::ModelDone { request, .. }
            | Input::ModelFailed { request, .. }
            | Input::WaitOver { request, .. } => self.known_request(*request),
            Input::ModelNotAsked { request, how } => {
                self.known_request(*request)?;
                let no_end = matches!(how, TurnEnd::Stopped | TurnEnd::Dropped);
                refuse(no_end, &|| format!("a turn does not end as {} so", how.name()))?;
                let begun =
                    self.course.phase() == Phase::Answering && *request == self.course.request();
                refuse(begun, &|| format!("the answer to {request} has begun"))
            }
            Input::ModelCalled { request, tool_call: said, decision } => {
                self.known_request(*request)?;
                let twice = self.course.is_current(*request)
                    && !said.id.is_empty()
                    && (self.asking.has_call(&said.id)
                        || self.wrote.iter().any(|(.., other)| other.id == said.id));
                refuse(twice, &|| format!("the answer has a call {:?} already", said.id))?;
                match decision {
                    Some(decision) if self.course.is_current(*request) => {
                        self.check_after(decision, None)
                    }
                    _ => Ok(()),
                }
            }
            Input::CallDecided { question, decision } => {
                known(*question <= self.asking.last, "question about a call", *question)?;
                match self.asking.waits(*question) {
                    true => self.check_after(decision, Some(*question)),
                    false => Ok(()),
                }
            }
            Input::EventsChosen { ticket, events } => {
                self.known_ticket(*ticket)?;
                let last = self.course.last_event();
                match events.iter().find(|event| **event > last) {
                    Some(event) => known(false, "event", *event),
                    None => Ok(()),
                }
            }
            Input::ToolResult { call, how, .. } => {
                self.known_call(*call)?;
                refuse(*how == CallEnd::Lost, &|| "no result says that a call is lost".into())?;
                let waits = self.keeping.is_held(*call) || self.course.calls().is_waiting(*call);
                refuse(waits, &|| format!("the call {call} was not started"))
            }
            Input::StopCall(call) | Input::MoveToBackground(call) | Input::UnblockBehind(call) => {
                self.known_call(*call)
            }
            Input::MessagesComposed {
                ticket,
                messages,
                background_texts: answers,
                drop_events,
                also,
                ..
            } => {
                self.known_ticket(*ticket)?;
                if *ticket != self.course.ticket() || self.composing_is_over() {
                    return Ok(());
                }
                let has_events = !(self.composing.events.is_empty() && also.is_empty());
                let missing = messages.is_empty() && has_events && !drop_events;
                refuse(missing, &|| "events were taken, but no message holds them".into())?;
                let wanted = self.composing.now_in_background.len();
                refuse(answers.len() != wanted, &|| {
                    format!("{wanted} calls go on, but {} are answered", answers.len())
                })
            }
            Input::TurnWrappedUp(ticket) => self.known_ticket(*ticket),
            Input::SwitchLine { from: of, pieces, any_origin, keep_turn } => {
                let base = match self.line.is(of) {
                    true => &self.line,
                    false if *any_origin => of,
                    false => return Ok(()),
                };
                let new = base
                    .grow_unrecorded(pieces)
                    .map_err(|why| why.to_string())?;
                let other =
                    *keep_turn && !self.is_at_rest() && new.open_calls() != self.line.open_calls();
                refuse(other, &|| "the turn waits for other calls than this line".into())
            }
            _ => Ok(()),
        }
    }

    /// The calls that a call waits for stand before it in the same answer.
    fn check_after(
        &self,
        decision: &Decision<C>,
        question: Option<QuestionNo>,
    ) -> Result<(), String> {
        let Decision::Run(run) = decision else {
            return Ok(());
        };
        let is_there = |id: &String| {
            self.wrote.iter().any(|(.., one)| one.id == *id)
                || self.asking.calls_before(question).any(|one| one == id)
        };
        match run.after.iter().find(|id| !is_there(id)) {
            Some(id) => Err(format!("the answer has no call {id:?} before this one")),
            None => Ok(()),
        }
    }

    fn known_request(&self, request: u64) -> Result<(), String> {
        known(request <= self.course.request(), "request", request)
    }

    fn known_call(&self, call: u64) -> Result<(), String> {
        known(call <= self.course.calls().last(), "call", call)
    }

    fn known_ticket(&self, ticket: u64) -> Result<(), String> {
        known(ticket <= self.course.ticket(), "ticket", ticket)
    }
}

fn known(is_so: bool, what: &str, no: u64) -> Result<(), String> {
    match is_so {
        true => Ok(()),
        false => Err(format!("there was no {what} {no}")),
    }
}
