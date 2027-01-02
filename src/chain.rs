//! Which functions called each other when something crashed.
//!
//! Nothing is noted while a program runs. The compiler says where the code of each function is and which line each
//! call belongs to, and tells the unwinder of the system what frames of compiled code look like. So at a crash
//! that one goes through the whole stack, also where the runtime stands in between: a sort that calls back, or
//! the way to a larger stack.

use std::ffi::{c_int, c_void};
use std::sync::RwLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Named,
    Lambda, // it is called like the function around it
    Handler, // called like `Room.Look`
    State, // that an actor begins with, called like the actor
}

/// The code of a function.
pub struct Code {
    pub start: usize,
    pub size: usize,
    pub name: &'static str,
    pub kind: Kind,
    pub file: usize,     // 0 for the library and what the compiler makes, which nobody wants to read about
    pub calls: Box<[(u32, u32)]>, // where each call comes back to, from the start, and its line
}

/// With the line of the call that looks for a larger stack. There the function begins again, so it stands on both.
pub const GROWS: u32 = 1 << 30;

/// In the order of their addresses.
static CODE: RwLock<Vec<Code>> = RwLock::new(Vec::new());

/// So many are shown, and the rest is only counted.
const SHOWN: usize = 12;
/// A recursion can be as deep as the stack. Beyond so many nobody counts any more.
const MOST: usize = 1000;

/// Comes after the code is where it stays, also for each line of `eciton repl`.
pub fn add(new: Vec<Code>) {
    let mut code = CODE.write().unwrap();
    let mut places: Vec<_> = new.iter().map(|c| (c.start, c.start + c.size)).collect();
    places.sort();
    // One entry for what stands together.
    let mut runs: Vec<(usize, usize)> = vec![];
    for (start, end) in places {
        match runs.last_mut() {
            Some(last) if start - last.1 < 64 => last.1 = end,
            _ => runs.push((start, end)),
        }
    }
    tell_unwinder(&runs);
    code.extend(new);
    code.sort_by_key(|c| c.start);
}

#[cfg(target_arch = "x86_64")]
mod registers {
    pub const FRAME: u8 = 6;
    pub const BACK: u8 = 16;
}

#[cfg(target_arch = "aarch64")]
mod registers {
    pub const FRAME: u8 = 29;
    pub const BACK: u8 = 30;
}

/// The format is that of `.eh_frame`. All compiled code has a frame pointer from its second instruction on, and
/// whoever called somebody is behind that.
fn frames(runs: &[(usize, usize)]) -> Vec<u8> {
    let mut out: Vec<u8> = vec![];
    let entry = |out: &mut Vec<u8>, body: &[u8]| {
        let size = (body.len() + 4).next_multiple_of(8) - 4;
        out.extend((size as u32).to_ne_bytes());
        out.extend(body);
        out.resize(out.len() + size - body.len(), 0); // which does nothing
    };
    // The frame before begins 16 bytes above the frame pointer. Right below that is the way back, and then its frame pointer.
    let (frame, back) = (registers::FRAME, registers::BACK);
    entry(&mut out, &[0, 0, 0, 0, 1, 0, 1, 0x78, back, 0x0c, frame, 16, 0x80 | back, 1, 0x80 | frame, 2]);
    for (start, end) in runs {
        let to_first = out.len() as u32 + 4;
        entry(&mut out, &[&to_first.to_ne_bytes()[..], &start.to_ne_bytes(), &(end - start).to_ne_bytes()].concat());
    }
    out.extend([0; 4]);
    out
}

/// Other unwinders than that of GCC want the entries one by one. There a chain ends where the runtime called.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn tell_unwinder(runs: &[(usize, usize)]) {
    unsafe extern "C" { fn __register_frame(all: *const u8); }
    if runs.is_empty() { return }
    // In words, so everything is where it can be read at once.
    let words: Vec<u64> = frames(runs).chunks(8).map(|c| { let mut w = [0; 8]; w[..c.len()].copy_from_slice(c); u64::from_ne_bytes(w) }).collect();
    unsafe { __register_frame(words.leak().as_ptr().cast()) }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
