//! A map by the names of its fields. A field that nobody knows is passed over.

use std::collections::HashMap;

use crate::creature::conversation::{Message, Role};
use crate::creature::vocab::{Content, Named, Reader, RowNo, Run, ToolCall};

/// The fields of a map by their names.
pub struct Fields<'a>(HashMap<&'a str, Reader<'a>>);

impl<'a> Fields<'a> {
    pub fn of(mut from: Reader<'a>) -> Option<Self> {
        let count = from.map()?;
        // The count is only a promise: memory is taken as the fields come.
        let mut fields = HashMap::with_capacity(count.min(16));
        for _ in 0..count {
            fields.insert(from.str()?, Reader(from.value()?));
        }
        Some(Fields(fields))
    }

    pub fn at(&self, name: &str) -> Option<Reader<'a>> {
        self.0.get(name).copied()
    }

    pub fn str(&self, name: &str) -> Option<&'a str> {
        self.at(name)?.str()
    }

    pub fn no(&self, name: &str) -> Option<RowNo> {
        self.at(name)?.uint()
    }

    pub fn nos(&self, name: &str) -> Vec<RowNo> {
        self.at(name).and_then(nos).unwrap_or_default()
    }

    /// A list of texts; empty when there is none.
    pub fn strs(&self, name: &str) -> Vec<String> {
        let read = |mut from: Reader<'_>| -> Option<Vec<String>> {
            (0..from.list()?)
                .map(|_| from.str().map(str::to_string))
                .collect()
        };
        self.at(name).and_then(read).unwrap_or_default()
    }

    /// None when it has no such field. A word of a later version means the next best.
    pub fn word<T: Named>(&self, name: &str) -> Option<T> {
        Some(T::named(self.str(name)?).unwrap_or(T::ELSE))
    }

    /// Parts of an answer, each with the number of calls before it.
    pub fn parts<C: Content>(&self, name: &str) -> Option<Vec<(usize, C)>> {
        let Some(mut all) = self.at(name) else {
            return Some(Vec::new());
        };
        let count = all.list()?;
        let mut part = || {
            let mut one = Reader(all.value()?);
            (one.list()? == 2).then_some(())?;
            Some((one.uint()?.try_into().ok()?, C::unpack(one.0)?))
        };
        (0..count).map(|_| part()).collect()
    }

    pub fn content<C: Content>(&self, name: &str) -> Option<C> {
        C::unpack(self.at(name)?.0)
    }

    pub fn is(&self, name: &str) -> bool {
        self.at(name).and_then(|mut value| value.bool()) == Some(true)
    }

    pub fn called<C: Content>(&self) -> Option<ToolCall<C>> {
        let (id, name) = (self.str("id")?.into(), self.str("name")?.into());
        Some(ToolCall { id, name, args: self.content("args")?, extra: self.content("extra") })
    }

    pub fn run<C: Content>(&self) -> Option<Run<C>> {
        Some(Run {
            name: self.str("name")?.into(),
            args: self.content("args")?,
            ordered: self.is("ordered"),
            background: self.is("background"),
            notify: self.is("notify"),
            after: self.strs("after"),
        })
    }

    pub fn message<C: Content>(&self) -> Option<Message<C>> {
        let mut calls = Vec::new();
        if let Some(mut all) = self.at("calls") {
            for _ in 0..all.list()? {
                calls.push(Fields::of(Reader(all.value()?))?.called()?);
            }
        }
        Some(Message {
            role: self.word::<Role>("role")?,
            said: match self.content("content") {
                Some(content) => vec![(0, content)],
                None => self.parts("blocks")?,
            },
            calls,
            call_rows: self.nos("call_rows"),
            tool_call_id: self.str("tool_call_id").map(str::to_string),
            source_rows: self.nos("source_rows"),
            sender: None,
            how: None,
            call_id: None,
            mark: Default::default(),
        })
    }
}

pub fn nos(mut from: Reader<'_>) -> Option<Vec<RowNo>> {
    (0..from.list()?).map(|_| from.uint()).collect()
}
