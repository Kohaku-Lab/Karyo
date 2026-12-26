//! The bytes of a session in one file, as
//! [the format](https://github.com/Kohaku-Lab/Karyo/blob/main/docs/format.md) has them.
//!
//! A file begins with [`HEAD`]. Behind it stands a record for each batch. A record says where it
//! stands and how many bytes before it are of no record, so that whatever was not written whole,
//! or was written by somebody who had not read all before it, is told from what counts.

use super::super::Item;
use crate::creature::vocab::{Packer, Reader, Value};

/// The name of the format, and its version.
pub const HEAD: [u8; 8] = *b"karyo\0\x01\0";
/// Bytes before those of a batch.
pub const BEFORE: usize = 24;
const NAME: usize = 6;

pub enum Begin {
    /// Nothing is there, or only what a file has whose first batch was never whole.
    Nothing,
    Rows,
    /// It is of a later Karyo.
    Later(u16),
    Other,
}

pub fn begin(bytes: &[u8]) -> Begin {
    if bytes.starts_with(&HEAD) {
        return Begin::Rows;
    }
    let same = HEAD
        .iter()
        .zip(bytes)
        .take_while(|(one, other)| one == other);
    if bytes[same.count()..].iter().all(|byte| *byte == 0) {
        return Begin::Nothing;
    }
    match bytes.get(NAME..HEAD.len()) {
        Some(version) if bytes.starts_with(&HEAD[..NAME]) => {
            Begin::Later(u16::from_le_bytes([version[0], version[1]]))
        }
        _ => Begin::Other,
    }
}

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut at = 0;
    while at < 256 {
        let (mut sum, mut bit) = (at as u32, 0);
        while bit < 8 {
            sum = (sum >> 1) ^ (0xEDB8_8320 & (sum & 1).wrapping_neg());
            bit += 1;
        }
        table[at] = sum;
        at += 1;
    }
    table
};

/// The CRC-32 of zip and png.
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes
        .iter()
        .fold(!0, |sum, byte| (sum >> 8) ^ TABLE[((sum ^ u32::from(*byte)) & 0xff) as usize])
}

/// The record of a batch that is to stand at `at`, behind `gap` bytes that are of none. None: it
/// is too large.
pub fn record(batch: &[Item<'_>], at: u64, gap: u64) -> Option<Vec<u8>> {
    let mut record = vec![0; BEFORE];
    let mut to = Packer(&mut record);
    to.list(batch.len());
    for item in batch {
        to.list(3);
        match *item {
            Item::Row { no, name, bytes } => {
                to.uint(no);
                to.str(name);
                to.bin(bytes);
            }
            Item::State { name, key, bytes } => {
                to.str(name);
                to.str(key);
                to.bin(bytes);
            }
        }
    }
    let length = u32::try_from(record.len() - BEFORE).ok()?;
    let sum = crc32(&record[BEFORE..]);
    record[0..4].copy_from_slice(&length.to_le_bytes());
    record[4..8].copy_from_slice(&u32::try_from(gap).ok()?.to_le_bytes());
    record[8..16].copy_from_slice(&at.to_le_bytes());
    record[16..20].copy_from_slice(&sum.to_le_bytes());
    let sum = crc32(&record[..20]);
    record[20..24].copy_from_slice(&sum.to_le_bytes());
    Some(record)
}

fn number(bytes: &[u8]) -> u64 {
    let mut whole = [0; 8];
    whole[..bytes.len()].copy_from_slice(bytes);
    u64::from_le_bytes(whole)
}

/// The batch at `at` of `bytes`, which stand at `base` of the file, and the gap before it.
fn whole(bytes: &[u8], base: u64, at: usize) -> Option<(&[u8], u64)> {
    let before = bytes.get(at..at + BEFORE)?;
    let is_here = number(&before[8..16]) == base + at as u64;
    if !is_here || number(&before[20..24]) != u64::from(crc32(&before[..20])) {
        return None;
    }
    let length = number(&before[0..4]) as usize;
    let batch = bytes.get(at + BEFORE..(at + BEFORE).checked_add(length)?)?;
    let is_whole = number(&before[16..20]) == u64::from(crc32(batch));
    is_whole.then(|| (batch, number(&before[4..8])))
}

/// Give the batches of `bytes`, which stand at `base` of a file behind its last whole record,
/// each with its place. Returns where the last of them ends; what follows was never whole. The
/// error is the place of something that was whole once.
pub fn batches<'a>(
    bytes: &'a [u8],
    base: u64,
    each: &mut dyn FnMut(u64, &'a [u8]) -> Option<()>,
) -> Result<u64, u64> {
    let (mut end, mut at) = (0, 0);
    while at < bytes.len() {
        let Some((batch, gap)) = whole(bytes, base, at) else {
            at += 1;
            continue;
        };
        let place = base + end as u64;
        if gap != (at - end) as u64 {
            return Err(place);
        }
        each(base + at as u64, batch).ok_or(base + at as u64)?;
        at += BEFORE + batch.len();
        end = at;
    }
    Ok(base + end as u64)
}

/// The items of a batch, each with the place of its bytes in the batch. None: it is no batch.
pub fn items<'a>(batch: &'a [u8], each: &mut dyn FnMut(Item<'a>, usize)) -> Option<()> {
    let mut from = Reader(batch);
    for _ in 0..from.list()? {
        if from.list()? != 3 {
            return None;
        }
        let first = from.any()?;
        let second = from.str()?;
        let Value::Bin(bytes) = from.any()? else {
            return None;
        };
        let place = batch.len() - from.0.len() - bytes.len();
        let item = match first {
            Value::Uint(no) => Item::Row { no, name: second, bytes },
            Value::Str(name) => Item::State { name, key: second, bytes },
            _ => return None,
        };
        each(item, place);
    }
    from.0.is_empty().then_some(())
}
