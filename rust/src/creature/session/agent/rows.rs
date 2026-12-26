//! The bytes of a row: a map, whose `type` says what it is.

use crate::creature::conversation::Piece;
use crate::creature::packed::write::{called, message, nos, run as run_of, Fields, Said};
use crate::creature::protocol::Row;
use crate::creature::vocab::{Content, Named, Packer};

fn piece<C: Content>(to: &mut Packer<'_>, one: &Piece<C>) {
    match one {
        Piece::Old { from, to: end } => nos(to, &[*from as u64, end.unwrap_or(*from) as u64]),
        Piece::New(one) => {
            let mut fields = Fields::new(to.0);
            message(&mut fields, one, None);
            fields.done();
        }
    }
}

pub(super) fn packed<C: Content>(row: &Row<'_, C>, said: Option<&Said>) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(128);
    let mut fields;
    match row {
        Row::Event { content, sender, kind, when } => {
            fields = Fields::of(&mut bytes, "event");
            fields.str("sender", sender);
            fields.str("kind", kind.name());
            fields.str("when", when.name());
            fields.said(Some(*content), said);
        }
        Row::EventsDropped(events) => {
            fields = Fields::of(&mut bytes, "events_dropped");
            fields.nos("events", events);
        }
        Row::RequestsCut { events, told } => {
            fields = Fields::of(&mut bytes, "requests_cut");
            fields.nos("events", events);
            fields.nos("told", told);
        }
        Row::Message { line, message: one } => {
            fields = Fields::of(&mut bytes, "message");
            fields.no("line", *line);
            message(&mut fields, one, said);
        }
        Row::Line { from, pieces } => {
            fields = Fields::of(&mut bytes, "line");
            fields.no("from", *from);
            fields.field("pieces", |to| {
                to.list(pieces.len());
                pieces.iter().for_each(|one| piece(to, one));
            });
        }
        Row::Call { text_before, tool_call, run } => {
            fields = Fields::of(&mut bytes, "call");
            fields.parts("text_before", text_before);
            fields.field("tool_call", |to| called(to, tool_call));
            if let Some(run) = run {
                fields.field("run", |to| run_of(to, run));
            }
        }
        Row::CallEnded { call, how, content, no_wake } => {
            fields = Fields::of(&mut bytes, "call_ended");
            fields.no("call", *call);
            fields.str("how", how.name());
            if *no_wake {
                fields.field("no_wake", |to| to.bool(true));
            }
            fields.said(Some(*content), said);
        }
        Row::TurnBegan => fields = Fields::of(&mut bytes, "turn_began"),
        Row::TurnOver(how) => {
            fields = Fields::of(&mut bytes, "turn_over");
            fields.str("how", how.name());
        }
        Row::Other { kind, content } => {
            fields = Fields::of(&mut bytes, kind);
            fields.content("content", Some(*content));
        }
    }
    fields.done();
    bytes
}
