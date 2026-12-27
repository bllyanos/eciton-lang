//! Texts: their length in bytes, how many bytes there is room for, and the bytes.

use crate::rt::heap::*;
use crate::rt::values::release;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::LazyLock;

pub const SPACE: usize = 16;

static mut TYPE: usize = 0;

pub fn set_type(t: usize) {
    unsafe { TYPE = t }
}

pub fn ty() -> usize {
    unsafe { TYPE }
}

pub fn str(w: i64) -> &'static str {
    unsafe { std::str::from_utf8_unchecked(raw(w)) }
}

/// What is in it. If it holds `Bytes`, that need not be a text.
pub fn raw(w: i64) -> &'static [u8] {
    unsafe { std::slice::from_raw_parts(slot(w, 2) as *const u8, word(w, 0) as usize) }
}

fn with_room(room: usize) -> i64 {
    let w = new(Kind::Text, ty(), 0, SPACE + room);
    set(w, 0, 0);
    set(w, 1, room as i64);
    w
}

fn push(w: i64, s: &[u8]) {
    let len = word(w, 0) as usize;
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), (slot(w, 2) as *mut u8).add(len), s.len()) }
    set(w, 0, (len + s.len()) as i64);
}

pub fn make(s: &str) -> i64 {
    let w = with_room(s.len());
    push(w, s.as_bytes());
    w
}

/// Bytes, with room for more.
pub fn make_raw(data: &[u8], room: usize) -> i64 {
    let w = with_room(room);
    push(w, data);
    w
}

/// Adds bytes at the end, if there is room.
pub fn grows(w: i64, more: &[u8]) -> bool {
    let fits = word(w, 1) as usize >= raw(w).len() + more.len();
    if fits { push(w, more) }
    fits
}

/// Takes a, and leaves b. A text that nobody else holds grows in place.
pub extern "C" fn concat(a: i64, b: i64) -> i64 {
    let (x, y) = (raw(a), raw(b));
    if y.is_empty() { return a }
    let need = x.len() + y.len();
    if head(a).count == 1 && word(a, 1) as usize >= need {
        push(a, y);
        return a;
    }
    let w = with_room(if head(a).count == 1 { need * 2 } else { need });
    push(w, x);
    push(w, y);
    release(a);
    w
}

/// Another one in every program that runs. Otherwise somebody could find out at home which keys of a map share
/// a place, and with some thousands of them in one request keep a thread busy for minutes.
pub fn hash(s: &[u8]) -> u64 {
    static KIND: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    let mut h = KIND.build_hasher();
    h.write(s);
    h.finish()
}
