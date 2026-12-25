//! Bytes that nobody should have sent: an error, and never a fault or memory for a promise.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use common::course::{courses, packed};
use common::Dice;
use karyo::creature::wire::{Wire, WireError};
use serde_json::{json, Map, Value};

/// Counts what this thread has taken, and the most it ever had.
struct Counting;

thread_local! {
    static HAS: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
}

fn counts(bytes: isize) {
    let has = HAS.get() + bytes;
    HAS.set(has);
    MOST.set(MOST.get().max(has));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counts(layout.size() as isize);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        counts(-(layout.size() as isize));
        System.dealloc(at, layout)
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The most memory that the work takes at one time, beside what is there.
fn most<T>(work: impl FnOnce() -> T) -> (isize, T) {
    let before = HAS.get();
    MOST.set(before);
    let done = work();
    (MOST.get() - before, done)
}

/// Every way into Karyo from bytes. Returns how many of them took the bytes.
fn everywhere(bytes: &[u8]) -> usize {
    let mut taken = 0;
    if let Ok((mut wire, _)) = Wire::open(bytes) {
        taken += 1 + wire.start(bytes).is_ok() as usize;
        wire.look();
    }
    let mut wire = Wire::open(b"").unwrap().0;
    taken += wire.start(bytes).is_ok() as usize;
    taken += wire.step(bytes).1.is_ok() as usize;
    wire.look();
    taken
}

/// What goes into Karyo in the courses.
fn sent() -> Vec<Value> {
    let steps = courses().into_iter().flat_map(|(_, steps)| steps);
    let given = |step: Map<String, Value>| {
        let (what, given) = step.into_iter().next().unwrap();
        (what != "look" && !given.is_null()).then_some(given)
    };
    steps.filter_map(given).collect()
}

fn bend_bytes(bytes: &mut Vec<u8>, dice: &mut Dice) {
    for _ in 0..1 + dice.roll(3) {
        let at = dice.roll(bytes.len().max(1) as u64) as usize;
        match dice.roll(4) {
            0 => bytes.truncate(at),
            1 if at < bytes.len() => bytes[at] = dice.roll(256) as u8,
            // The marks of long texts, lists and maps, and of kinds that nobody uses.
            2 if at < bytes.len() => bytes[at] = 0xc1 + dice.roll(31) as u8,
            _ => bytes.insert(at.min(bytes.len()), dice.roll(256) as u8),
        }
    }
}

/// Another value in one place, however deep, so that the bytes are right and what they say is not.
fn bend_value(one: &mut Value, others: &[Value], dice: &mut Dice) {
    let inside = match one {
        Value::Array(all) => all.len(),
        Value::Object(all) => all.len(),
        _ => 0,
    };
    if inside > 0 && !dice.one_in(6) {
        let at = dice.roll(inside as u64) as usize;
        match one {
            Value::Array(all) if dice.one_in(8) => all.push(all[at].clone()),
            Value::Array(all) if dice.one_in(8) => drop(all.remove(at)),
            Value::Array(all) => bend_value(&mut all[at], others, dice),
            Value::Object(all) => {
                let name = all.keys().nth(at).unwrap().clone();
                match name.starts_with('$') || !dice.one_in(10) {
                    true if name == "$bytes" => {}
                    true => bend_value(&mut all[&name], others, dice),
                    false => drop(all.shift_remove(&name)),
                }
            }
            _ => {}
        }
        return;
    }
    let any = &others[dice.roll(others.len() as u64) as usize];
    *one = match dice.roll(12) {
        0 => Value::Null,
        1 => json!(0),
        2 => json!(dice.roll(12)),
        3 => json!(u64::MAX - dice.roll(2)),
        4 => json!(1u64 << 32),
        5 => json!(-1),
        6 => json!(0.5),
        7 => json!(""),
        8 => json!([]),
        9 => json!({}),
        10 => json!([[dice.roll(4), 1u64 << 32], [3, 1]]),
        _ => any.clone(),
    };
}

#[test]
fn damaged_messages_are_an_error_and_never_a_fault() {
    let sent = sent();
    let mut dice = Dice::new(11);
    let (mut taken, mut refused) = (0, 0);
    for round in 0..60_000 {
        let mut value = sent[dice.roll(sent.len() as u64) as usize].clone();
        let mut bytes = match round % 2 {
            0 => packed(&value),
            _ => {
                (0..1 + dice.roll(3)).for_each(|_| bend_value(&mut value, &sent, &mut dice));
                packed(&value)
            }
        };
        if round % 2 == 0 {
            bend_bytes(&mut bytes, &mut dice);
        }
        let (most, how) = most(|| everywhere(&bytes));
        let allowed = 60 * bytes.len() as isize + 20_000;
        assert!(most < allowed, "{most} bytes for {}: {bytes:02x?}", bytes.len());
        match how {
            0 => refused += 1,
            _ => taken += 1,
        }
    }
    assert!(taken > 5_000 && refused > 5_000, "{taken} taken, {refused} refused");
}

/// The same in the middle of a course, where there is more to break.
#[test]
fn damage_in_the_middle_of_a_course_leaves_it_whole() {
    let all = courses();
    let sent = sent();
    let mut dice = Dice::new(12);
    let mut went_on = 0;
    for _ in 0..4_000 {
        let (_, steps) = &all[dice.roll(all.len() as u64) as usize];
        let mut wire: Option<Wire> = None;
        for step in steps {
            let (what, given) = step.iter().next().unwrap();
            let bytes = if given.is_null() {
                Vec::new()
            } else {
                packed(given)
            };
            match (what.as_str(), &mut wire) {
                ("open", wire) => {
                    *wire = Wire::open(&bytes).ok().map(|(one, _)| one).or(wire.take())
                }
                ("start", Some(wire)) => drop(wire.start(&bytes)),
                ("step", Some(wire)) => {
                    let mut value = given.clone();
                    bend_value(&mut value, &sent, &mut dice);
                    let before = wire.look();
                    if let (out, Err(WireError::Unreadable { .. })) = wire.step(&packed(&value)) {
                        assert_eq!((out, wire.look()), (vec![0x90], before), "{value}");
                    }
                    went_on += wire.step(&bytes).1.is_ok() as usize;
                }
                (_, Some(wire)) => drop(wire.look()),
                _ => {}
            }
        }
    }
    assert!(went_on > 4_000, "only {went_on} steps went on");
}

#[test]
fn a_promise_takes_no_memory_and_depth_no_stack() {
    let event = b"\x91\x82\xa4type\xa5event\xa7content";
    let row = b"\x81\xa4rows\x91\x83\xa2no\0\xa4name\xa0\xa5bytes";
    // A text, bytes, a list, a map, each of nearly four billion; and a map in a list.
    let promises = [0xdbu8, 0xc6, 0xdd, 0xdf].map(|mark| vec![mark, 0xff, 0xff, 0xff, 0xfe]);
    let nested = vec![0x91, 0xdf, 0xff, 0xff, 0xff, 0xff, 0xa1, b'a'];
    for promise in promises.into_iter().chain([nested]) {
        for before in [
            &b""[..],
            b"\x91",
            event,
            row,
            b"\x81\xa4tags",
            b"\x81\xa5rerun",
        ] {
            // Also when the message is so long that a promise of its length would be believed.
            for behind in [0, 1_000_000] {
                let bytes = [before, &promise, &vec![0xc1; behind]].concat();
                let (most, taken) = most(|| everywhere(&bytes));
                assert!(
                    most < 20_000,
                    "{most} bytes for {:02x?}, {behind}",
                    [before, &promise].concat()
                );
                assert_eq!(taken, 0, "{:02x?}, {behind}", [before, &promise].concat());
            }
        }
    }
    let deep = [&event[..], &vec![0x91; 3_000_000], b"\xc0"].concat();
    let (most, taken) = most(|| everywhere(&deep));
    assert_eq!(taken, 1);
    assert!(most < 12 * deep.len() as isize, "{most} bytes for {}", deep.len());
}
