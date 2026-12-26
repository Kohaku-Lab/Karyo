//! Maps with their names, and the things that rows and doors both have in them.

use crate::creature::conversation::Message;
use crate::creature::vocab::{Content, Named, Packer, RowNo, Run, ToolCall};

/// The content of a row, when the writer has looked at it already.
pub enum Said {
    Packed(Vec<u8>),
    /// A message says the same as this row, the one it takes.
    Row(RowNo),
}

/// A map that is written field by field. It says how many it has when it is `done`.
pub struct Fields<'a> {
    to: &'a mut Vec<u8>,
    begins: usize,
    count: usize,
}

impl<'a> Fields<'a> {
    pub fn new(to: &'a mut Vec<u8>) -> Self {
        let begins = to.len();
        to.push(0x80);
        Fields { to, begins, count: 0 }
    }

    /// One that says first what it is.
    pub fn of(to: &'a mut Vec<u8>, kind: &str) -> Self {
        let mut fields = Self::new(to);
        fields.str("type", kind);
        fields
    }

    pub fn field(&mut self, name: &str, value: impl FnOnce(&mut Packer<'_>)) {
        self.count += 1;
        let mut to = Packer(self.to);
        to.str(name);
        value(&mut to);
    }

    pub fn str(&mut self, name: &str, value: &str) {
        self.field(name, |to| to.str(value));
    }

    pub fn no(&mut self, name: &str, value: RowNo) {
        self.field(name, |to| to.uint(value));
    }

    pub fn nos(&mut self, name: &str, values: &[RowNo]) {
        if !values.is_empty() {
            self.field(name, |to| nos(to, values));
        }
    }

    pub fn content<C: Content>(&mut self, name: &str, value: Option<&C>) {
        if let Some(value) = value {
            self.field(name, |to| value.pack(to.0));
        }
    }

    pub fn said<C: Content>(&mut self, value: Option<&C>, said: Option<&Said>) {
        match said {
            Some(Said::Packed(bytes)) => self.field("content", |to| to.0.extend(bytes)),
            Some(Said::Row(row)) => self.no("content_row", *row),
            None => self.content("content", value),
        }
    }

    /// Parts of an answer, each with the number of calls before it.
    pub fn parts<C: Content>(&mut self, name: &str, parts: &[(usize, C)]) {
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

    pub fn done(self) {
        match u8::try_from(self.count) {
            Ok(count) if count < 16 => self.to[self.begins] = 0x80 + count,
            _ => {
                let mut head = Vec::new();
                Packer(&mut head).map(self.count);
                self.to.splice(self.begins..=self.begins, head);
            }
        }
    }
}

pub fn nos(to: &mut Packer<'_>, values: &[RowNo]) {
    to.list(values.len());
    values.iter().for_each(|value| to.uint(*value));
}

pub fn called<C: Content>(to: &mut Packer<'_>, one: &ToolCall<C>) {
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

pub fn run<C: Content>(to: &mut Packer<'_>, one: &Run<C>) {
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

pub fn message<C: Content>(fields: &mut Fields<'_>, one: &Message<C>, said: Option<&Said>) {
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
    }
    if !(one.calls.is_empty() && one.call_rows.is_empty()) {
        fields.nos("call_rows", &one.call_rows);
    }
    if let Some(id) = &one.tool_call_id {
        fields.str("tool_call_id", id);
    }
    fields.nos("source_rows", &one.source_rows);
}
