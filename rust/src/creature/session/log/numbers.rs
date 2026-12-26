//! One numbering for all writers, and what waits to be written.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::format;
use crate::creature::storage::{Item, Storage, StorageError};
use crate::creature::vocab::{Content, RowNo};

pub(in crate::creature::session) enum Kept {
    Row {
        no: RowNo,
        name: Arc<str>,
        bytes: Vec<u8>,
    },
    State {
        no: RowNo,
        name: Arc<str>,
        key: String,
        bytes: Vec<u8>,
    },
}

impl Kept {
    fn no(&self) -> RowNo {
        match self {
            Kept::Row { no, .. } | Kept::State { no, .. } => *no,
        }
    }

    fn item(&self) -> Item<'_> {
        match self {
            Kept::Row { no, name, bytes } => Item::Row { no: *no, name, bytes },
            Kept::State { name, key, bytes, .. } => Item::State { name, key, bytes },
        }
    }
}

#[derive(Default)]
struct Book {
    /// The format of the rows is to be written with the next of them.
    is_new: bool,
    last: RowNo,
    /// Up to here all is on disk.
    done: RowNo,
    waits: Vec<Arc<Kept>>,
    writers: BTreeSet<Arc<str>>,
}

impl Book {
    /// Besides the session itself, whose name nobody can have.
    fn has_no_writer(&self) -> bool {
        self.writers.len() <= 1
    }
}

struct Inside {
    storage: Arc<dyn Storage>,
    book: Mutex<Book>,
    /// Held while the storage writes, so that batches keep their order. A writer never
    /// waits for it.
    writing: Mutex<()>,
}

/// Shared by its writers: a clone is the same session.
#[derive(Clone)]
pub struct Session(Arc<Inside>);

fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    pub fn open(storage: Arc<dyn Storage>) -> Result<Self, StorageError> {
        let found = storage.state(format::NAME, format::KEY)?;
        let (version, needs) = match &found {
            Some(bytes) => format::read(bytes)
                .ok_or_else(|| StorageError("the format of the session cannot be read".into()))?,
            None => (0, 0),
        };
        if needs > format::VERSION {
            let why = format!(
                "the session needs a reader of format {needs}, this is {}",
                format::VERSION
            );
            return Err(StorageError(why));
        }
        let mut last = 0;
        storage.rows(0, &mut |no, _, _| last = no)?;
        let is_new = version < format::VERSION;
        let writers = BTreeSet::from([format::NAME.into()]);
        let book = Book { is_new, last, done: last, writers, ..Book::default() };
        Ok(Session(Arc::new(Inside {
            storage,
            book: Mutex::new(book),
            writing: Mutex::new(()),
        })))
    }

    /// Take this name for one writer. False when somebody has it. The first writer claims the
    /// storage.
    pub(in crate::creature::session) fn take_name(
        &self,
        name: &Arc<str>,
    ) -> Result<bool, StorageError> {
        let mut book = locked(&self.0.book);
        if book.writers.contains(name) {
            return Ok(false);
        }
        if book.has_no_writer() {
            self.0.storage.claim()?;
        }
        Ok(book.writers.insert(name.clone()))
    }

    pub(in crate::creature::session) fn free_name(&self, name: &str) {
        let mut book = locked(&self.0.book);
        book.writers.remove(name);
        if book.has_no_writer() {
            self.0.storage.release();
        }
    }

    /// Put on disk what waits. Returns the number up to which all is there, at least `up_to`.
    /// This is the only thing here that waits. After a fault everything waits as before.
    pub fn commit(&self, up_to: RowNo) -> Result<RowNo, StorageError> {
        let _writing = locked(&self.0.writing);
        let (batch, is_new) = {
            let book = locked(&self.0.book);
            if book.done >= up_to && up_to > 0 || book.waits.is_empty() {
                return Ok(book.done);
            }
            (book.waits.clone(), book.is_new)
        };
        let bytes = format::bytes();
        let format = Item::State { name: format::NAME, key: format::KEY, bytes: &bytes };
        let items: Vec<Item<'_>> = is_new
            .then_some(format)
            .into_iter()
            .chain(batch.iter().map(|kept| kept.item()))
            .collect();
        self.0.storage.write(&items)?;
        let mut book = locked(&self.0.book);
        book.is_new = false;
        book.waits.drain(..batch.len());
        book.done = batch.last().map_or(book.done, |kept| kept.no());
        Ok(book.done)
    }

    /// Give every row behind `after`, of one name or of all, in their order.
    pub fn rows(
        &self,
        name: Option<&str>,
        after: RowNo,
        each: &mut dyn FnMut(RowNo, &str, &[u8]),
    ) -> Result<(), StorageError> {
        // What is not on disk yet is copied first, so that no row is missed between the two.
        let waits = locked(&self.0.book).waits.clone();
        let mut last = after;
        let mut wanted = |no: RowNo, of: &str, bytes: &[u8]| {
            if no > last && name.is_none_or(|name| name == of) {
                each(no, of, bytes);
            }
            last = last.max(no);
        };
        self.0.storage.rows(after, &mut wanted)?;
        for kept in &waits {
            if let Kept::Row { no, name: of, bytes } = &**kept {
                wanted(*no, of, bytes);
            }
        }
        Ok(())
    }

    pub fn get<C: Content>(&self, name: &str, key: &str) -> Result<Option<C>, StorageError> {
        let waits = locked(&self.0.book).waits.clone();
        for kept in waits.iter().rev() {
            match &**kept {
                Kept::State { name: of, key: at, bytes, .. } if **of == *name && at == key => {
                    return Ok(C::unpack(bytes));
                }
                _ => {}
            }
        }
        Ok(self
            .0
            .storage
            .state(name, key)?
            .and_then(|bytes| C::unpack(&bytes)))
    }

    /// The names that have written, in the order of their first rows.
    pub fn names(&self) -> Result<Vec<String>, StorageError> {
        let mut names: Vec<String> = Vec::new();
        self.rows(None, 0, &mut |_, name, _| {
            if !names.iter().any(|one| one == name) {
                names.push(name.to_string());
            }
        })?;
        Ok(names)
    }

    pub(in crate::creature::session) fn put(&self, one: impl FnOnce(RowNo) -> Kept) -> RowNo {
        let mut book = locked(&self.0.book);
        book.last += 1;
        let no = book.last;
        book.waits.push(Arc::new(one(no)));
        no
    }
}
