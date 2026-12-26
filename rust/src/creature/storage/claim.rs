//! Who writes to a session: the holder of a file beside it, `<session>.lock`. The system lets go of
//! it when the program ends, however that ends.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::thread::sleep;
use std::time::Duration;

/// How often it is tried to have it, and how long after another.
const TRIES: usize = 10;
const PAUSE: Duration = Duration::from_millis(20);

/// Held until it is dropped.
pub struct Claim {
    path: PathBuf,
    /// None where the disk knows no locks: then only what is written tells two programs apart.
    held: Option<File>,
}

impl Claim {
    /// What somebody is told who has not read what another program wrote.
    pub const LATE: &'static str =
        "another program has written to it since it was opened here; open it again";

    /// Fails when somebody has it, and says who. One that has it for a moment only is waited for:
    /// a single write, a kernel that was killed just now, a scanner that looks at a new file.
    pub fn take(session: &Path) -> io::Result<Self> {
        let mut path = OsString::from(session);
        path.push(".lock");
        let path = PathBuf::from(path);
        let mut tries = 1;
        let mut held = loop {
            match system::lock(&path) {
                Ok(Some(held)) => break held,
                Ok(None) if tries == TRIES => return Err(io::Error::other(who(&path))),
                Err(why) if tries == TRIES || !system::may_pass(&why) => {
                    return Ok(Claim { path, held: None });
                }
                _ => {}
            }
            tries += 1;
            sleep(PAUSE);
        };
        // For people: nothing depends on it.
        let name = std::env::current_exe().unwrap_or_default();
        let name = name.file_name().unwrap_or_default().to_string_lossy();
        let _ = held.set_len(0);
        let _ = writeln!(held, "{} {name}", process::id());
        Ok(Claim { path, held: Some(held) })
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(held) = self.held.take() {
            system::free(held, &self.path);
        }
    }
}

/// Why it cannot be had.
fn who(path: &Path) -> String {
    // Node cannot let others read what it holds on Windows, and writes it beside.
    let mut beside = OsString::from(path);
    beside.push(":who");
    let text = fs::read_to_string(path).or_else(|_| fs::read_to_string(beside));
    let text = text.unwrap_or_default();
    let (number, name) = text.trim().split_once(' ').unwrap_or_default();
    match number.parse::<u32>() {
        Ok(number) if number == process::id() => {
            "this program has it open already: use that session, or close its kernels first".into()
        }
        Ok(number) => {
            format!("process {number} ({name}) has it open, and one program at a time writes to it")
        }
        Err(_) => "another program has it open, and one at a time writes to it".into(),
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    const SHARE_READ: u32 = 1;
    /// `ERROR_ACCESS_DENIED` comes while the file of the one before is being removed.
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;

    /// None when somebody has it. Another that writes is not let in while it is open here.
    pub fn lock(path: &Path) -> io::Result<Option<File>> {
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        options.share_mode(SHARE_READ);
        match options.open(path) {
            Ok(held) => Ok(Some(held)),
            Err(why) if why.raw_os_error() == Some(SHARING_VIOLATION) => Ok(None),
            Err(why) => Err(why),
        }
    }

    pub fn may_pass(why: &io::Error) -> bool {
        why.raw_os_error() == Some(ACCESS_DENIED)
    }

    /// Who has taken it meanwhile keeps it: it cannot be removed then.
    pub fn free(held: File, path: &Path) {
        drop(held);
        let _ = fs::remove_file(path);
    }
}

#[cfg(not(windows))]
mod system {
    use super::*;
    use std::fs::TryLockError;

    /// None when somebody has it.
    pub fn lock(path: &Path) -> io::Result<Option<File>> {
        loop {
            let mut options = OpenOptions::new();
            options.write(true).create(true).truncate(false);
            let held = options.open(path)?;
            match held.try_lock() {
                Ok(()) if is_there(&held, path) => return Ok(Some(held)),
                // The one before has removed it between the two lines above.
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(why)) => return Err(why),
            }
        }
    }

    pub fn may_pass(_: &io::Error) -> bool {
        false
    }

    pub fn free(held: File, path: &Path) {
        let _ = fs::remove_file(path);
        let _ = held.unlock();
    }

    #[cfg(unix)]
    fn is_there(held: &File, path: &Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        let place = |found: fs::Metadata| (found.dev(), found.ino());
        let (held, there) = (held.metadata(), fs::metadata(path));
        held.is_ok_and(|held| there.is_ok_and(|there| place(held) == place(there)))
    }

    #[cfg(not(unix))]
    fn is_there(_: &File, _: &Path) -> bool {
        true
    }
}
