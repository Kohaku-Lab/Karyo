//! Where an agent stands.

use crate::creature::conversation::Line;
use crate::creature::vocab::{CallEnd, EventKind, RowNo, Run, Tag, ToolCall, When};

/// Where an agent stands: at the beginning, or where its last row left it.
#[derive(Clone, Debug)]
pub struct ResumePoint<C> {
    pub line: Line<C>,
    /// Whether a turn had begun and not ended.
    pub in_turn: bool,
    /// What no message holds: events, and ends of calls that ran in the background.
    pub unread_events: Vec<UnreadEvent<C>>,
    /// An answer that was not whole yet, when calls of it had begun.
    pub half_answer: Option<HalfAnswer<C>>,
    /// The results of calls that the line has no answer to: the row of the call, that of its
    /// end, what it brought, and how it ended.
    pub ended_calls: Vec<(RowNo, RowNo, C, CallEnd)>,
    /// The calls whose end nobody saw.
    pub open_calls: Vec<OpenCall<C>>,
    /// The requests that a stop left unfinished: those that the model has yet to hear of, and
    /// those that it had read of when the program ended.
    pub cut_requests: Vec<(RowNo, C)>,
    pub told_requests: Vec<(RowNo, C)>,
    /// The rows that messages of the line take and that are of calls, not of events.
    pub of_calls: Vec<RowNo>,
}

#[derive(Clone, Debug)]
pub struct UnreadEvent<C> {
    /// The host may name it before the core begins, to speak of it afterwards.
    pub tag: Option<Tag>,
    pub row: RowNo,
    /// The row of the call that has ended, and how.
    pub call: Option<(RowNo, CallEnd)>,
    pub sender: String,
    pub content: C,
    pub kind: EventKind,
    pub when: When,
}

#[derive(Clone, Debug)]
pub struct HalfAnswer<C> {
    /// Each part with the number of calls before it.
    pub said: Vec<(usize, C)>,
    pub calls: Vec<(RowNo, ToolCall<C>)>,
}

#[derive(Clone, Debug)]
pub struct OpenCall<C> {
    pub row: RowNo,
    /// The name that the model wrote.
    pub name: String,
    pub run: Run<C>,
    /// It ran in the background: the line has an answer to it, and its end is an event.
    pub background: bool,
    /// It is called again and its end awaited, such as a question to the user. The model
    /// hears of the others that they were lost.
    pub rerun: bool,
}

impl<C> Default for ResumePoint<C> {
    fn default() -> Self {
        ResumePoint {
            line: Line::default(),
            in_turn: false,
            unread_events: Vec::new(),
            half_answer: None,
            ended_calls: Vec::new(),
            open_calls: Vec::new(),

            cut_requests: Vec::new(),
            told_requests: Vec::new(),
            of_calls: Vec::new(),
        }
    }
}
