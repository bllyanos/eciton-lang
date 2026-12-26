//! Memory. Every value fits into one word: a number, a truth, a shape without
//! parts, or a pointer to an object that counts who holds it. Nothing ever changes
//! after it was made, so no object can hold itself, and counting is enough.
//!
//! Every actor has a heap of its own. When it ends, also in a crash, the whole
//! heap goes at once, so nothing has to be cleaned up on the way out.

use crate::rt::table::{self, Link};
use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::cell::Cell;

/// Where the row of what leads to tables begins, in the heap in use.
pub fn tables() -> &'static mut *mut Link {
    &mut heap().tables
}

/// What stands before the parts of an object.
#[repr(C)]
pub struct Head {
    pub count: i64,
    pub ty: u32,
    pub tag: u16, // which shape
    class: u8,    // its size in steps of 16 bytes, or 0 if it stands alone
    pub kind: Kind,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Parts, // of a struct, a shape, a tuple or a function
    Text,
    Bytes, // a view of some of them
    List,  // a view of some items
    Items,
    Map,
    Decimal,
    Address,
    Door, // leads to a table or to somebody who waits, see table.rs
}

pub const HEAD: usize = 16;
/// Below are shapes without parts, and 0 for a name whose value was handed on.
pub const SMALL: i64 = 4096;
/// Objects that belong to the program itself never go, and actors share them. Nobody
/// writes to them, so their count stays below zero.
pub const FOREVER: i64 = i64::MIN / 2;

const STEP: usize = 16;
const CLASSES: usize = 33;
const FIRST_CHUNK: usize = 256;
const LARGEST_CHUNK: usize = 64 << 10;

struct Large {
    prev: *mut Large,
    next: *mut Large,
    size: usize,
    _pad: usize,
}

/// What stands before the objects in a chunk.
struct Chunk {
    next: *mut Chunk,
    size: usize,
}

/// Every actor has one, and most hold little. So it is small, and starts with nothing.
pub struct Heap {
    free: Vec<*mut u8>, // by class, as far as somebody gave something back
    at: *mut u8,
    left: usize,
    chunks: *mut Chunk,
    large: *mut Large,
    tables: *mut Link, // what leads to tables from here
    size: usize,
    /// More than this is too much for its actor, which hears so at its next step.
    pub most: usize,
}

fn layout(size: usize) -> Layout {
    Layout::from_size_align(size, 16).expect("an object of this size cannot be")
}

fn take(size: usize) -> *mut u8 {
    let p = unsafe { alloc(layout(size)) };
    if p.is_null() { handle_alloc_error(layout(size)) }
    p
}

impl Heap {
    pub const fn new() -> Heap {
        Heap { free: Vec::new(), at: std::ptr::null_mut(), left: 0, chunks: std::ptr::null_mut(), large: std::ptr::null_mut(), tables: std::ptr::null_mut(), size: 0, most: usize::MAX }
    }

    fn alloc(&mut self, size: usize) -> (*mut u8, u8) {
        let class = size.div_ceil(STEP);
        if class < CLASSES {
            if let Some(&p) = self.free.get(class) && !p.is_null() {
                self.free[class] = unsafe { *(p as *mut *mut u8) };
                return (p, class as u8);
            }
            let size = class * STEP;
            if self.left < size { self.add_chunk(size) }
            let p = self.at;
            self.at = unsafe { p.add(size) };
            self.left -= size;
            return (p, class as u8);
        }
        let whole = size + size_of::<Large>();
        let l = take(whole) as *mut Large;
        unsafe {
            l.write(Large { prev: std::ptr::null_mut(), next: self.large, size: whole, _pad: 0 });
            if !self.large.is_null() { (*self.large).prev = l }
            self.large = l;
            self.count(whole);
            (l.add(1) as *mut u8, 0)
        }
    }

    /// How much memory it has.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Whoever is in the middle of something cannot crash here: it may hold a lock, or be half done.
    fn count(&mut self, more: usize) {
        self.size += more;
        if self.size > self.most { crate::rt::actors::look_soon() }
    }

