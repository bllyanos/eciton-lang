//! Bytes. Like a list, this is a view: something that holds them, where it begins in that,
//! and how long it is. What holds them looks like a text, so the bytes of a text cost
//! nothing. A piece of many bytes keeps them all, until it is sent to another actor.

use crate::rt::heap::*;
use crate::rt::text;
use crate::rt::values::release;

const HOLDER: usize = 0;
const START: usize = 1;
const LEN: usize = 2;

pub fn data(w: i64) -> &'static [u8] {
    let len = word(w, LEN) as usize;
    if len == 0 { return &[] }
    &text::raw(word(w, HOLDER))[word(w, START) as usize..][..len]
}

/// Takes the holder.
fn view(holder: i64, start: usize, len: usize) -> i64 {
    let w = new(Kind::Bytes, 0, 0, 24);
    set(w, HOLDER, holder);
    set(w, START, start as i64);
    set(w, LEN, len as i64);
    w
}

pub fn make(data: &[u8]) -> i64 {
    if data.is_empty() { return view(0, 0, 0) }
    view(text::make_raw(data, data.len()), 0, data.len())
}

/// A copy that keeps nothing but what it shows. The count is for all its objects.
pub fn copy(w: i64, count: i64) -> i64 {
    let new = make(data(w));
    head(new).count = count;
    let holder = word(new, HOLDER);
    if holder != 0 { head(holder).count = count }
    new
}

pub fn of_text(w: i64) -> i64 {
    view(keep(w), 0, text::raw(w).len())
}

/// The text in some bytes, or where they stop to be one.
pub fn to_text(w: i64) -> Result<i64, usize> {
    let s = std::str::from_utf8(data(w)).map_err(|e| e.valid_up_to())?;
    let holder = word(w, HOLDER);
    Ok(if holder != 0 && text::raw(holder).len() == s.len() { keep(holder) } else { text::make(s) })
}

/// From one place up to another, which is not part of it. Places outside count as the ends.
pub fn slice(w: i64, from: i64, to: i64) -> i64 {
    let len = word(w, LEN);
    let from = from.clamp(0, len);
    let to = to.clamp(from, len);
    if from == to { return view(0, 0, 0) }
    view(keep(word(w, HOLDER)), (word(w, START) + from) as usize, (to - from) as usize)
}

/// Takes a, and leaves b. Bytes that nobody else holds grow in place.
pub extern "C" fn concat(a: i64, b: i64) -> i64 {
    let (x, y) = (data(a), data(b));
    if y.is_empty() { return a }
    let is_own = head(a).count == 1;
    let holder = word(a, HOLDER);
    let is_whole = holder != 0 && word(a, START) as usize + x.len() == text::raw(holder).len();
    if is_own && is_whole && head(holder).count == 1 && text::grows(holder, y) {
        set(a, LEN, (x.len() + y.len()) as i64);
        return a;
    }
    let need = x.len() + y.len();
    let new = text::make_raw(x, if is_own && !x.is_empty() { need * 2 } else { need });
    text::grows(new, y);
    let w = view(new, 0, need);
    release(a);
    w
}

pub fn find(all: &[u8], part: &[u8]) -> Option<usize> {
    let Some(first) = part.first() else { return Some(0) };
    let mut from = 0;
    while all.len() - from >= part.len() {
        let last = all.len() - part.len();
        from += all[from..=last].iter().position(|b| b == first)?;
        if all[from..].starts_with(part) { return Some(from) }
        from += 1;
    }
    None
}

/// As it is written in a program.
pub fn show(data: &[u8], out: &mut String) {
    use std::fmt::Write;
    out.push_str("b\"");
    for b in data {
        match b {
            b'"' | b'\\' => out.extend(['\\', *b as char]),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b' '..=b'~' => out.push(*b as char),
            b => write!(out, "\\x{b:02x}").unwrap(),
        }
    }
    out.push('"');
}

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    data.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..4).map(move |i| if i <= c.len() { LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' })
    }).collect()
}

/// Only what `base64` writes, so no two texts stand for the same bytes.
pub fn from_base64(s: &str) -> Option<Vec<u8>> {
    let s = s.as_bytes();
    if !s.len().is_multiple_of(4) { return None }
    let letters = s.iter().rposition(|b| *b != b'=').map_or(0, |i| i + 1);
    if s.len() - letters > 2 { return None }
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    for c in s[..letters].chunks(4) {
        let mut n = 0u32;
        for b in c { n = n << 6 | LETTERS.iter().position(|l| l == b)? as u32 }
        n <<= 6 * (4 - c.len());
        let bytes = n.to_be_bytes();
        let (used, left) = bytes[1..].split_at(c.len() - 1);
        if left.iter().any(|b| *b != 0) { return None }
        out.extend(used);
    }
    Some(out)
}

pub fn hex(data: &[u8]) -> String {
    data.iter().flat_map(|b| [b >> 4, b & 15]).map(|d| char::from_digit(d as u32, 16).unwrap()).collect()
}

pub fn from_hex(s: &str) -> Option<Vec<u8>> {
    let digit = |b: u8| (b as char).to_digit(16);
    if !s.len().is_multiple_of(2) { return None }
    s.as_bytes().chunks(2).map(|c| Some((digit(c[0])? * 16 + digit(c[1])?) as u8)).collect()
}

#[test]
fn base64_and_hex_come_back() {
    assert_eq!(base64(b"a") + &base64(b"ab") + &base64(b"abc"), "YQ==YWI=YWJj");
    let all: Vec<u8> = (0..=255).collect();
    for n in 0..=256 {
        assert_eq!(from_base64(&base64(&all[..n])).unwrap(), &all[..n]);
        assert_eq!(from_hex(&hex(&all[..n])).unwrap(), &all[..n]);
    }
    for bad in ["a", "YQ=", "YR==", "YWJ=", "====", "Y===", "YQ==YQ==", "Y Q=", "é=="] { assert_eq!(from_base64(bad), None, "{bad}") }
    for bad in ["a", "0g", "é"] { assert_eq!(from_hex(bad), None) }
    assert_eq!(from_hex("fF").unwrap(), [255]);
    for (all, part, at) in [("abab", "ba", Some(1)), ("aab", "ab", Some(1)), ("a", "ab", None), ("", "", Some(0)), ("abc", "c", Some(2)), ("abc", "d", None)] {
        assert_eq!(find(all.as_bytes(), part.as_bytes()), at, "{all} {part}");
    }
}
