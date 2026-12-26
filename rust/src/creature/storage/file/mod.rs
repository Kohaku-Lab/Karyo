//! A session in one file that only grows.

mod claim;
mod format;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{Item, Storage, StorageError};
use claim::Claim;
use format::{Begin, BEFORE, HEAD};

/// A session in one file, which the storages of the same name for Python and Node read too.
///
/// What was written is on the disk itself when `write` returns, also when the power fails then.
/// One program at a time writes to a file: while a kernel is open on it, another one is refused and
/// hears who has it. When a program ends, also when it is killed, the file is free. The rows are read from the file when they are asked for; only where they stand is
/// kept in memory.
pub struct FileStorage {
    path: PathBuf,
    inside: Mutex<Inside>,
}

/// Where the bytes of a row are.
struct Place {
    name: Arc<str>,
    at: u64,
    length: usize,
}

#[derive(Default)]
struct Inside {
    /// Both are there from the first use on.
    reads: Option<BufReader<File>>,
    appends: Option<File>,
    rows: BTreeMap<u64, Place>,
    states: BTreeMap<(String, String), Vec<u8>>,
    names: Vec<Arc<str>>,
    /// Behind the last whole record; 0 when the file has not begun.
    end: u64,
    /// How long the file was when it was looked at last.
    size: u64,
    /// The first bytes of a record that the disk refused, and that may stand there all the same.
    refused: Option<Vec<u8>>,
    /// Somebody else has written.
    is_lost: bool,
    /// While somebody here writes.
    claim: Option<Claim>,
}

impl FileStorage {
    /// A file that is not there begins with the first row. One that is damaged, of a later Karyo
    /// or no session at all is refused, and stays as it is.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref().to_path_buf();
        let mut inside = Inside::default();
        match File::open(&path) {
            Ok(file) => {
                inside.reads = Some(BufReader::new(file));
                inside.catch_up().map_err(|why| fault(&path, why))?;
            }
            Err(why) if why.kind() == ErrorKind::NotFound && folder(&path).is_dir() => {}
            Err(why) => return Err(fault(&path, why)),
        }
        Ok(FileStorage { path, inside: Mutex::new(inside) })
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Storage for FileStorage {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        let mut inside = self.inside();
        let is_brief = inside.claim.is_none();
        let written = inside
            .claim(&self.path)
            .and_then(|()| inside.write(&self.path, batch));
        if is_brief {
            inside.claim = None;
        }
        written.map_err(|why| fault(&self.path, why))
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        let mut inside = self.inside();
        let Inside { reads: Some(reads), rows, .. } = &mut *inside else {
            return Ok(());
        };
        let mut bytes = Vec::new();
        let mut at = reads
            .stream_position()
            .map_err(|why| fault(&self.path, why))?;
        for (no, place) in rows.range(after.saturating_add(1)..) {
            bytes.resize(place.length, 0);
            // What is read already is not read again.
            let read = reads
                .seek_relative(place.at as i64 - at as i64)
                .and_then(|()| reads.read_exact(&mut bytes));
            read.map_err(|why| fault(&self.path, why))?;
            at = place.at + place.length as u64;
            each(*no, &place.name, &bytes);
        }
        Ok(())
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        let key = (name.to_string(), key.to_string());
        Ok(self.inside().states.get(&key).cloned())
    }

    /// It fails as well when somebody has written since the file was read here.
    fn claim(&self) -> Result<(), StorageError> {
        let mut inside = self.inside();
        let had = inside.claim.is_some();
        let claimed = inside
            .claim(&self.path)
            .and_then(|()| inside.look(&self.path));
        if claimed.is_err() && !had {
            inside.claim = None;
        }
        claimed.map_err(|why| fault(&self.path, why))
    }

    fn release(&self) {
        self.inside().claim = None;
    }
}

fn fault(path: &Path, why: io::Error) -> StorageError {
    StorageError(format!("{}: {why}", path.display()))
}

fn folder(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    }
}

fn taken() -> io::Error {
    io::Error::other("another program has written to it since it was opened here; open it again")
}

impl Inside {
    /// Read what stands behind the last whole record. Returns how many records those are.
    fn catch_up(&mut self) -> io::Result<usize> {
        let mut bytes = Vec::new();
        if let Some(reads) = &mut self.reads {
            reads.seek(SeekFrom::Start(self.end))?;
            reads.read_to_end(&mut bytes)?;
        }
        self.size = self.end + bytes.len() as u64;
        let mut rest = &bytes[..];
        if self.end == 0 {
            match format::begin(&bytes) {
                Begin::Nothing => return Ok(0),
                Begin::Rows => {}
                Begin::Later(version) => {
                    let why = format!("it is of a later Karyo, in version {version} of the format");
                    return Err(io::Error::other(why));
                }
                Begin::Other => return Err(io::Error::other("this is no session of Karyo")),
            }
            self.end = HEAD.len() as u64;
            rest = &bytes[HEAD.len()..];
        }
        let mut found = Vec::new();
        let read = format::batches(rest, self.end, &mut |at, batch| {
            let mut all = Vec::new();
            format::items(batch, &mut |item, place| all.push((item, place)))?;
            found.push((at + BEFORE as u64, all));
            Some(())
        });
        self.end = read.map_err(|at| {
            io::Error::other(format!("it is damaged at byte {at}: what stands there was whole"))
        })?;
        let count = found.len();
        for (at, all) in found {
            for (item, place) in all {
                self.keep(&item, at + place as u64);
            }
        }
        Ok(count)
    }

