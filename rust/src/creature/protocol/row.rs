//! What is written down.

use super::Recorder;
use crate::creature::conversation::{LineRecorder, Message, Piece};
use crate::creature::vocab::{CallEnd, Content, EventKind, RowNo, Run, ToolCall, TurnEnd, When};

/// One row of a session.
#[derive(Clone, Debug)]
pub enum Row<'a, C> {
    Event {
        content: &'a C,
        sender: &'a str,
        kind: EventKind,
        when: When,
    },
    /// These events were dropped before any turn took them.
    EventsDropped(&'a [RowNo]),
    /// The events that a stop left unfinished, all of them each time: those that the next message
    /// of a person has to name, and those that the running turn was told of.
    RequestsCut {
        events: &'a [RowNo],
        told: &'a [RowNo],
    },
    Message {
        line: RowNo,
        message: &'a Message<C>,
    },
    /// A new line, made of pieces of another one; 0 for the first line of all.
    Line {
        from: RowNo,
        pieces: &'a [Piece<C>],
    },
    /// A call that may begin before its answer is whole. `before`: what the model said between
    /// the call before it and this one, each part with the number of calls before it.
    /// Without `runs` it was refused.
    Call {
        text_before: &'a [(usize, C)],
        tool_call: &'a ToolCall<C>,
        run: Option<&'a Run<C>>,
    },
    /// With its result, for the answers in front of it may still be missing. `no_wake`: it opens
    /// no turn.
    CallEnded {
        call: RowNo,
        how: CallEnd,
        content: &'a C,
        no_wake: bool,
    },
    TurnBegan,
    TurnOver(TurnEnd),
    /// A row of somebody else, under a kind of its own.
    Other {
        kind: &'a str,
        content: &'a C,
    },
}

/// A recorder that keeps nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRecorder;

impl<C: Content> Recorder<C> for NoRecorder {
    fn row(&mut self, _row: Row<'_, C>) -> RowNo {
        0
    }
}

/// A line writes its rows where the others go.
impl<C: Content, R: Recorder<C> + ?Sized> LineRecorder<C> for R {
    fn line(&mut self, of: RowNo, pieces: &[Piece<C>]) -> RowNo {
        self.row(Row::Line { from: of, pieces })
    }

    fn message(&mut self, line: RowNo, message: &Message<C>) -> RowNo {
        self.row(Row::Message { line, message })
    }
}
