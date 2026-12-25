//! A session that lives as long as the program.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{Item, Storage, StorageError};

#[derive(Debug, Default)]
struct Kept {
    rows: BTreeMap<u64, (String, Vec<u8>)>,
    states: BTreeMap<(String, String), Vec<u8>>,
}

#[derive(Debug, Default)]
pub struct MemoryStorage(Mutex<Kept>);

impl MemoryStorage {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Storage for MemoryStorage {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let mut kept = self.kept();
        for item in batch {
            match *item {
                Item::Row { no, name, bytes } => {
                    kept.rows.insert(no, (name.to_string(), bytes.to_vec()));
                }
                Item::State { name, key, bytes } => {
                    kept.states
                        .insert((name.to_string(), key.to_string()), bytes.to_vec());
                }
            }
        }
        Ok(())
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        for (no, (name, bytes)) in self.kept().rows.range(after + 1..) {
            each(*no, name, bytes);
        }
        Ok(())
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self
            .kept()
            .states
            .get(&(name.to_string(), key.to_string()))
            .cloned())
    }
}
