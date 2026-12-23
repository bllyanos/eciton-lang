//! Stacks for actors. Only what is used takes memory. There are no pages in between
//! that catch an overflow, as compiled code looks at the limit at every call.

use corosensei::stack::{Stack, StackPointer};

pub const SIZE: usize = 16 << 20;
const AT_ONCE: usize = 64;
/// How much of a stack stays when an actor ends.
const WARM: usize = 16 << 10;

static mut SPARE: Vec<usize> = Vec::new();

pub struct Own(usize);

fn spare() -> &'static mut Vec<usize> {
    unsafe { &mut *(&raw mut SPARE) }
}

impl Own {
    pub fn new() -> Own {
        if spare().is_empty() {
            let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE;
            let p = unsafe { libc::mmap(std::ptr::null_mut(), SIZE * AT_ONCE, libc::PROT_READ | libc::PROT_WRITE, flags, -1, 0) };
            if p == libc::MAP_FAILED {
                eprintln!("there is no memory for more actors");
                std::process::exit(1);
            }
            spare().extend((0..AT_ONCE).rev().map(|i| p as usize + i * SIZE));
        }
        Own(spare().pop().unwrap())
    }
}

impl Drop for Own {
    fn drop(&mut self) {
        unsafe { libc::madvise(self.0 as *mut _, SIZE - WARM, libc::MADV_DONTNEED) };
        spare().push(self.0);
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
