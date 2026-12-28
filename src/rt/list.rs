//! Lists. A list is a view: some items, where it begins in them, and how long it is.
//! Several lists can share the same items, so the rest of a list costs nothing.
//! A list also grows in place if its end is where the items end: whoever else
//! looks at them does not look that far. Once a single list is left that looks at some items,
//! those that it does not show are let go, so what was taken from a queue is gone at once.

use crate::rt::actors::crash;
use crate::rt::heap::*;
use crate::rt::values::{self, keep_parts, release, Form};

// The words of a view.
pub const ITEMS: usize = 0;
pub const START: usize = 1;
pub const LEN: usize = 2;
// The words of the items: the first one in use, the end of those, the room, the view that was made
// last or 0 if that is gone, and then the items.
pub const FROM: usize = 0;
pub const TO: usize = 1;
const ROOM: usize = 2;
const NEWEST: usize = 3;
pub const FIRST: usize = 4;

pub fn items(w: i64) -> &'static [i64] {
    let len = word(w, LEN) as usize;
    if len == 0 { return &[] }
    unsafe { std::slice::from_raw_parts(slot(word(w, ITEMS), FIRST + word(w, START) as usize), len) }
}

pub fn item_type(t: usize) -> usize {
    match values::ty(t).form { Form::List(item) => item, _ => unreachable!() }
}

fn view(t: usize, items: i64, start: usize, len: usize) -> i64 {
    let w = new(Kind::List, t, 0, 24);
    set(w, ITEMS, items);
    set(w, START, start as i64);
    set(w, LEN, len as i64);
    if items != 0 && !lasts(items) { set(items, NEWEST, w) }
    w
}

fn room_for(t: usize, room: usize) -> i64 {
    let b = new(Kind::Items, t, 0, (FIRST + room) * 8);
    set(b, FROM, 0);
    set(b, TO, 0);
    set(b, ROOM, room as i64);
    set(b, NEWEST, 0);
    b
}

/// A list of these items, which it takes over.
pub fn make(t: usize, items: &[i64]) -> i64 {
    if items.is_empty() { return view(t, 0, 0, 0) }
    let b = room_for(t, items.len());
    unsafe { std::ptr::copy_nonoverlapping(items.as_ptr(), slot(b, FIRST), items.len()) }
    set(b, TO, items.len() as i64);
    view(t, b, 0, items.len())
}

/// A copy with only the items it shows. Those still have to be copied.
pub fn copy_view(w: i64) -> i64 {
    make(head(w).ty as usize, items(w))
}

/// A list of its own with room for more items in front and behind.
fn prepare(w: i64, front: usize, back: usize) -> i64 {
    let t = head(w).ty as usize;
    let (b, start, len) = (word(w, ITEMS), word(w, START), word(w, LEN));
    // A view that only this one holds can be changed.
    let own = |w: i64| if head(w).count == 1 { w } else {
        if b != 0 { keep(b); }
        let new = view(t, b, start as usize, len as usize);
        release(w);
        new
    };
    if b != 0 && !lasts(b) && !lasts(w) {
        let behind = back == 0 || start + len == word(b, TO) && word(b, TO) + back as i64 <= word(b, ROOM);
        let before = front == 0 || start == word(b, FROM) && start >= front as i64;
        if behind && before { return own(w) }
    }
    let len = len as usize;
    let grow = |n: usize| if n == 0 { 0 } else { (n + len).max(4) };
    let (front, back) = (grow(front), grow(back));
    let new = room_for(t, front + len + back);
    let old = items(w);
    unsafe { std::ptr::copy_nonoverlapping(old.as_ptr(), slot(new, FIRST + front), len) }
    set(new, FROM, front as i64);
    set(new, TO, (front + len) as i64);
    if b != 0 && head(b).count == 1 && head(w).count == 1 && word(b, TO) - word(b, FROM) == len as i64 {
        drop_shell(b); // its items just moved
        set(w, ITEMS, new);
        set(w, START, front as i64);
        set(new, NEWEST, w);
        return w;
    }
    keep_parts(new);
    let out = view(t, new, front, len);
    release(w);
    out
}

/// Takes the list and the item.
pub extern "C" fn append(w: i64, item: i64) -> i64 {
    let w = prepare(w, 0, 1);
    let b = word(w, ITEMS);
    let at = word(b, TO);
    set(b, FIRST + at as usize, item);
    set(b, TO, at + 1);
    set(w, LEN, word(w, LEN) + 1);
    w
}

