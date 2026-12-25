//! The bytes of a row: a map, whose `type` says what it is.

use crate::creature::conversation::{Message, Piece};
use crate::creature::protocol::Row;
use crate::creature::vocab::{Content, Named, Packer, RowNo, Run, ToolCall};

/// The content of a row, when the writer has looked at it already.
pub(super) enum Said {
    Packed(Vec<u8>),
    /// A message says the same as this row, the one it takes.
    Row(RowNo),
}

/// Counts the fields itself, since a map says first how many it has.
struct Fields(Vec<u8>, usize);

impl Fields {
    fn of(name: &str) -> Self {
        let mut fields = Fields(Vec::with_capacity(128), 0);
        fields.str("type", name);
        fields
    }

    fn field(&mut self, name: &str, value: impl FnOnce(&mut Packer<'_>)) {
        self.1 += 1;
        let mut to = Packer(&mut self.0);
        to.str(name);
        value(&mut to);
    }

    fn str(&mut self, name: &str, value: &str) {
        self.field(name, |to| to.str(value));
    }

    fn no(&mut self, name: &str, value: RowNo) {
        self.field(name, |to| to.uint(value));
    }

    fn nos(&mut self, name: &str, values: &[RowNo]) {
        if !values.is_empty() {
            self.field(name, |to| nos(to, values));
        }
    }

    fn content<C: Content>(&mut self, name: &str, value: Option<&C>) {
        if let Some(value) = value {
            self.field(name, |to| value.pack(to.0));
        }
    }

    fn said<C: Content>(&mut self, value: Option<&C>, said: Option<&Said>) {
        match said {
            Some(Said::Packed(bytes)) => self.field("content", |to| to.0.extend(bytes)),
            Some(Said::Row(row)) => self.no("content_row", *row),
            None => self.content("content", value),
        }
    }

    /// Parts of an answer, each with the number of calls before it.
    fn parts<C: Content>(&mut self, name: &str, parts: &[(usize, C)]) {
        if !parts.is_empty() {
            self.field(name, |to| {
                to.list(parts.len());
                for (at, content) in parts {
                    to.list(2);
                    to.uint(*at as u64);
                    content.pack(to.0);
                }
            });
        }
    }

    fn done(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.0.len() + 3);
        Packer(&mut bytes).map(self.1);
        bytes.extend(self.0);
        bytes
    }
}

fn nos(to: &mut Packer<'_>, values: &[RowNo]) {
    to.list(values.len());
    values.iter().for_each(|value| to.uint(*value));
}

fn called<C: Content>(to: &mut Packer<'_>, one: &ToolCall<C>) {
    to.map(3 + one.extra.is_some() as usize);
    to.str("id");
    to.str(&one.id);
    to.str("name");
    to.str(&one.name);
    to.str("args");
    one.args.pack(to.0);
    if let Some(extra) = &one.extra {
        to.str("extra");
        extra.pack(to.0);
    }
}

fn packed_run<C: Content>(to: &mut Packer<'_>, one: &Run<C>) {
    to.map(5 + !one.after.is_empty() as usize);
    to.str("name");
    to.str(&one.name);
    to.str("args");
    one.args.pack(to.0);
    for (name, value) in [
        ("ordered", one.ordered),
        ("background", one.background),
        ("notify", one.notify),
    ] {
        to.str(name);
        to.bool(value);
    }
    if !one.after.is_empty() {
        to.str("after");
        to.list(one.after.len());
        one.after.iter().for_each(|id| to.str(id));
    }
}

fn message<C: Content>(fields: &mut Fields, one: &Message<C>, said: Option<&Said>) {
    fields.str("role", one.role.name());
    fields.said(one.content(), said);
    if one.content().is_none() {
        fields.parts("blocks", &one.said);
    }
    if !one.calls.is_empty() {
        fields.field("calls", |to| {
            to.list(one.calls.len());
            one.calls.iter().for_each(|call| called(to, call));
        });
        fields.nos("call_rows", &one.call_rows);
    }
    if let Some(id) = &one.tool_call_id {
        fields.str("tool_call_id", id);
    }
    fields.nos("source_rows", &one.source_rows);
}

fn piece<C: Content>(to: &mut Packer<'_>, one: &Piece<C>) {
    match one {
        Piece::Old { from, to: end } => nos(to, &[*from as u64, end.unwrap_or(*from) as u64]),
        Piece::New(one) => {
            let mut fields = Fields(Vec::new(), 0);
            message(&mut fields, one, None);
            to.0.extend(fields.done());
        }
    }
}

pub(super) fn packed<C: Content>(row: &Row<'_, C>, said: Option<&Said>) -> Vec<u8> {
    let mut fields;
    match row {
        Row::Event { content, sender, kind, when } => {
            fields = Fields::of("event");
            fields.str("sender", sender);
            fields.str("kind", kind.name());
            fields.str("when", when.name());
            fields.said(Some(*content), said);
        }
        Row::EventsDropped(events) => {
            fields = Fields::of("events_dropped");
            fields.nos("events", events);
        }
        Row::RequestsCut { events, told } => {
            fields = Fields::of("requests_cut");
            fields.nos("events", events);
            fields.nos("told", told);
        }
        Row::Message { line, message: one } => {
            fields = Fields::of("message");
            fields.no("line", *line);
            message(&mut fields, one, said);
        }
        Row::Line { from, pieces } => {
            fields = Fields::of("line");
            fields.no("from", *from);
            fields.field("pieces", |to| {
                to.list(pieces.len());
                pieces.iter().for_each(|one| piece(to, one));
            });
        }
        Row::Call { text_before, call, run } => {
            fields = Fields::of("call");
            fields.parts("text_before", text_before);
            fields.field("call", |to| called(to, call));
            if let Some(run) = run {
                fields.field("run", |to| packed_run(to, run));
            }
        }
        Row::CallEnded { call, how, content } => {
            fields = Fields::of("call_ended");
            fields.no("call", *call);
            fields.str("how", how.name());
            fields.said(Some(*content), said);
        }
        Row::TurnBegan => fields = Fields::of("turn_began"),
        Row::TurnOver(how) => {
            fields = Fields::of("turn_over");
            fields.str("how", how.name());
        }
        Row::Other { kind, content } => {
            fields = Fields::of(kind);
            fields.content("content", Some(*content));
        }
    }
    fields.done()
}
