use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Barrier;
use std::thread;

use super::*;

/// A file in a folder of its own, which goes with it.
struct Own(PathBuf);

impl Own {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("karyo-file-{}-{count}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir(&folder).unwrap();
        Own(folder)
    }

    fn file(&self) -> PathBuf {
        self.0.join("session")
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn put(storage: &FileStorage, no: u64, bytes: &[u8]) -> Result<(), StorageError> {
    storage.write(&[Item::Row { no, name: "a", bytes }])
}

fn numbers(storage: &FileStorage) -> Vec<u64> {
    let mut all = Vec::new();
    let mut each = |no, name: &str, bytes: &[u8]| {
        assert_eq!((name, bytes[0]), ("a", no as u8));
        all.push(no);
    };
    storage.rows(0, &mut each).unwrap();
    all
}

/// Three batches, and where each ends.
fn three(own: &Own) -> (Vec<u8>, Vec<usize>) {
    let storage = FileStorage::open(own.file()).unwrap();
    let ends = (1..4).map(|no| {
        put(&storage, no, &[no as u8; 40]).unwrap();
        fs::metadata(own.file()).unwrap().len() as usize
    });
    let ends = ends.collect();
    (fs::read(own.file()).unwrap(), ends)
}

#[test]
fn it_keeps_rows_and_states_and_the_later_one_counts() {
    let own = Own::new();
    let storage = FileStorage::open(own.file()).unwrap();
    assert!(!own.file().exists(), "it begins with the first row");
    let state = |bytes| Item::State { name: "a", key: "k", bytes };
    storage
        .write(&[state(b"old"), Item::Row { no: 7, name: "a", bytes: &[7] }])
        .unwrap();
    put(&storage, 3, &[3; 300]).unwrap();
    storage
        .write(&[
            state(b"new"),
            Item::Row { no: 7, name: "a", bytes: &[7, 7] },
        ])
        .unwrap();
    for storage in [storage, FileStorage::open(own.file()).unwrap()] {
        assert_eq!(numbers(&storage), [3, 7]);
        let mut last = Vec::new();
        storage
            .rows(3, &mut |_, _, bytes| last = bytes.to_vec())
            .unwrap();
        assert_eq!(last, [7, 7]);
        assert_eq!(storage.state("a", "k").unwrap().unwrap(), b"new");
        assert_eq!(storage.state("a", "other").unwrap(), None);
    }
}

#[test]
fn wherever_the_power_fails_the_batches_before_are_there_and_it_goes_on() {
    let own = Own::new();
    let (whole, ends) = three(&own);
    // The disk may have given the file its length and not its bytes.
    for fill in [0, 1000] {
        for cut in 0..whole.len() {
            let mut bytes = whole[..cut].to_vec();
            bytes.resize(cut + fill, 0);
            fs::write(own.file(), &bytes).unwrap();
            let storage = FileStorage::open(own.file()).unwrap();
            let count = ends.iter().filter(|end| **end <= cut).count() as u64;
            assert_eq!(numbers(&storage), (1..=count).collect::<Vec<_>>(), "cut at {cut}");
            assert_eq!(fs::read(own.file()).unwrap(), bytes, "to read changes nothing");
            put(&storage, count + 1, &[count as u8 + 1; 9]).unwrap();
            put(&storage, count + 2, &[count as u8 + 2; 9]).unwrap();
            let all: Vec<u64> = (1..=count + 2).collect();
            assert_eq!(numbers(&storage), all);
            assert_eq!(numbers(&FileStorage::open(own.file()).unwrap()), all, "cut at {cut}");
        }
    }
}

#[test]
fn what_was_whole_once_is_not_passed_over() {
    let own = Own::new();
    let (whole, ends) = three(&own);
    for at in 0..ends[1] {
        let mut bytes = whole.clone();
        bytes[at] ^= 0x10;
        fs::write(own.file(), &bytes).unwrap();
        let why = FileStorage::open(own.file()).err().unwrap().0;
        let place = if at < ends[0] { HEAD.len() } else { ends[0] };
        let expected = match at {
            0..6 => "no session of Karyo".into(),
            6..8 => "of a later Karyo".into(),
            _ => format!("damaged at byte {place}"),
        };
        assert!(why.contains(&expected), "at {at}: {why}");
        assert_eq!(fs::read(own.file()).unwrap(), bytes);
    }
    // A record of another place, such as one inside a row, is none.
    fs::write(own.file(), [&whole[..ends[0]], b"x", &whole[ends[0]..]].concat()).unwrap();
    assert_eq!(numbers(&FileStorage::open(own.file()).unwrap()), [1]);
}

#[test]
fn a_file_of_somebody_else_and_a_folder_that_is_not_there() {
    let own = Own::new();
    fs::write(own.file(), b"a letter to somebody").unwrap();
    let why = FileStorage::open(own.file()).err().unwrap().0;
    assert!(why.contains("no session of Karyo") && why.contains("session"), "{why}");
    assert!(FileStorage::open(own.0.join("no").join("session")).is_err());
}

#[test]
fn who_has_not_read_what_another_wrote_is_refused_from_then_on() {
    let own = Own::new();
    three(&own);
    let (one, other) = (FileStorage::open(own.file()), FileStorage::open(own.file()));
    let (one, other) = (one.unwrap(), other.unwrap());
    put(&one, 4, &[4]).unwrap();
    for _ in 0..2 {
        let why = put(&other, 4, &[99]).unwrap_err().0;
        assert!(why.contains("another program"), "{why}");
    }
    // It changes nothing for the first one.
    put(&one, 5, &[5]).unwrap();
    assert_eq!(numbers(&FileStorage::open(own.file()).unwrap()), [1, 2, 3, 4, 5]);
}

#[test]
fn of_two_that_write_at_the_same_moment_one_wins_and_the_other_knows() {
    for round in 0..150 {
        let own = Own::new();
        if round % 2 == 0 {
            three(&own);
        }
        let start = Barrier::new(2);
        let write = |mark: u8| {
            let storage = FileStorage::open(own.file()).unwrap();
            start.wait();
            let row = |no| storage.write(&[Item::Row { no, name: "both", bytes: &[mark] }]);
            let kept = (10..13).filter(|no| row(*no).is_ok());
            kept.map(|no| (no, mark)).collect::<Vec<_>>()
        };
        let kept = thread::scope(|scope| {
            let all = [1, 2].map(|mark| scope.spawn(move || write(mark)));
            all.map(|one| one.join().unwrap()).concat()
        });
        let mut found = Vec::new();
        let storage = FileStorage::open(own.file()).unwrap();
        storage
            .rows(9, &mut |no, _, bytes| found.push((no, bytes[0])))
            .unwrap();
        // The other tries on meanwhile, and keeps the winner from none of its rows.
        let all_of = |mark| [(10, mark), (11, mark), (12, mark)];
        assert!(kept == all_of(1) || kept == all_of(2), "{kept:?}");
        assert_eq!(found, kept);
    }
}
