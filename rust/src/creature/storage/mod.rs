//! Where the bytes of a session are.

mod claim;
mod file;
mod memory;

use std::fmt;

pub use claim::Claim;
pub use file::FileStorage;
pub use memory::MemoryStorage;

/// Nothing of a batch is on disk, or something cannot be read. Says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError(pub String);

impl fmt::Display for StorageError {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}

impl std::error::Error for StorageError {}

/// One thing to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item<'a> {
    Row {
        no: u64,
        name: &'a str,
        bytes: &'a [u8],
    },
    /// It replaces what the key had.
    State {
        name: &'a str,
        key: &'a str,
        bytes: &'a [u8],
    },
}

/// It may be called from any thread, and it may wait.
pub trait Storage: Send + Sync {
    /// All of the batch is on disk when this returns, or none of it.
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError>;
    /// Gives every row behind `after`, of all names, in the order of their numbers.
    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError>;
    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError>;
    /// The first writer of a session begins: until `release` no other program may write there.
    /// Fails when one does, and says who.
    fn claim(&self) -> Result<(), StorageError> {
        Ok(())
    }
    /// The last writer has gone.
    fn release(&self) {}
}
