//! One who writes.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

use super::rows::packed;
use crate::creature::packed::write::Said;
use crate::creature::protocol::{Recorder, Row};
use crate::creature::session::log::{Kept, Session};
use crate::creature::storage::StorageError;
use crate::creature::vocab::{Content, RowNo};

/// Why nobody can write under a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoWriter {
    /// The name has a writer in this program already.
    NameTaken(String),
    /// The storage lets nobody write, such as when another program does.
    Storage(StorageError),
}

impl fmt::Display for NoWriter {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NoWriter::NameTaken(name) => write!(to, "{name:?} has a writer already"),
            NoWriter::Storage(why) => write!(to, "{why}"),
        }
    }
}

impl std::error::Error for NoWriter {}

/// Bytes of contents that a writer remembers.
const REMEMBERED: usize = 1 << 20;

pub struct Writer {
    session: Session,
    name: Arc<str>,
    lately: Lately,
}

/// The contents of the last events and ends of calls that no message holds yet.
#[derive(Default)]
struct Lately {
    contents: VecDeque<(RowNo, Vec<u8>)>,
    size: usize,
}

impl Lately {
    fn put(&mut self, row: RowNo, content: Vec<u8>) {
        self.size += content.len();
        self.contents.push_back((row, content));
        while self.size > REMEMBERED && self.contents.len() > 1 {
            self.drop(0);
        }
    }

    fn drop(&mut self, at: usize) -> Option<Vec<u8>> {
        let (_, content) = self.contents.remove(at)?;
        self.size -= content.len();
        Some(content)
    }

    fn take(&mut self, row: RowNo) -> Option<Vec<u8>> {
        let at = self.contents.iter().position(|(no, _)| *no == row)?;
        self.drop(at)
    }
}

impl Session {
    /// The one writer of this name. The name is free again when the writer is gone.
    pub fn writer(&self, name: &str) -> Result<Writer, NoWriter> {
        let name: Arc<str> = name.into();
        if !self.take_name(&name).map_err(NoWriter::Storage)? {
            return Err(NoWriter::NameTaken(name.to_string()));
        }
        Ok(Writer { session: self.clone(), name, lately: Lately::default() })
    }
}

impl Writer {
    /// A value that replaces the last one, with a place among the rows of all.
    pub fn set<C: Content>(&mut self, key: &str, value: &C) -> RowNo {
        let mut bytes = Vec::new();
        value.pack(&mut bytes);
        let (name, key) = (self.name.clone(), key.to_string());
        self.session.put(|no| Kept::State { no, name, key, bytes })
    }
}

impl<C: Content> Recorder<C> for Writer {
    fn row(&mut self, row: Row<'_, C>) -> RowNo {
        let pack = |content: &C| {
            let mut bytes = Vec::new();
            content.pack(&mut bytes);
            bytes
        };
        let said = match &row {
            Row::Event { content, .. } | Row::CallEnded { content, .. } => {
                Some(Said::Packed(pack(content)))
            }
            Row::Message { message, .. } => match (&message.source_rows[..], message.content()) {
                ([row], Some(content)) => {
                    let (before, now) = (self.lately.take(*row), pack(content));
                    let is_same = before.is_some_and(|before| before == now);
                    Some(if is_same {
                        Said::Row(*row)
                    } else {
                        Said::Packed(now)
                    })
                }
                _ => None,
            },
            Row::EventsDropped(events) => {
                for event in *events {
                    self.lately.take(*event);
                }
                None
            }
            _ => None,
        };
        let is_new = !matches!(row, Row::Message { .. });
        let (name, bytes) = (self.name.clone(), packed(&row, said.as_ref()));
        let no = self.session.put(|no| Kept::Row { no, name, bytes });
        if let (true, Some(Said::Packed(content))) = (is_new, said) {
            self.lately.put(no, content);
        }
        no
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.session.free_name(&self.name);
    }
}
