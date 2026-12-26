//! The rows of a session whose storage is the host.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::creature::storage::{Item, Storage, StorageError};

/// Its number, who wrote it, and its bytes. Row 0 says which format the others have.
pub type KeptRow = (u64, String, Vec<u8>);

/// What the host gave at the beginning, and what it has not said it keeps yet. The agents of a
/// session share it.
#[derive(Default)]
pub struct Shelf {
    given: Mutex<Vec<KeptRow>>,
    owed: Mutex<Vec<KeptRow>>,
}

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// Take rows in any order to be read. Of two with one number the later counts. Without
    /// `gaps` every number is a row, so one that is not there was lost; only the last ones can be
    /// missing without a trace.
    pub fn give(&self, mut given: Vec<KeptRow>, gaps: bool) -> Result<(), String> {
        given.extend(locked(&self.owed).iter().cloned());
        given.sort_by_key(|(no, ..)| *no);
        let mut rows: Vec<KeptRow> = Vec::with_capacity(given.len());
        for row in given {
            rows.pop_if(|(no, ..)| *no == row.0);
            let next = rows.last().map_or(0, |(no, ..)| no + 1);
            if row.0 != next && !gaps {
                return Err(format!("row {next} is missing, and there is a row {}", row.0));
            }
            rows.push(row);
        }
        *locked(&self.given) = rows;
        Ok(())
    }

    /// What was given has been read.
    pub fn is_read(&self) {
        locked(&self.given).clear();
    }

    /// Everything that the host has to keep, again and again until it `has` it. More of it may
    /// be there than the core needs. Returns the last of it.
    pub fn owed(&self, look: impl FnOnce(&[KeptRow])) -> u64 {
        let owed = locked(&self.owed);
        look(&owed);
        owed.iter().map(|(no, ..)| *no).max().unwrap_or(0)
    }

    /// The host has everything up to this row.
    pub fn has(&self, up_to: u64) {
        locked(&self.owed).retain(|(no, ..)| *no > up_to);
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