    #[cold]
    fn add_chunk(&mut self, needed: usize) {
        let before = if self.chunks.is_null() { FIRST_CHUNK / 2 } else { unsafe { (*self.chunks).size + STEP } };
        // The allocator puts something of its own before it, and the sum is round.
        let whole = (before * 2).min(LARGEST_CHUNK).max((needed + 2 * STEP).next_power_of_two()) - STEP;
        let chunk = take(whole) as *mut Chunk;
        unsafe {
            chunk.write(Chunk { next: self.chunks, size: whole });
            self.at = chunk.add(1) as *mut u8;
        }
        self.left = whole - size_of::<Chunk>();
        self.chunks = chunk;
        self.count(whole);
    }

    fn give_back(&mut self, p: *mut u8, class: u8) {
        unsafe {
            if class > 0 {
                let class = class as usize;
                if self.free.len() <= class { self.free.resize(class + 1, std::ptr::null_mut()) }
                *(p as *mut *mut u8) = self.free[class];
                self.free[class] = p;
                return;
            }
            let l = (p as *mut Large).sub(1);
            let Large { prev, next, size, .. } = *l;
            if prev.is_null() { self.large = next } else { (*prev).next = next }
            if !next.is_null() { (*next).prev = prev }
            dealloc(l as *mut u8, layout(size));
            self.size -= size;
        }
    }
}

impl Drop for Heap {
    fn drop(&mut self) {
        table::leave_all(self.tables);
        while !self.large.is_null() {
            unsafe {
                let next = (*self.large).next;
                dealloc(self.large as *mut u8, layout((*self.large).size));
                self.large = next;
            }
        }
        while !self.chunks.is_null() {
            unsafe {
                let Chunk { next, size } = *self.chunks;
                dealloc(self.chunks as *mut u8, layout(size));
                self.chunks = next;
            }
        }
    }
}

// An object is only touched by whoever has its heap, so no thread needs a lock here.
unsafe impl Send for Heap {}

thread_local! { static HEAP: Cell<*mut Heap> = const { Cell::new(std::ptr::null_mut()) } }

/// The heap in use. An actor can go on in another thread after any pause, so the
/// compiler must not remember where the variables of a thread are. As long as nobody
/// inlines this, it cannot.
#[inline(never)]
fn heap() -> &'static mut Heap {
    unsafe { &mut *HEAP.get() }
}

/// Whose memory this thread uses from here on.
#[inline(never)]
pub fn use_heap(heap: *mut Heap) -> *mut Heap {
    HEAP.replace(heap)
}

pub fn with_heap<T>(heap: *mut Heap, f: impl FnOnce() -> T) -> T {
    let before = use_heap(heap);
    let out = f();
    use_heap(before);
    out
}

pub fn head(w: i64) -> &'static mut Head {
    unsafe { &mut *(w as *mut Head) }
}

/// The address of a word behind the head.
pub fn slot(w: i64, i: usize) -> *mut i64 {
    (w as usize + HEAD + i * 8) as *mut i64
}

pub fn word(w: i64, i: usize) -> i64 {
    unsafe { *slot(w, i) }
}

pub fn set(w: i64, i: usize, v: i64) {
    unsafe { *slot(w, i) = v }
}

/// A new object with room for this many bytes, which hold anything.
pub fn new(kind: Kind, ty: usize, tag: usize, bytes: usize) -> i64 {
    unsafe {
        let (p, class) = heap().alloc(HEAD + bytes);
        (p as *mut Head).write(Head { count: 1, ty: ty as u32, tag: tag as u16, class, kind });
        p as i64
    }
}

/// Gives the memory of an object back, but not what it holds.
pub fn drop_shell(w: i64) {
    let class = head(w).class;
    heap().give_back(w as *mut u8, class)
}

pub fn keep(w: i64) -> i64 {
    if is_object(w) && !lasts(w) { head(w).count += 1 }
    w
}

pub fn is_object(w: i64) -> bool {
    w as u64 >= SMALL as u64
}

pub fn lasts(w: i64) -> bool {
    head(w).count < 0
}
