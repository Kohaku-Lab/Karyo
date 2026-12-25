//! Which readers can read the rows of a session.

use crate::creature::vocab::{Packer, Reader};

/// The format of the rows. A row, a field or a word that is new adds one.
pub const VERSION: u64 = 1;
/// The format a reader must know at least. It becomes `VERSION` when somebody who passes over
/// what is new would read something false.
const NEEDS: u64 = 1;
/// The session itself, as one of its names. It has the state `format`.
pub(super) const NAME: &str = "";
pub(super) const KEY: &str = "format";

pub(super) fn bytes() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut to = Packer(&mut bytes);
    to.map(2);
    for (name, value) in [("version", VERSION), ("needs", NEEDS)] {
        to.str(name);
        to.uint(value);
    }
    bytes
}

/// The version of the rows and what a reader must know, as `bytes` has them.
pub(super) fn read(bytes: &[u8]) -> Option<(u64, u64)> {
    let mut from = Reader(bytes);
    let (mut version, mut needs) = (0, 0);
    for _ in 0..from.map()? {
        match from.str()? {
            "version" => version = from.uint()?,
            "needs" => needs = from.uint()?,
            _ => drop(from.value()?),
        }
    }
    Some((version, needs))
}
