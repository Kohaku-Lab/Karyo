//! One message.

use crate::creature::vocab::{names, RowNo, ToolCall};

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
    /// The calls it makes, as the model wrote them.
    pub calls: Vec<ToolCall<C>>,
    /// The rows of these calls, as far as they have one.
    pub call_rows: Vec<RowNo>,
    /// The id of the call it answers.
    pub tool_call_id: Option<String>,
    /// The rows of what it holds: of events, or of the end of the call it answers. An answer
    /// that only says that the call goes on has none.
    pub source_rows: Vec<RowNo>,
}

impl<C> Message<C> {
    pub fn new(role: Role, content: C) -> Self {
        Message {
            role,
            said: vec![(0, content)],
            calls: Vec::new(),
            call_rows: Vec::new(),
            tool_call_id: None,
            source_rows: Vec::new(),
        }
    }

    /// `source`: the row of the end of the call, or of the call itself if nobody saw its end.
    pub fn answer(id: String, content: C, source: RowNo) -> Self {
        let source_rows = if source > 0 { vec![source] } else { Vec::new() };
        Message { tool_call_id: Some(id), source_rows, ..Message::new(Role::Tool, content) }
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
