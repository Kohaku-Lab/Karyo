//! Plain words as contents, for the tests of the parts.

use super::{Content, Packer, Reader};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text(pub String);

impl Content for Text {
    /// What begins with a star stands by itself.
    fn append(&mut self, more: Self) -> Result<(), Self> {
        if self.0.starts_with('*') || more.0.starts_with('*') {
            return Err(more);
        }
        self.0 += &more.0;
        Ok(())
    }

    fn headed(&self, head: &str) -> Self {
        Text(self.0.headed(head))
    }

    fn pack(&self, to: &mut Vec<u8>) {
        Packer(to).str(&self.0);
    }

    fn unpack(from: &[u8]) -> Option<Self> {
        Reader(from).str().map(text)
    }
}

pub fn text(said: &str) -> Text {
    Text(said.to_string())
}
