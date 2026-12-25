//! A session of Karyo in one KohakuVault file.
//!
//! Every value is one value of MessagePack behind the header of KohakuVault, so whoever opens the
//! file with KohakuVault reads a row as a map: its fields, and the name of its `writer`. The rows
//! are in the table `karyo` under `r` and their number, the states under `s`, the length of
//! their name, the name and the key. Numbers are big-endian.

use karyo::creature::storage::{Item, Storage, StorageError};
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
pub struct VaultStorage(KVault);

fn fault(why: impl ToString) -> StorageError {
    StorageError(why.to_string())
}

impl VaultStorage {
    pub fn open(path: &str) -> Result<Self, StorageError> {
        let options = KVaultOptions { page_size: PAGE_SIZE, ..KVaultOptions::default() };
        KVault::open_with(path, options.with_table(TABLE))
            .map(VaultStorage)
            .map_err(fault)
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
        self.0.put_many(&entries).map(drop).map_err(fault)
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        let mut last = row_key(after);
        loop {
            let page = self
                .0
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
            }
            match page.into_iter().next_back() {
                Some((key, _)) => last = key,
                None => return Ok(()),
            }
        }
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let Some(value) = self.0.get(&state_key(name, key)).map_err(fault)? else {
            return Ok(None);
        };
        let found = body(&value).ok_or_else(|| fault("a state of the session cannot be read"))?;
        Ok(Some(found.to_vec()))
    }
}
