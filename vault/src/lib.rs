//! A session of Karyo in one KohakuVault file.
//!
//! Every value is one value of MessagePack behind the header of KohakuVault, so whoever opens the
//! file with KohakuVault reads a row as a map: its fields, and the name of its `writer`. The rows
//! are in the table `karyo` under `r` and their number, the states under `s`, the length of
//! their name, the name and the key. Numbers are big-endian.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use karyo::creature::storage::{Claim, Item, Storage, StorageError};
use karyo::creature::vocab::{Packer, Reader};
use kohakuvault::{EncodingType, Header, HeaderFlags, KVault, KVaultOptions, HEADER_SIZE};

/// The table of the file that has the session.
pub const TABLE: &str = "karyo";

/// Rows that are read at once.
const AT_ONCE: usize = 1024;
/// Bytes of a page of the file. The journal beside it grows to a thousand of them.
const PAGE_SIZE: u32 = 8192;
const ROW: u8 = b'r';
const STATE: u8 = b's';
const WRITER: &str = "writer";

/// The program may have no other handle on the file that comes with a SQLite of its own.
///
/// One program at a time writes a session to it, and another one is refused and hears who that is.
/// Whoever only reads is let in at any time, and so is whoever uses other tables of the file. The
/// lock is the file `<path>.lock`; see [`without_lock`](Self::without_lock).
pub struct VaultStorage {
    vault: KVault,
    path: PathBuf,
    /// The last row that was read or written here.
    last: AtomicU64,
    /// While somebody here writes.
    claim: Mutex<Option<Claim>>,
    locks: bool,
}

fn fault(why: impl ToString) -> StorageError {
    StorageError(why.to_string())
}

impl VaultStorage {
    pub fn open(path: &str) -> Result<Self, StorageError> {
        let options = KVaultOptions { page_size: PAGE_SIZE, ..KVaultOptions::default() };
        KVault::open_with(path, options.with_table(TABLE))
            .map(|vault| VaultStorage {
                vault,
                path: path.into(),
                last: AtomicU64::new(0),
                claim: Mutex::new(None),
                locks: true,
            })
            .map_err(fault)
    }

    /// For a program that sees to it itself that nobody else writes, with a lock of its own perhaps.
    pub fn without_lock(self) -> Self {
        VaultStorage { locks: false, ..self }
    }

    fn claimed(&self) -> MutexGuard<'_, Option<Claim>> {
        self.claim.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn of_this(&self, why: impl ToString) -> StorageError {
        fault(format!("{}: {}", self.path.display(), why.to_string()))
    }
}

fn row_key(no: u64) -> Vec<u8> {
    [&[ROW][..], &no.to_be_bytes()].concat()
}

fn state_key(name: &str, key: &str) -> Vec<u8> {
    let length = (name.len() as u32).to_be_bytes();
    [&[STATE][..], &length, name.as_bytes(), key.as_bytes()].concat()
}

fn head() -> [u8; HEADER_SIZE] {
    Header::new(EncodingType::MessagePack).encode()
}

/// What stands behind the header. None: it is no plain MessagePack.
fn body(value: &[u8]) -> Option<&[u8]> {
    let header = Header::decode(value).ok()??;
    let is_plain =
        header.encoding == EncodingType::MessagePack && header.flags.as_u8() == HeaderFlags::NONE;
    is_plain.then_some(&value[HEADER_SIZE..])
}

/// A row with its writer as its first field.
fn signed(name: &str, row: &[u8]) -> Option<Vec<u8>> {
    let mut fields = Reader(row);
    let count = fields.map()?;
    let mut value = Vec::with_capacity(HEADER_SIZE + row.len() + name.len() + 12);
    value.extend(head());
    let mut to = Packer(&mut value);
    to.map(count + 1);
    to.str(WRITER);
    to.str(name);
    value.extend(fields.0);
    Some(value)
}

/// The writer and the row without it.
fn parted(value: &[u8]) -> Option<(&str, Vec<u8>)> {
    let mut fields = Reader(body(value)?);
    let count = fields.map()?.checked_sub(1)?;
    (fields.str()? == WRITER).then_some(())?;
    let name = fields.str()?;
    let mut row = Vec::with_capacity(value.len());
    Packer(&mut row).map(count);
    row.extend(fields.0);
    Some((name, row))
}

impl Storage for VaultStorage {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let mut entries = Vec::with_capacity(batch.len());
        for item in batch {
            entries.push(match *item {
                Item::Row { no, name, bytes } => {
                    let value = signed(name, bytes);
                    (row_key(no), value.ok_or_else(|| fault("a row has to be a map"))?)
                }
                Item::State { name, key, bytes } => {
                    (state_key(name, key), [&head()[..], bytes].concat())
                }
            });
        }
        let entries: Vec<_> = entries
            .iter()
            .map(|(key, value)| (key.as_slice(), value.as_slice()))
            .collect();
        self.vault.put_many(&entries).map_err(fault)?;
        let numbers = batch.iter().filter_map(|item| match item {
            Item::Row { no, .. } => Some(*no),
            Item::State { .. } => None,
        });
        self.last
            .fetch_max(numbers.max().unwrap_or(0), Ordering::Relaxed);
        Ok(())
    }

    fn claim(&self) -> Result<(), StorageError> {
        let mut claim = self.claimed();
        // One in memory, no other program can open.
        if !self.locks || claim.is_some() || self.path == Path::new(":memory:") {
            return Ok(());
        }
        let taken = Claim::take(&self.path).map_err(|why| self.of_this(why))?;
        // Rows with the same numbers would take the place of those that somebody wrote meanwhile.
        let last = row_key(self.last.load(Ordering::Relaxed));
        let newer = self.vault.scan_items(Some(&[ROW]), Some(1), Some(&last));
        if !newer.map_err(fault)?.is_empty() {
            return Err(self.of_this(Claim::LATE));
        }
        *claim = Some(taken);
        Ok(())
    }

    fn release(&self) {
        *self.claimed() = None;
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        let mut last = row_key(after);
        loop {
            let page = self
                .vault
                .scan_items(Some(&[ROW]), Some(AT_ONCE), Some(&last))
                .map_err(fault)?;
            for (key, value) in &page {
                let no = key
                    .get(1..)
                    .and_then(|no| no.try_into().ok())
                    .map(u64::from_be_bytes);
                let (Some(no), Some((name, row))) = (no, parted(value)) else {
                    return Err(fault("a row of the session cannot be read"));
                };
                each(no, name, &row);
                self.last.fetch_max(no, Ordering::Relaxed);
            }
            match page.into_iter().next_back() {
                Some((key, _)) => last = key,
                None => return Ok(()),
            }
        }
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let Some(value) = self.vault.get(&state_key(name, key)).map_err(fault)? else {
            return Ok(None);
        };
        let found = body(&value).ok_or_else(|| fault("a state of the session cannot be read"))?;
        Ok(Some(found.to_vec()))
    }
}
