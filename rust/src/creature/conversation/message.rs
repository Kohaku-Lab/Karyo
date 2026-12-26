//! One message.

use std::sync::Arc;

use crate::creature::vocab::{names, CallEnd, RowNo, ToolCall};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

names! {
    Role { System = "system", User = "user", Assistant = "assistant", Tool = "tool" } else User
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message<C> {
    pub role: Role,
    /// What it says, each part with the number of its calls that stand before it.
    pub said: Vec<(usize, C)>,
    /// The calls it makes, as the model wrote them. One without an id stands in its text.
    pub calls: Vec<ToolCall<C>>,
    /// The rows of these calls, as far as they have one, and behind them those of calls without
    /// an id.
    pub call_rows: Vec<RowNo>,
    /// The id of the call it answers.
    pub tool_call_id: Option<String>,
    /// The rows of what it holds: of events, or of the end of the call it answers. An answer
    /// that only says that the call goes on has none.
    pub source_rows: Vec<RowNo>,
    /// Who says it, when it has the role of the user and is not the user's: the sender of its
    /// event, or the name of a call that has ended in the background.
    pub sender: Option<String>,
    /// How the call ended that it tells of, as its answer or later from the background. One that
    /// ran when the program ended is `Lost`.
    pub how: Option<CallEnd>,
    /// The id of the call that has ended in the background, when it tells of that.
    pub call_id: Option<String>,
    /// What it has in common with the ones it was changed into.
    pub mark: Mark,
}

/// Every new one is another; clones are the same.
#[derive(Clone, Debug, Default)]
pub struct Mark(Arc<()>);

impl Mark {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn place(&self) -> *const () {
        Arc::as_ptr(&self.0)
    }
}

/// Two messages may say the same without being one.
impl PartialEq for Mark {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Mark {}

impl<C> Message<C> {
    pub fn new(role: Role, content: C) -> Self {
        Message { said: vec![(0, content)], ..Message::empty(role) }
    }

    /// One that says nothing yet.
    pub fn empty(role: Role) -> Self {
        Message {
            role,
            said: Vec::new(),
            calls: Vec::new(),
            call_rows: Vec::new(),
            tool_call_id: None,
            source_rows: Vec::new(),
            sender: None,
            how: None,
            call_id: None,
            mark: Mark::default(),
        }
    }

    /// What the model has said and called, each call with its row.
    pub fn of_model(said: Vec<(usize, C)>, wrote: Vec<(RowNo, ToolCall<C>)>) -> Self {
        // Counted are the calls that stand in the message.
        let before = |at: usize| {
            wrote
                .iter()
                .take(at)
                .filter(|(_, one)| !one.id.is_empty())
                .count()
        };
        let said = said
            .into_iter()
            .map(|(at, content)| (before(at), content))
            .collect();
        let (named, apart): (Vec<_>, Vec<_>) =
            wrote.into_iter().partition(|(_, one)| !one.id.is_empty());
        let rows = named.iter().chain(&apart).map(|(row, _)| *row);
        let call_rows = rows.filter(|row| *row > 0).collect();
        let calls = named.into_iter().map(|(_, one)| one).collect();
        Message { said, calls, call_rows, ..Message::empty(Role::Assistant) }
    }

    /// The same message with other words. Its calls keep their ids.
    pub fn changed(&self, said: Vec<(usize, C)>, calls: Vec<ToolCall<C>>) -> Self {
        Message {
            role: self.role,
            said,
            calls,
            call_rows: self.call_rows.clone(),
            tool_call_id: self.tool_call_id.clone(),
            source_rows: self.source_rows.clone(),
            sender: self.sender.clone(),
            how: self.how,
            call_id: self.call_id.clone(),
            mark: self.mark.clone(),
        }
    }

    /// `source`: the row of the end of the call, or of the call itself if nobody saw its end.
    /// `how`: how it ended; None when it goes on.
    pub fn answer(id: String, content: C, source: RowNo, how: Option<CallEnd>) -> Self {
        let source_rows = if source > 0 { vec![source] } else { Vec::new() };
        Message { tool_call_id: Some(id), source_rows, how, ..Message::new(Role::Tool, content) }
    }

    /// What it says, when that is one part with no call before it.
    pub fn content(&self) -> Option<&C> {
        match &self.said[..] {
            [(0, content)] => Some(content),
            _ => None,
        }
    }

    /// All that it says and calls, in the order in which the model wrote it.
    pub fn blocks(&self) -> impl Iterator<Item = Block<'_, C>> {
        let mut said = self.said.iter().peekable();
        let mut calls = self.calls.iter().enumerate().peekable();
        std::iter::from_fn(move || {
            let before = calls.peek().map_or(usize::MAX, |(at, _)| *at);
            match said.next_if(|(at, _)| *at <= before) {
                Some((_, content)) => Some(Block::Said(content)),
                None => calls.next().map(|(_, call)| Block::Call(call)),
            }
        })
    }
}

/// One part of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block<'a, C> {
    Said(&'a C),
    Call(&'a ToolCall<C>),
}
