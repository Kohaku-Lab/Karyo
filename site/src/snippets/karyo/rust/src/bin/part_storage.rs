use std::{collections::HashMap, sync::Arc, sync::Mutex};

use karyo::creature::protocol::{Recorder, Row};
use karyo::creature::session::Session;
use karyo::creature::storage::{Item, Storage, StorageError};

#[derive(Default)]
struct MyStorage {
    rows: Mutex<Vec<(u64, String, Vec<u8>)>>,
    states: Mutex<HashMap<(String, String), Vec<u8>>>,
}

impl Storage for MyStorage {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let (mut rows, mut states) =
            (self.rows.lock().unwrap(), self.states.lock().unwrap());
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
        let rows = self.rows.lock().unwrap();
        rows.iter()
            .filter(|row| row.0 > after)
            .for_each(|(no, name, bytes)| each(*no, name, bytes));
        Ok(())
    }

    fn state(
        &self,
        name: &str,
        key: &str,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self
            .states
            .lock()
            .unwrap()
            .get(&(name.into(), key.into()))
            .cloned())
    }
}

fn main() {
    let storage = Arc::new(MyStorage::default());
    let session = Session::open(storage.clone()).unwrap();
    session.writer("ann").unwrap().row(Row::Other {
        kind: "note",
        content: &"moved the fern".to_string(),
    });
    session.commit(0).unwrap();
    println!("{:?}", Session::open(storage).unwrap().names().unwrap());
}
