//! A content that is carried without being read.

use std::sync::Arc;

use crate::creature::vocab::{Content, Packer, Reader, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Raw {
    /// It grows while a model writes.
    Text(String),
    /// Any other value, as it came.
    Packed(Arc<[u8]>),
}

impl Content for Raw {
    fn append(&mut self, more: Self) -> Result<(), Self> {
        match (self, more) {
            (Raw::Text(said), Raw::Text(more)) => {
                said.push_str(&more);
                Ok(())
            }
            (_, more) => Err(more),
        }
    }

    /// In front of a text it is part of it. In front of a list it is its first item, and
    /// anything else makes a list with it.
    fn headed(&self, head: &str) -> Self {
        let head = format!("{head} ");
        let bytes = match self {
            Raw::Text(said) => return Raw::Text(head + said),
            Raw::Packed(bytes) => bytes,
        };
        let mut rest = Reader(bytes);
        let (count, items) = match rest.any() {
            Some(Value::List(count)) => (count, rest.0),
            _ => (1, &bytes[..]),
        };
        let mut to = Vec::with_capacity(bytes.len() + head.len() + 8);
        Packer(&mut to).list(count + 1);
        Packer(&mut to).str(&head);
        to.extend(items);
        Raw::Packed(to.into())
    }

    fn pack(&self, to: &mut Vec<u8>) {
        match self {
            Raw::Text(said) => Packer(to).str(said),
            Raw::Packed(bytes) => to.extend(&bytes[..]),
        }
    }

    fn unpack(from: &[u8]) -> Option<Self> {
        let value = Reader(from).value()?;
        Some(match Reader(value).any()? {
            Value::Str(said) => Raw::Text(said.to_string()),
            _ => Raw::Packed(value.into()),
        })
    }
}
