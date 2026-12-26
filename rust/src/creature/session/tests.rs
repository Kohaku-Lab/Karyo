//! The session alone: several writers, faults of the disk, and what is read again.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::Session;
use crate::creature::conversation::{Line, Message, Piece, Role};
use crate::creature::protocol::{Recorder, Row};
use crate::creature::storage::{Item, MemoryStorage, Storage, StorageError};
use crate::creature::vocab::testing::{text, Text};
use crate::creature::vocab::{CallEnd, EventKind, Packer, Reader, When};

fn says(said: &str) -> Message<Text> {
    Message::new(Role::User, text(said))
}

fn rows(session: &Session, name: Option<&str>) -> Vec<(u64, String)> {
    let mut found = Vec::new();
    session
        .rows(name, 0, &mut |no, name, _| found.push((no, name.to_string())))
        .unwrap();
    found
}

#[test]
fn many_writers_have_one_numbering() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    std::thread::scope(|scope| {
        for name in ["a", "b", "c"] {
            let session = session.clone();
            scope.spawn(move || {
                let mut writer = session.writer(name).unwrap();
                for _ in 0..200 {
                    let no = Recorder::<Text>::row(&mut writer, Row::TurnBegan);
                    if no.is_multiple_of(7) {
                        assert!(session.commit(no).unwrap() >= no);
                    }
                }
            });
        }
    });
    session.commit(0).unwrap();
    let all = rows(&session, None);
    assert_eq!(all.iter().map(|(no, _)| *no).collect::<Vec<_>>(), (1..=600).collect::<Vec<_>>());
    assert_eq!(rows(&session, Some("b")).len(), 200);
}

#[test]
fn a_name_has_one_writer_at_a_time() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let writer = session.writer("a").unwrap();
    assert!(session.writer("a").is_err());
    drop(writer);
    assert!(session.writer("a").is_ok());
}

/// A disk that is full until it is told otherwise.
#[derive(Default)]
struct Full(MemoryStorage, AtomicBool);

impl Storage for Full {
    fn write(&self, batch: &[Item<'_>]) -> Result<(), StorageError> {
        match self.1.load(Ordering::Relaxed) {
            true => self.0.write(batch),
            false => Err(StorageError("the disk is full".into())),
        }
    }

    fn rows(&self, after: u64, each: &mut dyn FnMut(u64, &str, &[u8])) -> Result<(), StorageError> {
        self.0.rows(after, each)
    }

    fn state(&self, name: &str, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        self.0.state(name, key)
    }
}

#[test]
fn what_the_disk_refused_is_written_later() {
    let disk = Arc::new(Full::default());
    let session = Session::open(disk.clone()).unwrap();
    let mut writer = session.writer("a").unwrap();
    writer.set("mood", &text("calm"));
    let row = Recorder::<Text>::row(&mut writer, Row::TurnBegan);
    assert!(session.commit(row).is_err());
    assert_eq!(rows(&session, None).len(), 1, "it can be read all the same");
    Recorder::<Text>::row(&mut writer, Row::TurnBegan);
    disk.1.store(true, Ordering::Relaxed);
    assert_eq!(session.commit(row).unwrap(), 3);
    let again = Session::open(disk).unwrap();
    assert_eq!(rows(&again, None).len(), 2);
    assert_eq!(again.get("a", "mood").unwrap(), Some(text("calm")));
}

#[test]
fn a_line_of_another_name_is_found() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let (mut one, mut two) = (session.writer("one").unwrap(), session.writer("two").unwrap());
    let mut old = Line::default();
    old.add(says("first"), &mut one).unwrap();
    old.add(says("second"), &mut one).unwrap();
    let new = Piece::New(says("instead"));
    let mut bud = old
        .grow(&[Piece::Old { from: 0, to: Some(1) }, new], &mut two)
        .unwrap();
    old.add(says("third"), &mut one).unwrap();
    bud.add(says("and on"), &mut two).unwrap();
    for (name, is) in [("one", &old), ("two", &bud)] {
        let read = session.resume_point::<Text>(name).unwrap().line;
        assert_eq!(read.messages(), is.messages(), "{name}");
        assert!(read.is(is));
    }
}

