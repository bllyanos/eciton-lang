//! Tables that many actors look at without a message. A table stands outside of every heap,
//! in parts with a heap and a lock each. What goes in or out is copied, so actors still
//! share nothing. No actor ever pauses or crashes with a lock in its hands.
//!
//! What an actor holds is an object that leads there. A heap goes without looking at what is
//! in it, so it knows these objects, and lets go of their tables.

use crate::rt::heap::*;
use crate::rt::map;
use crate::rt::values::{copy, ty, Form};
use std::ptr::null_mut;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

const PARTS: usize = 64;

/// On lines of its own, so parts that are used at the same time do not slow each other down.
#[repr(align(128))]
struct Part(RwLock<Inside>);

struct Inside {
    heap: Heap,
    map: i64, // 0 as long as nothing was put there
}

pub struct Table {
    of: usize, // the type of a map with these keys and values
    parts: [Part; PARTS],
}

/// What stands in an object that leads to a table.
#[repr(C)]
pub struct Link {
    table: *const Table,
    prev: *mut Link,
    next: *mut Link,
}

pub const LINK: usize = size_of::<Link>();

fn link(w: i64) -> *mut Link {
    slot(w, 0) as *mut Link
}

fn table(w: i64) -> &'static Table {
    unsafe { &*(*link(w)).table }
}

/// Puts an object in the row of the heap in use. It takes a share of the table.
fn hold(w: i64, table: *const Table) {
    let first = tables();
    let l = link(w);
    unsafe {
        l.write(Link { table, prev: null_mut(), next: *first });
        if !(*first).is_null() { (**first).prev = l }
        *first = l;
    }
}

/// The type is that of the object.
pub fn new_table(t: usize) -> i64 {
    let Form::Table(of) = ty(t).form else { unreachable!() };
    let parts = std::array::from_fn(|_| Part(RwLock::new(Inside { heap: Heap::new(), map: 0 })));
    let w = new(Kind::Table, t, 0, LINK);
    hold(w, Arc::into_raw(Arc::new(Table { of, parts })));
    w
}

/// After the words of an object were copied to a new one.
pub fn copied(w: i64) {
    let table = unsafe { (*link(w)).table };
    unsafe { Arc::increment_strong_count(table) }
    hold(w, table);
}

/// Before an object goes.
pub fn leave(w: i64) {
    unsafe {
        let Link { table, prev, next } = link(w).read();
        if prev.is_null() { *tables() = next } else { (*prev).next = next }
        if !next.is_null() { (*next).prev = prev }
        drop(Arc::from_raw(table));
    }
}

/// Before a whole heap goes.
pub fn leave_all(mut l: *mut Link) {
    while !l.is_null() {
        unsafe {
            let Link { table, next, .. } = l.read();
            drop(Arc::from_raw(table));
            l = next;
        }
    }
}

pub fn place(w: i64) -> i64 {
    unsafe { (*link(w)).table as i64 }
}

fn kinds(of: usize) -> (usize, usize) {
    match ty(of).form { Form::Map(k, v) => (k, v), _ => unreachable!() }
}

impl Table {
    /// The table in a part uses the lowest bits of the hash, so these are others.
    fn part(&self, h: i64) -> &RwLock<Inside> {
        &self.parts[(h >> 48) as usize & (PARTS - 1)].0
    }
}

fn read(part: &RwLock<Inside>) -> RwLockReadGuard<'_, Inside> {
    part.read().unwrap_or_else(|e| e.into_inner())
}

fn write(part: &RwLock<Inside>) -> RwLockWriteGuard<'_, Inside> {
    part.write().unwrap_or_else(|e| e.into_inner())
}

pub fn get(w: i64, key: i64) -> Option<i64> {
    let t = table(w);
    let h = map::hash_in(t.of, key);
    let inside = read(t.part(h));
    if inside.map == 0 { return None }
    map::find_hashed(inside.map, key, h).map(|v| copy(v, kinds(t.of).1))
}

pub fn has(w: i64, key: i64) -> bool {
    let t = table(w);
    let h = map::hash_in(t.of, key);
    let inside = read(t.part(h));
    inside.map != 0 && map::find_hashed(inside.map, key, h).is_some()
}

pub fn len(w: i64) -> i64 {
    table(w).parts.iter().map(|p| read(&p.0)).map(|i| if i.map == 0 { 0 } else { map::len(i.map) }).sum()
}

impl Inside {
    fn put(&mut self, of: usize, key: i64, value: i64) {
        let (k, v) = kinds(of);
        let map = self.map;
        self.map = with_heap(&mut self.heap, || {
            let map = if map == 0 { map::empty(of, 0) } else { map };
            map::put(map, copy(key, k), copy(value, v))
        });
    }
}

pub fn put(w: i64, key: i64, value: i64) {
    let t = table(w);
    write(t.part(map::hash_in(t.of, key))).put(t.of, key, value);
}

pub fn remove(w: i64, key: i64) {
    let t = table(w);
    let mut inside = write(t.part(map::hash_in(t.of, key)));
    let map = inside.map;
    if map != 0 { inside.map = with_heap(&mut inside.heap, || map::remove(map, key)) }
}

/// Changes one value in one step, and gives the new one. `f` gets what was there, and makes
/// the new value in the heap of the caller. If it gives nothing, nothing happens.
pub fn change(w: i64, key: i64, f: impl FnOnce(Option<i64>) -> Option<i64>) -> Option<i64> {
    let t = table(w);
    let h = map::hash_in(t.of, key);
    let mut inside = write(t.part(h));
    let before = if inside.map == 0 { None } else { map::find_hashed(inside.map, key, h) };
    let new = f(before)?;
    inside.put(t.of, key, new);
    Some(new)
}
