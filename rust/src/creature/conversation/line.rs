//! A line of messages, which only grows.

use std::fmt;
use std::sync::Arc;

use super::{LineRecorder, Message, Role};
use crate::creature::vocab::{Content, RowNo};

/// Why a message or a piece does not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineError {
    /// Nobody waits for this answer.
    NoSuchCall(String),
    /// These calls have to be answered first.
    OpenCalls(Vec<String>),
    /// Two calls of one message have this id.
    DuplicateId(String),
    /// The line has no such messages.
    OutOfRange,
}

impl fmt::Display for LineError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineError::NoSuchCall(id) => write!(to, "no call {id:?} waits for an answer"),
            LineError::OpenCalls(ids) => write!(to, "the calls {ids:?} have no answer yet"),
            LineError::DuplicateId(id) => write!(to, "two calls have the id {id:?}"),
            LineError::OutOfRange => write!(to, "the line has no such messages"),
        }
    }
}

impl std::error::Error for LineError {}

/// A list of shared messages. A clone copies the list only.
#[derive(Clone, Debug)]
pub struct Line<C> {
    /// What a clone has in common with it, also before it has a number.
    pub(super) me: Arc<()>,
    pub(super) row: RowNo,
    pub(super) messages: Vec<Arc<Message<C>>>,
    /// The calls at its end that have no answer yet.
    pub(super) open: Vec<String>,
}

impl<C> Default for Line<C> {
    fn default() -> Self {
        Line { me: Arc::default(), row: 0, messages: Vec::new(), open: Vec::new() }
    }
}

impl<C> Line<C> {
    pub fn messages(&self) -> &[Arc<Message<C>>] {
        &self.messages
    }

    /// The row it began with; 0 while it has none.
    pub fn row(&self) -> RowNo {
        self.row
    }

    /// The calls that have no answer yet. They are all of the last message with calls.
    pub fn open_calls(&self) -> &[String] {
        &self.open
    }

    /// Whether both are the same line, at whatever length.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.me, &other.me) || self.row != 0 && self.row == other.row
    }

    /// Whether the model has something to answer.
    pub fn owes_answer(&self) -> bool {
        self.messages.last().is_some_and(|one| match one.role {
            Role::System => false,
            Role::Assistant => !one.calls.is_empty(),
            Role::User | Role::Tool => true,
        })
    }

    /// The calls that are open behind `one`, which stands behind `open`.
    pub(super) fn after(open: &mut Vec<String>, one: &Message<C>) -> Result<(), LineError> {
        if let Some(id) = &one.tool_call_id {
            let at = open.iter().position(|other| other == id);
            open.remove(at.ok_or_else(|| LineError::NoSuchCall(id.clone()))?);
        } else if !open.is_empty() {
            return Err(LineError::OpenCalls(open.clone()));
        }
        for call in one.calls.iter().filter(|call| !call.id.is_empty()) {
            if open.contains(&call.id) {
                return Err(LineError::DuplicateId(call.id.clone()));
            }
            open.push(call.id.clone());
        }
        Ok(())
    }

    /// Put a message behind it that has a row already.
    pub fn push(&mut self, one: Arc<Message<C>>) -> Result<(), LineError> {
        let mut open = self.open.clone();
        Self::after(&mut open, &one)?;
        self.open = open;
        self.messages.push(one);
        Ok(())
    }

    /// A line as a session has it.
    pub(crate) fn read(row: RowNo, messages: Vec<Arc<Message<C>>>) -> Result<Self, LineError> {
        let mut open = Vec::new();
        for one in &messages {
            Self::after(&mut open, one)?;
        }
        Ok(Line { me: Arc::default(), row, messages, open })
    }
}

impl<C: Content> Line<C> {
    /// Put a message behind it and write it down. Nothing happens when it does not fit.
    pub fn add(
        &mut self,
        one: Message<C>,
        to: &mut (impl LineRecorder<C> + ?Sized),
    ) -> Result<(), LineError> {
        let one = Arc::new(one);
        self.push(one.clone())?;
        if self.row == 0 {
            self.row = to.line(0, &[]);
        }
        to.message(self.row, &one);
        Ok(())
    }
}
