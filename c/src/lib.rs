//! The functions of `include/karyo.h`. As WebAssembly there are two more, for memory.

use std::ffi::{c_char, c_int, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};

use karyo::creature::wire::{Wire, WireError, FORMAT};

const OK: c_int = 0;
const MISUSE: c_int = 1;
const UNREADABLE: c_int = 2;
const BROKEN: c_int = 3;

pub struct Karyo {
    /// None when it could not be made, or has a fault.
    wire: Option<Wire>,
    out: Vec<u8>,
    error: CString,
    /// What every call answers when there is no wire.
    ended: c_int,
}

type Answer = (Vec<u8>, Result<(), WireError>);

fn whole(answer: Result<Vec<u8>, WireError>) -> Answer {
    match answer {
        Ok(out) => (out, Ok(())),
        Err(why) => (Vec::new(), Err(why)),
    }
}

impl Karyo {
    fn fails(&mut self, how: c_int, why: &str) -> c_int {
        self.error = CString::new(why.replace('\0', " ")).unwrap_or_default();
        how
    }

    fn has(&mut self, answer: std::thread::Result<Answer>) -> c_int {
        self.out.clear();
        self.error = CString::default();
        let Ok((out, how)) = answer else {
            (self.wire, self.ended) = (None, BROKEN);
            return self.fails(BROKEN, "a fault inside Karyo");
        };
        self.out = out;
        match how {
            Ok(()) => OK,
            Err(WireError::Misuse(why)) => self.fails(MISUSE, &why),
            Err(WireError::Unreadable(why)) => self.fails(UNREADABLE, &why),
        }
    }

    fn work(&mut self, work: impl FnOnce(&mut Wire) -> Answer) -> c_int {
        let Some(wire) = &mut self.wire else {
            self.out.clear();
            return self.ended;
        };
        let answer = catch_unwind(AssertUnwindSafe(|| work(wire)));
        self.has(answer)
    }
}

/// # Safety
/// `bytes` has `length` bytes, or `length` is 0.
unsafe fn read<'a>(bytes: *const u8, length: usize) -> &'a [u8] {
    if bytes.is_null() || length == 0 {
        return &[];
    }
    std::slice::from_raw_parts(bytes, length)
}

#[no_mangle]
pub extern "C" fn karyo_format() -> u32 {
    FORMAT as u32
}

/// # Safety
/// `options` has `length` bytes, and `made` is a place for a pointer.
#[no_mangle]
pub unsafe extern "C" fn karyo_open(
    options: *const u8,
    length: usize,
    made: *mut *mut Karyo,
) -> c_int {
    let options = read(options, length);
    let mut one = Karyo { wire: None, out: Vec::new(), error: CString::default(), ended: OK };
    let how = match catch_unwind(AssertUnwindSafe(|| Wire::open(options))) {
        Ok(Ok((wire, point))) => {
            one.wire = Some(wire);
            one.has(Ok((point, Ok(()))))
        }
        Ok(Err(why)) => one.has(Ok((Vec::new(), Err(why)))),
        Err(fault) => one.has(Err(fault)),
    };
    one.ended = how;
    *made = Box::into_raw(Box::new(one));
    how
}

/// # Safety
/// `one` is of `karyo_open` and not freed; `how` has `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn karyo_start(one: *mut Karyo, how: *const u8, length: usize) -> c_int {
    let how = read(how, length);
    (*one).work(|wire| whole(wire.start(how)))
}

/// # Safety
/// `one` is of `karyo_open` and not freed; `inputs` has `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn karyo_step(one: *mut Karyo, inputs: *const u8, length: usize) -> c_int {
    let inputs = read(inputs, length);
    (*one).work(|wire| wire.step(inputs))
}

/// # Safety
/// `one` is of `karyo_open` and not freed.
#[no_mangle]
pub unsafe extern "C" fn karyo_look(one: *mut Karyo) -> c_int {
    (*one).work(|wire| (wire.look(), Ok(())))
}

/// # Safety
/// `one` is of `karyo_open` and not freed; `length` is a place for a number.
#[no_mangle]
pub unsafe extern "C" fn karyo_out(one: *const Karyo, length: *mut usize) -> *const u8 {
    let one = &*one;
    *length = one.out.len();
    one.out.as_ptr()
}

/// # Safety
/// `one` is of `karyo_open` and not freed.
#[no_mangle]
pub unsafe extern "C" fn karyo_error(one: *const Karyo) -> *const c_char {
    let one = &*one;
    one.error.as_ptr()
}

/// # Safety
/// `one` is of `karyo_open` and not freed, or NULL.
#[no_mangle]
pub unsafe extern "C" fn karyo_free(one: *mut Karyo) {
    if !one.is_null() {
        drop(Box::from_raw(one));
    }
}

/// `length` bytes for what goes in; `karyo_release` takes them back.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn karyo_reserve(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()).cast()
}

/// # Safety
/// `bytes` is of `karyo_reserve` with the same `length`.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub unsafe extern "C" fn karyo_release(bytes: *mut u8, length: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(bytes, length)));
}
