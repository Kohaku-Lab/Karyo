//! What a host sees of a fault inside Karyo.

use std::ffi::CStr;
use std::ptr;

use super::*;

/// `[{"type": "event", "content": "a"}]`, and `[{"type": "ask_again"}, 1]`
const HELLO: &[u8] = b"\x91\x82\xa4type\xa5event\xa7content\xa1a";
const NO_INPUT: &[u8] = b"\x92\x81\xa4type\xa9ask_again\x01";

unsafe fn opened() -> *mut Karyo {
    let mut one = ptr::null_mut();
    assert_eq!(karyo_open(ptr::null(), 0, &mut one), OK);
    one
}

unsafe fn step(one: *mut Karyo, bytes: &[u8]) -> (c_int, usize, isize, String) {
    let how = karyo_step(one, bytes.as_ptr(), bytes.len());
    let mut length = 0;
    karyo_out(one, &mut length);
    let error = CStr::from_ptr(karyo_error(one)).to_str().unwrap();
    (how, length, karyo_error_at(one), error.into())
}

#[test]
fn a_fault_ends_one_karyo_and_nothing_else() {
    unsafe {
        let (one, other) = (opened(), opened());
        assert_eq!(step(one, HELLO).0, OK);
        assert_eq!((*one).work(|_| panic!("on purpose")), BROKEN);
        let broken = (BROKEN, 0, -1, String::from("a fault inside Karyo"));
        assert_eq!(step(one, HELLO), broken);
        assert_eq!(karyo_look(one), BROKEN);
        assert_eq!(karyo_start(one, ptr::null(), 0), BROKEN);
        karyo_free(one);
        assert_eq!(step(other, HELLO).0, OK);
        karyo_free(other);
    }
}

#[test]
fn a_failure_is_told_until_the_next_call() {
    unsafe {
        let one = opened();
        let (how, _, at, why) = step(one, NO_INPUT);
        assert_eq!((how, at, why.is_empty()), (UNREADABLE, 1, false));
        assert_eq!(step(one, HELLO).2, -1);
        assert_eq!(*karyo_error(one), 0);
        karyo_free(one);
        let mut none = ptr::null_mut();
        assert_eq!(karyo_open(b"\x01".as_ptr(), 1, &mut none), UNREADABLE);
        assert_eq!(step(none, HELLO).0, UNREADABLE);
        karyo_free(none);
    }
}

/// `{"loop": true, "name": name, "rows": []}`
fn named(name: &str) -> Vec<u8> {
    let mut to = vec![0x83, 0xa4];
    to.extend(b"loop\xc3\xa4name");
    to.push(0xa0 + name.len() as u8);
    to.extend(name.as_bytes());
    to.extend(b"\xa4rows\x90");
    to
}

#[test]
fn another_agent_opens_beside_one_with_a_session() {
    unsafe {
        let open = |beside: *mut Karyo, name: &str| {
            let (options, mut made) = (named(name), std::ptr::null_mut());
            let how = match beside.is_null() {
                true => karyo_open(options.as_ptr(), options.len(), &mut made),
                false => karyo_open_beside(beside, options.as_ptr(), options.len(), &mut made),
            };
            (how, made)
        };
        let (how, ann) = open(std::ptr::null_mut(), "ann");
        assert_eq!(how, OK);
        let (how, bob) = open(ann, "bob");
        assert_eq!(how, OK);
        let (how, taken) = open(ann, "bob");
        assert_eq!(
            (how, (*taken).error.to_str()),
            (UNREADABLE, Ok("\"bob\" has a writer already"))
        );
        // Each is freed by itself, in any order, and a name is free then.
        karyo_free(ann);
        karyo_free(taken);
        let (how, again) = open(bob, "ann");
        assert_eq!(how, OK);
        karyo_free(bob);
        karyo_free(again);
        // One without a session has none to share.
        let alone = opened();
        let (how, none) = open(alone, "ann");
        assert_eq!(how, UNREADABLE);
        karyo_free(alone);
        karyo_free(none);
    }
}
