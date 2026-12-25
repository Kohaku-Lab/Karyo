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
