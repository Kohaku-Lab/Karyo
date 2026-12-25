//! The rows of a session whose storage is the host.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::creature::storage::{Item, Storage, StorageError};

/// Its number, who wrote it, and its bytes. Row 0 says which format the others have.
pub type KeptRow = (u64, String, Vec<u8>);

/// What the host gave at the beginning, and what it has not said it keeps yet.
#[derive(Default)]
pub struct Shelf {
    given: Mutex<Vec<KeptRow>>,
    owed: Mutex<Vec<KeptRow>>,
    /// What the host was asked to keep last, and the last row that it got with that.
    asked: Mutex<(u64, u64)>,
}

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// Rows in any order. Of two with one number the later counts. Here every number is a row, so
    /// one that is not there was lost; only the last ones can be missing without a trace.
    pub fn new(mut given: Vec<KeptRow>) -> Result<Arc<Self>, String> {
        given.sort_by_key(|(no, ..)| *no);
        let mut rows: Vec<KeptRow> = Vec::with_capacity(given.len());
        for row in given {
            rows.pop_if(|(no, ..)| *no == row.0);
            if row.0 != rows.len() as u64 {
                return Err(format!("row {} is missing, and there is a row {}", rows.len(), row.0));
            }
            rows.push(row);
        }
        Ok(Arc::new(Shelf { given: rows.into(), ..Shelf::default() }))
    }

    /// What was given has been read.
    pub fn is_read(&self) {
        locked(&self.given).clear();
    }

    /// Everything that the host has to keep, again and again until it `has` it. More of it may
    /// be there than the core needs.
    pub fn owed<T>(&self, up_to: u64, look: impl FnOnce(&[KeptRow]) -> T) -> T {
        let owed = locked(&self.owed);
        let last = owed.last().map_or(up_to, |(no, ..)| up_to.max(*no));
        *locked(&self.asked) = (up_to, last);
        look(&owed)
    }

    /// The host has what it was asked to keep up to this row. Returns the last that it has.
    pub fn has(&self, up_to: u64) -> u64 {
        let (asked, last) = *locked(&self.asked);
        let up_to = if up_to >= asked { last } else { up_to };
        locked(&self.owed).retain(|(no, ..)| *no > up_to);
        up_to
    }
}

impl Storage for Shelf {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let mut owed = locked(&self.owed);
        for item in batch {
            owed.push(match *item {
                Item::Row { no, name, bytes } => (no, name.to_string(), bytes.to_vec()),
                Item::State { bytes, .. } => (0, String::new(), bytes.to_vec()),
            });
        }
        Ok(())
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        for (no, name, bytes) in locked(&self.given).iter().filter(|(no, ..)| *no > after) {
            each(*no, name, bytes);
        }
        Ok(())
    }

    fn state(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let given = locked(&self.given);
        let format = given.iter().find(|(no, ..)| *no == 0);
        Ok(format.map(|(.., bytes)| bytes.clone()))
    }
}
