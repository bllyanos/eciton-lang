//! Stacks for actors. Only what is used takes memory. There are no pages in between
//! that catch an overflow, as compiled code looks at the limit at every call.
//!
//! An actor starts with a small one. That is not about memory, which nobody has
//! touched yet, but about the tables of the system that say where it is: they take
//! 4 KB for every 2 MB of addresses. Whoever goes deep goes on in a large one.

use corosensei::stack::{Stack, StackPointer};
use std::sync::Mutex;

pub struct Size {
    bytes: usize,
    /// So much is left when compiled code stops: for functions of the runtime, and in a
    /// large one also for what was put off, after an overflow.
    pub reserve: usize,
    at_once: usize,
    spare: Mutex<Vec<usize>>,
}

pub static SMALL: Size = Size { bytes: 128 << 10, reserve: 64 << 10, at_once: 512, spare: Mutex::new(Vec::new()) };
pub static LARGE: Size = Size { bytes: 16 << 20, reserve: 512 << 10, at_once: 16, spare: Mutex::new(Vec::new()) };

/// How much of a stack stays when an actor ends.
const WARM: usize = 16 << 10;

pub struct Own {
    at: usize,
    pub size: &'static Size,
}

impl Own {
    pub fn new(size: &'static Size) -> Own {
        let mut spare = size.spare.lock().unwrap();
        if spare.is_empty() {
            let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
            let whole = size.bytes * size.at_once;
            let p = unsafe { libc::mmap(std::ptr::null_mut(), whole, libc::PROT_READ | libc::PROT_WRITE, flags, -1, 0) };
            if p == libc::MAP_FAILED {
                eprintln!("there is no memory for more actors");
                std::process::exit(1);
            }
            // Otherwise the first byte of a stack may take 2 MB at once.
            unsafe { libc::madvise(p, whole, libc::MADV_NOHUGEPAGE) };
            spare.extend((0..size.at_once).rev().map(|i| p as usize + i * size.bytes));
        }
        Own { at: spare.pop().unwrap(), size }
    }

    /// Where compiled code has to stop.
    pub fn limit(&self) -> usize {
        self.at + self.size.reserve
    }

    /// The same stack, for a while.
    pub fn lend(&self) -> Lent {
        Lent(self.at, self.size.bytes)
    }
}

/// Gives back what stacks without an actor still have. `Own::drop` left it there for the
/// next one.
pub fn cool() {
    for size in [&SMALL, &LARGE] {
        let spare = size.spare.lock().unwrap();
        for at in spare.iter().take(size.at_once) {
            unsafe { libc::madvise(*at as *mut _, size.bytes, libc::MADV_DONTNEED) };
        }
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let mut spare = self.size.spare.lock().unwrap();
        let stays = if spare.len() < self.size.at_once { WARM } else { 0 };
        unsafe { libc::madvise(self.at as *mut _, self.size.bytes - stays, libc::MADV_DONTNEED) };
        spare.push(self.at);
    }
}

unsafe impl Stack for Own {
    fn base(&self) -> StackPointer {
        self.lend().base()
    }
    fn limit(&self) -> StackPointer {
        self.lend().limit()
    }
}

pub struct Lent(usize, usize);

unsafe impl Stack for Lent {
    fn base(&self) -> StackPointer {
        StackPointer::new(self.0 + self.1).unwrap()
    }
    fn limit(&self) -> StackPointer {
        StackPointer::new(self.0).unwrap()
    }
}