/// Puts an item in the place of another one. Takes the list and the item.
pub extern "C" fn put(w: i64, at: i64, item: i64) -> i64 {
    let len = word(w, LEN);
    if at < 0 || at >= len { crash(format!("index {at} is out of range (length {len})")) }
    let t = head(w).ty as usize;
    let b = word(w, ITEMS);
    let place = FIRST + (word(w, START) + at) as usize;
    if head(w).count == 1 && head(b).count == 1 {
        let old = word(b, place);
        set(b, place, item);
        if values::ty(item_type(t)).counted { release(old) }
        return w;
    }
    let mut all = items(w).to_vec();
    all[at as usize] = item;
    if values::ty(item_type(t)).counted { all.iter().enumerate().filter(|x| x.0 as i64 != at).for_each(|x| { keep(*x.1); }) }
    release(w);
    make(t, &all)
}

/// Puts items before a list, and takes both.
pub extern "C" fn prepend(first: *const i64, n: i64, w: i64) -> i64 {
    let w = prepare(w, n as usize, 0);
    let b = word(w, ITEMS);
    let at = word(b, FROM) - n;
    unsafe { std::ptr::copy_nonoverlapping(first, slot(b, FIRST + at as usize), n as usize) }
    set(b, FROM, at);
    set(w, START, at);
    set(w, LEN, word(w, LEN) + n);
    w
}

/// Takes a, and leaves b.
pub extern "C" fn concat(a: i64, b: i64) -> i64 {
    let more = items(b).to_vec();
    if more.is_empty() { return a }
    if values::ty(item_type(head(a).ty as usize)).counted { more.iter().for_each(|x| { keep(*x); }) }
    let w = prepare(a, 0, more.len());
    let items = word(w, ITEMS);
    let at = word(items, TO) as usize;
    unsafe { std::ptr::copy_nonoverlapping(more.as_ptr(), slot(items, FIRST + at), more.len()) }
    set(items, TO, (at + more.len()) as i64);
    set(w, LEN, word(w, LEN) + more.len() as i64);
    w
}

/// Before a view goes. If one other is left that shows these items, `f` gets all that it does not show.
pub fn leave(w: i64, f: impl FnMut(i64)) {
    let b = word(w, ITEMS);
    if b == 0 || lasts(b) { return }
    let newest = word(b, NEWEST);
    if newest == w { return set(b, NEWEST, 0) }
    // This one and the newest hold them, and nobody else.
    if newest != 0 && head(b).count == 2 { trim(newest, f) }
}

/// Takes out what this view does not show, as nobody else looks.
fn trim(w: i64, mut f: impl FnMut(i64)) {
    let b = word(w, ITEMS);
    let (from, to) = (word(b, FROM), word(b, TO));
    let (start, end) = (word(w, START), word(w, START) + word(w, LEN));
    if (from, to) == (start, end) { return }
    set(b, FROM, start);
    set(b, TO, end);
    if values::ty(item_type(head(b).ty as usize)).counted { (from..start).chain(end..to).for_each(|i| f(word(b, FIRST + i as usize))) }
}

/// The list without its first n items. Leaves w.
pub extern "C" fn rest(w: i64, n: i64) -> i64 {
    part(w, n, word(w, LEN) - n)
}

/// The same, but takes w, which becomes the rest itself if nobody else holds it.
pub extern "C" fn into_rest(w: i64, n: i64) -> i64 {
    let b = word(w, ITEMS);
    if head(w).count != 1 || lasts(b) {
        let out = rest(w, n);
        release(w);
        return out;
    }
    set(w, START, word(w, START) + n);
    set(w, LEN, word(w, LEN) - n);
    if head(b).count == 1 { trim(w, release) }
    set(b, NEWEST, w);
    w
}

/// From one place up to another, which is not part of it. Places outside count as the ends. Leaves w.
pub fn slice(w: i64, from: i64, to: i64) -> i64 {
    let from = from.clamp(0, word(w, LEN));
    let to = to.clamp(from, word(w, LEN));
    if from == to { view(head(w).ty as usize, 0, 0, 0) } else { part(w, from, to - from) }
}

fn part(w: i64, from: i64, len: i64) -> i64 {
    let b = word(w, ITEMS);
    if b != 0 && !lasts(b) {
        if head(b).count == 1 { trim(w, release) }
        keep(b);
    }
    view(head(w).ty as usize, b, (word(w, START) + from) as usize, len as usize)
}

/// A list of values that others hold as well.
pub fn of(t: usize, items: &[i64]) -> i64 {
    if values::ty(item_type(t)).counted { items.iter().for_each(|x| { keep(*x); }) }
    make(t, items)
}