fn tell_unwinder(runs: &[(usize, usize)]) { let _ = frames(runs); }

unsafe extern "C" {
    fn _Unwind_Backtrace(each: extern "C" fn(*mut c_void, *mut c_void) -> c_int, to: *mut c_void) -> c_int;
    fn _Unwind_GetIP(context: *mut c_void) -> usize;
    fn _Unwind_GetCFA(context: *mut c_void) -> usize;
}

struct Walk<'a> {
    code: &'a [Code],
    own: std::ops::Range<usize>, // the small stack of the actor, where everything began
    was_there: bool,
    found: Vec<(usize, u32)>, // the function and the line
    count: usize,
}

extern "C" fn step(context: *mut c_void, walk: *mut c_void) -> c_int {
    let walk = unsafe { &mut *walk.cast::<Walk>() };
    let (back, stack) = unsafe { (_Unwind_GetIP(context), _Unwind_GetCFA(context)) };
    let is_there = walk.own.contains(&stack);
    // Below it is whoever let this actor run, and that can be another one.
    if walk.was_there && !is_there { return 1 }
    walk.was_there |= is_there;
    // If there is no larger one, the function crashes right there.
    if let Some((function, line)) = place_of(walk.code, back) && (line & GROWS == 0 || walk.count == 0) {
        if walk.found.len() < SHOWN { walk.found.push((function, line & !GROWS)) }
        walk.count += 1;
    }
    (walk.count > MOST) as c_int
}

/// The function that goes on at this address, and the line of its call.
fn place_of(code: &[Code], back: usize) -> Option<(usize, u32)> {
    // The call may be the last thing in a function.
    let i = code.partition_point(|c| c.start < back).checked_sub(1)?;
    let c = &code[i];
    if c.file == 0 || back > c.start + c.size { return None }
    let at = c.calls.binary_search_by_key(&((back - c.start) as u32), |c| c.0).ok()?;
    Some((i, c.calls[at].1))
}

/// The functions around the running one, from the inside: each as `render room.etn:14`. `own` is the stack of the actor.
/// Those that ended with a call of the next one are gone.
#[inline(never)]
pub fn now(own: std::ops::Range<usize>, files: &[String]) -> Vec<String> {
    let code = CODE.read().unwrap();
    let mut walk = Walk { code: &code, own, was_there: false, found: vec![], count: 0 };
    unsafe { _Unwind_Backtrace(step, (&raw mut walk).cast()) };
    let mut out: Vec<String> = walk.found.iter().map(|(i, line)| {
        let c = &code[*i];
        let name = c.name.split('/').next().unwrap();
        let (before, name) = match c.kind {
            Kind::Named => ("", name),
            Kind::Lambda => ("a lambda in ", name),
            Kind::State => ("the state of ", name),
            Kind::Handler => ("on ", name.rsplit('.').next().unwrap()),
        };
        format!("{before}{name} {}:{line}", files[c.file])
    }).collect();
    match walk.count - walk.found.len() {
        0 => {}
        n if walk.count > MOST => out.push(format!("... and more than {}", n - 1)),
        n => out.push(format!("... and {n} more")),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_line_of_a_call() {
        let one = |start, file, calls: &[(u32, u32)]| Code { start, size: 50, name: "f", kind: Kind::Named, file, calls: calls.into() };
        let code = [one(1000, 1, &[(10, 3), (50, 4)]), one(1050, 0, &[(10, 7)]), one(1200, 2, &[(5, 9)])];
        // A call at the very end comes back to where the next function begins.
        assert_eq!([1010, 1050, 1205].map(|b| place_of(&code, b)), [Some((0, 3)), Some((0, 4)), Some((2, 9))]);
        // Not where no call is, in the library, between two functions, before the first and behind the last.
        assert_eq!([1011, 1060, 1150, 1200, 1000, 900, 5000].map(|b| place_of(&code, b)), [None; 7]);
    }
}