#[test]
fn an_event_is_unread_until_a_message_or_nobody_has_it() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let mut writer = session.writer("a").unwrap();
    let mut events = Vec::new();
    for said in ["one", "two", "three"] {
        let content = text(said);
        let (sender, kind, when) = ("ann", EventKind::Person, When::Shared);
        events.push(writer.row(Row::Event { content: &content, sender, kind, when }));
    }
    let mut line = Line::default();
    line.add(Message { source_rows: vec![events[0]], ..says("one") }, &mut writer)
        .unwrap();
    Recorder::<Text>::row(&mut writer, Row::EventsDropped(&events[1..2]));
    let unread = session.resume_point::<Text>("a").unwrap().unread_events;
    assert_eq!(
        unread
            .iter()
            .map(|one| one.content.0.as_str())
            .collect::<Vec<_>>(),
        ["three"]
    );
}

#[test]
fn every_length_of_a_value_is_read_as_it_was_packed() {
    for length in [0, 15, 16, 31, 32, 255, 256, 65_535, 65_536] {
        let mut bytes = Vec::new();
        let mut to = Packer(&mut bytes);
        to.map(1);
        to.str(&"k".repeat(length));
        to.list(length);
        (0..length).for_each(|at| to.uint(at as u64 * 0x1_0001));
        to.bin(&vec![7; length]);
        [i64::MIN, -1].into_iter().for_each(|value| to.int(value));
        to.float(0.5);
        to.nil();
        to.bool(true);
        let mut from = Reader(&bytes);
        let mut passed = from;
        assert_eq!(from.map(), Some(1));
        assert_eq!(from.str().map(str::len), Some(length));
        assert_eq!(from.list(), Some(length));
        assert!((0..length).all(|at| from.uint() == Some(at as u64 * 0x1_0001)));
        assert_eq!((0..6).filter(|_| from.value().is_some()).count(), 6);
        assert!(from.0.is_empty() && passed.value().is_some());
    }
}

/// How often `words` stand in the rows.
fn times(session: &Session, words: &str) -> usize {
    let mut found = 0;
    let mut look = |_, _: &str, bytes: &[u8]| {
        found += String::from_utf8_lossy(bytes).matches(words).count();
    };
    session.rows(None, 0, &mut look).unwrap();
    found
}

#[test]
fn a_message_refers_to_the_row_that_says_the_same() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let mut writer = session.writer("a").unwrap();
    let mut line = Line::default();
    let ends: Vec<u64> = ["fern", "moss", "clover"]
        .iter()
        .map(|said| {
            writer.row(Row::CallEnded {
                call: 1,
                how: CallEnd::Ok,
                content: &text(said),
                no_wake: false,
            })
        })
        .collect();
    // The second was changed on its way, the third stands in a message with something else.
    for (takes, said) in [
        (vec![ends[0]], "fern"),
        (vec![ends[1]], "moss, in short"),
        (vec![ends[0], ends[2]], "clover"),
    ] {
        line.add(Message { source_rows: takes, ..says(said) }, &mut writer)
            .unwrap();
    }
    assert_eq!(["fern", "moss", "clover"].map(|said| times(&session, said)), [1, 2, 2]);
    // Another writer goes on with the line, and is read without the rows of the first.
    let mut two = session.writer("two").unwrap();
    let mut bud = line
        .grow(&[Piece::Old { from: 0, to: Some(2) }], &mut two)
        .unwrap();
    bud.add(says("and on"), &mut two).unwrap();
    for (name, is) in [("a", &line), ("two", &bud)] {
        let read = session.resume_point::<Text>(name).unwrap().line;
        assert_eq!(read.messages(), is.messages(), "{name}");
    }
}

#[test]
fn a_writer_does_not_keep_every_result_in_memory() {
    let session = Session::open(Arc::new(MemoryStorage::default())).unwrap();
    let mut writer = session.writer("a").unwrap();
    let mut line = Line::default();
    let large = "leaf ".repeat(100_000);
    let mut ends = Vec::new();
    for no in 0..4 {
        let content = text(&format!("{no} {large}"));
        ends.push(writer.row(Row::CallEnded {
            call: 1,
            how: CallEnd::Ok,
            content: &content,
            no_wake: false,
        }));
    }
    // The first is forgotten, so its message has the words itself.
    for (no, end) in ends.into_iter().enumerate() {
        line.add(
            Message { source_rows: vec![end], ..says(&format!("{no} {large}")) },
            &mut writer,
        )
        .unwrap();
    }
    assert_eq!([times(&session, "0 leaf"), times(&session, "3 leaf")], [2, 1]);
    assert_eq!(session.resume_point::<Text>("a").unwrap().line.messages(), line.messages());
}
