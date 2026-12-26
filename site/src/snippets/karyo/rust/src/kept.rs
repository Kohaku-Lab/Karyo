use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};

use karyo::creature::session::Session;
use karyo::creature::storage::{Item, MemoryStorage, Storage, StorageError};
use serde_json::{from_str, json, Value};

use crate::host::Opened;

type States = BTreeMap<(String, String), Vec<u8>>;

/// The session in this file, where its agent stands, and what writes down
/// what comes next.
pub fn open(name: &str) -> io::Result<Opened> {
    go_on(Arc::new(FileStorage::open(name)?))
}

/// The same for a session that lives as long as the program.
pub fn in_memory() -> io::Result<Opened> {
    go_on(Arc::new(MemoryStorage::default()))
}

fn go_on(storage: Arc<dyn Storage>) -> io::Result<Opened> {
    let other = |why: StorageError| io::Error::other(why.0);
    let session = Session::open(storage).map_err(other)?;
    let resume = session.resume_point("agent").map_err(other)?;
    let writer = session.writer("agent").map_err(io::Error::other)?;
    Ok((session, resume, Box::new(writer)))
}

/// Each line is one batch, and a line that is not whole does not count.
struct FileStorage(Mutex<(File, Vec<(u64, String, Vec<u8>)>, States)>);

fn fault(why: impl ToString) -> StorageError {
    StorageError(why.to_string())
}

impl FileStorage {
    fn open(name: &str) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        let mut file = options.open(name)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        text.truncate(text.rfind('\n').map_or(0, |at| at + 1));
        file.set_len(text.len() as u64)?;
        file.seek(SeekFrom::End(0))?;
        let (mut rows, mut states) = (Vec::new(), States::new());
        for line in text.lines() {
            let batch: Vec<(Option<u64>, String, String, Vec<u8>)> =
                from_str(line)?;
            for (no, name, key, bytes) in batch {
                match no {
                    Some(no) => rows.push((no, name, bytes)),
                    None => drop(states.insert((name, key), bytes)),
                }
            }
        }
        Ok(FileStorage(Mutex::new((file, rows, states))))
    }
}

impl Storage for FileStorage {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let line: Vec<Value> = batch
            .iter()
            .map(|item| match item {
                Item::Row { no, name, bytes } => json!([no, name, "", bytes]),
                Item::State { name, key, bytes } => {
                    json!([null, name, key, bytes])
                }
            })
            .collect();
        let (file, rows, states) = &mut *self.0.lock().map_err(fault)?;
        file.write_all(format!("{}\n", json!(line)).as_bytes())
            .and_then(|_| file.sync_data())
            .map_err(fault)?;
        for item in batch {
            match *item {
                Item::Row { no, name, bytes } => {
                    rows.push((no, name.into(), bytes.into()))
                }
                Item::State { name, key, bytes } => drop(
                    states.insert((name.into(), key.into()), bytes.into()),
                ),
            }
        }
        Ok(())
    }

    fn rows(
        &self,
        after: u64,
        each: &mut dyn FnMut(u64, &str, &[u8]),
    ) -> Result<(), StorageError> {
        for (no, name, bytes) in
            self.0.lock().map_err(fault)?.1.iter().filter(|row| row.0 > after)
        {
            each(*no, name, bytes);
        }
        Ok(())
    }

    fn state(
        &self,
        name: &str,
        key: &str,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self
            .0
            .lock()
            .map_err(fault)?
            .2
            .get(&(name.into(), key.into()))
            .cloned())
    }
}