    fn keep(&mut self, item: &Item<'_>, at: u64) {
        match *item {
            Item::Row { no, name, bytes } => {
                let known = self.names.iter().find(|one| ***one == *name).cloned();
                let name = known.unwrap_or_else(|| {
                    self.names.push(name.into());
                    self.names[self.names.len() - 1].clone()
                });
                self.rows
                    .insert(no, Place { name, at, length: bytes.len() });
            }
            Item::State { name, key, bytes } => {
                self.states
                    .insert((name.into(), key.into()), bytes.to_vec());
            }
        }
    }

    fn claim(&mut self, path: &Path) -> io::Result<()> {
        if self.claim.is_none() {
            self.claim = Some(Claim::take(path)?);
        }
        Ok(())
    }

    fn write(&mut self, path: &Path, batch: &[Item<'_>]) -> io::Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        self.look(path)?;
        self.opens(path)?;
        let is_new = self.end == 0;
        let (at, gap) = match is_new {
            true => (HEAD.len() as u64, 0),
            false => (self.size, self.size - self.end),
        };
        let record = format::record(batch, at, gap)
            .ok_or_else(|| io::Error::other("more than 4 GB at once"))?;
        let bytes = match is_new {
            true => [&HEAD[..], &record].concat(),
            false => record.clone(),
        };
        let expected = self.size + bytes.len() as u64;
        // Until it is known to be on the disk.
        self.refused = Some(record[..BEFORE].to_vec());
        let Some(appends) = &mut self.appends else {
            return Err(taken());
        };
        let written = appends.write_all(&bytes).and_then(|()| appends.sync_data());
        if let Err(why) = written {
            // Nothing of it stays. When it does all the same, the next look finds it.
            if appends.metadata().is_ok_and(|now| now.len() <= expected) {
                let _ = cut(path, self.size);
            }
            return Err(why);
        }
        let size = appends.metadata()?.len();
        if size != expected && self.first_bytes(at)? != record[..BEFORE] {
            self.is_lost = true;
            return Err(taken());
        }
        if is_new {
            sync_folder(path)?;
        }
        self.refused = None;
        self.size = size;
        self.end = at + record.len() as u64;
        format::items(&record[BEFORE..], &mut |item, place| {
            self.keep(&item, at + (BEFORE + place) as u64);
        });
        Ok(())
    }

    /// Whether the file is as it was left, before something is written to it.
    fn look(&mut self, path: &Path) -> io::Result<()> {
        if self.is_lost {
            return Err(taken());
        }
        if self.reads.is_none() {
            self.reads = match File::open(path) {
                Ok(file) => Some(BufReader::new(file)),
                Err(why) if why.kind() == ErrorKind::NotFound => return Ok(()),
                Err(why) => return Err(why),
            };
        }
        let now = self.reads.as_ref().map(|file| file.get_ref().metadata());
        let size = now.transpose()?.map_or(0, |now| now.len());
        if size != self.size || self.refused.is_some() {
            let before = self.size;
            let is_shorter = size < self.end;
            let count = self.catch_up()?;
            // What the disk refused here may be there: then it counts, and comes once more.
            let at = before.max(HEAD.len() as u64);
            let there = self.first_bytes(at)?;
            let is_own = count == 1 && self.refused == Some(there);
            if is_shorter || count > 0 && !is_own {
                self.is_lost = true;
                return Err(taken());
            }
        }
        Ok(())
    }

    /// Make the file ready to be written to. A beginning that never was whole goes.
    fn opens(&mut self, path: &Path) -> io::Result<()> {
        if self.appends.is_none() {
            let mut options = OpenOptions::new();
            self.appends = Some(options.append(true).create(true).open(path)?);
        }
        if self.reads.is_none() {
            self.reads = Some(BufReader::new(File::open(path)?));
        }
        if self.end == 0 && self.size > 0 {
            cut(path, 0)?;
            self.size = 0;
        }
        Ok(())
    }

    /// The bytes before the batch of the record that stands there.
    fn first_bytes(&mut self, at: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        if let Some(reads) = &mut self.reads {
            reads.seek(SeekFrom::Start(at))?;
            reads.take(BEFORE as u64).read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    }
}

/// A file that is open to append cannot be cut on every system.
fn cut(path: &Path, size: u64) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.set_len(size)
}

/// That the file is there at all is written into its folder.
fn sync_folder(path: &Path) -> io::Result<()> {
    if cfg!(unix) {
        File::open(folder(path))?.sync_all()?;
    }
    Ok(())
}
