//! Maps, which keep the order of their keys: entries one after another, and a table
//! that says where in there a key is. Removed entries stay as gaps until it grows.

use crate::rt::heap::*;
use crate::rt::values::{self, equal, hash, keep_parts, release, Form};

const LIVE: usize = 0; // how many there are
const USED: usize = 1; // the same with gaps
const ROOM: usize = 2;
const ENTRIES: usize = 3; // each has a hash, a key and a value; the table stands after them
const GAP: i64 = 0;
const NOWHERE: u32 = u32::MAX;

pub fn len(w: i64) -> i64 {
    word(w, LIVE)
}

fn slots(room: usize) -> usize {
    (room * 2).next_power_of_two()
}

fn size(room: usize) -> usize {
    (ENTRIES + room * 3) * 8 + slots(room) * 4
}

pub fn bytes(w: i64) -> usize {
    size(word(w, ROOM) as usize)
}

fn table(w: i64) -> &'static mut [u32] {
    let room = word(w, ROOM) as usize;
    unsafe { std::slice::from_raw_parts_mut(slot(w, ENTRIES + room * 3) as *mut u32, slots(room)) }
}

pub fn empty(t: usize, room: usize) -> i64 {
    let room = room.max(4);
    let w = new(Kind::Map, t, 0, size(room));
    set(w, LIVE, 0);
    set(w, USED, 0);
    set(w, ROOM, room as i64);
    table(w).fill(NOWHERE);
    w
}

fn kinds(w: i64) -> (usize, usize) {
    match values::ty(head(w).ty as usize).form { Form::Map(k, v) => (k, v), _ => unreachable!() }
}

fn hash_of(w: i64, key: i64) -> i64 {
    hash_in(head(w).ty as usize, key)
}

/// The hash of a key in maps of a type, and never that of a gap.
pub fn hash_in(t: usize, key: i64) -> i64 {
    let Form::Map(k, _) = values::ty(t).form else { unreachable!() };
    (hash(key, k) | 1 << 63) as i64
}

fn place(w: i64, key: i64, h: i64) -> Option<usize> {
    let t = table(w);
    let mut i = h as usize & (t.len() - 1);
    while t[i] != NOWHERE {
        let at = ENTRIES + t[i] as usize * 3;
        if word(w, at) == h && equal(word(w, at + 1), key, kinds(w).0) { return Some(at) }
        i = (i + 1) & (t.len() - 1);
    }
    None
}

pub fn find(w: i64, key: i64) -> Option<i64> {
    if len(w) == 0 { return None }
    find_hashed(w, key, hash_of(w, key))
}

pub fn find_hashed(w: i64, key: i64, h: i64) -> Option<i64> {
    place(w, key, h).map(|at| word(w, at + 2))
}

/// The next entry that is no gap, or -1.
pub extern "C" fn next(w: i64, from: i64) -> i64 {
    (from..word(w, USED)).find(|i| word(w, ENTRIES + *i as usize * 3) != GAP).unwrap_or(-1)
}

pub fn entries(w: i64) -> impl Iterator<Item = (i64, i64)> {
    (0..word(w, USED) as usize).map(move |i| ENTRIES + i * 3).filter(move |at| word(w, *at) != GAP).map(move |at| (word(w, at + 1), word(w, at + 2)))
}

pub fn each_part(w: i64, mut f: impl FnMut(*mut i64)) {
    let (k, v) = kinds(w);
    let (k, v) = (values::ty(k).counted, values::ty(v).counted);
    for i in 0..word(w, USED) as usize {
        let at = ENTRIES + i * 3;
        if word(w, at) == GAP { continue }
        if k { f(slot(w, at + 1)) }
        if v { f(slot(w, at + 2)) }
    }
}

fn add(w: i64, h: i64, key: i64, value: i64) {
    let i = word(w, USED) as usize;
    let at = ENTRIES + i * 3;
    set(w, at, h);
    set(w, at + 1, key);
    set(w, at + 2, value);
    set(w, USED, i as i64 + 1);
    set(w, LIVE, word(w, LIVE) + 1);
    let t = table(w);
    let mut to = h as usize & (t.len() - 1);
    while t[to] != NOWHERE { to = (to + 1) & (t.len() - 1) }
    t[to] = i as u32;
}

/// A map nobody else holds, with room for one more entry.
fn prepare(w: i64) -> i64 {
    let own = head(w).count == 1;
    if own && word(w, USED) < word(w, ROOM) { return w }
    let new = empty(head(w).ty as usize, (len(w) as usize + 1) * 2);
    for i in 0..word(w, USED) as usize {
        let at = ENTRIES + i * 3;
        if word(w, at) != GAP { add(new, word(w, at), word(w, at + 1), word(w, at + 2)) }
    }
    if own {
        drop_shell(w); // its entries just moved
    } else {
        keep_parts(new);
        release(w);
    }
    new
}

fn let_go(t: usize, w: i64) {
    if values::ty(t).counted { release(w) }
}

/// Takes all three.
pub extern "C" fn put(w: i64, key: i64, value: i64) -> i64 {
    let w = prepare(w);
    let h = hash_of(w, key);
    let (k, v) = kinds(w);
    if let Some(at) = place(w, key, h) {
        let_go(v, word(w, at + 2));
        set(w, at + 2, value);
        let_go(k, key);
    } else {
        add(w, h, key, value);
    }
    w
}

/// Takes the map, and leaves the key.
pub extern "C" fn remove(w: i64, key: i64) -> i64 {
    if find(w, key).is_none() { return w }
    let w = prepare(w);
    let at = place(w, key, hash_of(w, key)).unwrap();
    let (k, v) = kinds(w);
    set(w, at, GAP);
    set(w, LIVE, len(w) - 1);
    let_go(v, word(w, at + 2));
    let_go(k, word(w, at + 1));
    w
}
