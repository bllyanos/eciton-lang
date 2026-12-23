//! Stacks for actors. Only what is used takes memory. There are no pages in between
//! that catch an overflow, as compiled code looks at the limit at every call.

use corosensei::stack::{Stack, StackPointer};
use std::sync::Mutex;

pub const SIZE: usize = 16 << 20;
const AT_ONCE: usize = 64;
/// How much of a stack stays when an actor ends.
const WARM: usize = 16 << 10;

static SPARE: Mutex<Vec<usize>> = Mutex::new(Vec::new());

pub struct Own(usize);

impl Own {
    pub fn new() -> Own {
        let mut spare = SPARE.lock().unwrap();
        if spare.is_empty() {
            let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
            let p = unsafe { libc::mmap(std::ptr::null_mut(), SIZE * AT_ONCE, libc::PROT_READ | libc::PROT_WRITE, flags, -1, 0) };
            if p == libc::MAP_FAILED {
                eprintln!("there is no memory for more actors");
                std::process::exit(1);
            }
            // Otherwise the first byte of a stack may take 2 MB at once.
            unsafe { libc::madvise(p, SIZE * AT_ONCE, libc::MADV_NOHUGEPAGE) };
            spare.extend((0..AT_ONCE).rev().map(|i| p as usize + i * SIZE));
        }
        Own(spare.pop().unwrap())
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        let mut spare = SPARE.lock().unwrap();
        let stays = if spare.len() < AT_ONCE { WARM } else { 0 };
        unsafe { libc::madvise(self.0 as *mut _, SIZE - stays, libc::MADV_DONTNEED) };
        spare.push(self.0);
    }
}

unsafe impl Stack for Own {
    fn base(&self) -> StackPointer {
        StackPointer::new(self.0 + SIZE).unwrap()
    }
    fn limit(&self) -> StackPointer {
        StackPointer::new(self.0).unwrap()
    }
}
