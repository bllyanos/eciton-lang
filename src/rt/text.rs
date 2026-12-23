//! Texts: their length in bytes, how many bytes there is room for, and the bytes.

use crate::rt::heap::*;
use crate::rt::values::{mix, release};

pub const SPACE: usize = 16;

static mut TYPE: usize = 0;

pub fn set_type(t: usize) {
    unsafe { TYPE = t }
}

pub fn ty() -> usize {
    unsafe { TYPE }
}

pub fn str(w: i64) -> &'static str {
    unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(slot(w, 2) as *const u8, word(w, 0) as usize)) }
}

fn with_room(room: usize) -> i64 {
    let w = new(Kind::Text, ty(), 0, SPACE + room);
    set(w, 0, 0);
    set(w, 1, room as i64);
    w
}

fn push(w: i64, s: &str) {
    let len = word(w, 0) as usize;
    unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), (slot(w, 2) as *mut u8).add(len), s.len()) }
    set(w, 0, (len + s.len()) as i64);
}

pub fn make(s: &str) -> i64 {
    let w = with_room(s.len());
    push(w, s);
    w
}

/// Takes a, and leaves b. A text that nobody else holds grows in place.
pub extern "C" fn concat(a: i64, b: i64) -> i64 {
    let (x, y) = (str(a), str(b));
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

pub fn hash(s: &str) -> u64 {
    let mut h = s.len() as u64;
    let mut chunks = s.as_bytes().chunks_exact(8);
    for c in &mut chunks { h = mix(h, u64::from_le_bytes(c.try_into().unwrap())) }
    let mut last = [0; 8];
    last[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
    mix(h, u64::from_le_bytes(last))
}
