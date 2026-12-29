//! `terium run --profile`: which functions the time goes to.
//!
//! Each thread that runs actors gets a signal after every millisecond that it was busy, and then looks at what
//! it runs. Compiled code keeps frame pointers, but the runtime and C do not. So with this option compiled code
//! notes in the `Ctx` where it is whenever it calls the runtime, and whatever the runtime calls keeps the
//! note from before (`Link`). With that, no frame of the runtime ever has to be read.

use crate::rt::actors;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Where compiled code called the runtime, or null and 0 if it did not.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Top {
    pub frame: *const Frame,
    pub calls: i64, // the label of the function that called, and in the lower half that of the one it called
}

/// Stands on the stack where the runtime called compiled code.
#[repr(C)]
pub struct Link {
    before: Top,
    link: *const Link,
}

/// What a frame pointer points to.
#[repr(C)]
pub struct Frame {
    before: *const Frame,
    back: usize, // into the function that called
}

/// What a function is called, and where it stands.
pub type Label = (String, String);

/// The label of what leads from the runtime to a function, or to C. It has a `Link`.
const LEADS: u32 = 0;
/// That of what only goes on to another function.
pub const HIDDEN: u32 = 1;

pub struct Code {
    pub places: Vec<(usize, usize, u32)>, // from where to where, and the label. In their order
    pub labels: Vec<Label>,
}

const EVERY: Duration = Duration::from_micros(997);
/// So many functions around the one that runs.
const MOST_FRAMES: usize = 250;
/// So many different stacks. A recursion can be at any depth.
const MOST_STACKS: usize = 100_000;
/// In place of a label: there are more functions around this.
const MORE: u32 = u32::MAX;
/// An actor of any kind, whose number stands before the frames. This is for none.
const NOBODY: u32 = u32::MAX;

/// What a thread saw, until somebody collects it. Only its signals write, and only the collector reads.
struct Seen {
    words: Box<[AtomicU32]>, // for each look: how many frames, the time in ns, the kind of actor, the frames
    written: AtomicUsize,
    read: AtomicUsize,
    busy: AtomicU64, // how long this thread was, in ns
}

const ROOM: usize = 1 << 16;

static FILE: OnceLock<String> = OnceLock::new();
static CODE: OnceLock<Code> = OnceLock::new();
static SEEN: OnceLock<Vec<Seen>> = OnceLock::new();

#[derive(Default)]
struct Sum {
    stacks: HashMap<Vec<u32>, u64>, // the kind of actor, then the frames from the inside
    looks: u64,
    rest: u64, // what did not fit in there any more
}

static SUM: Mutex<Option<Sum>> = Mutex::new(None);

/// Comes before the compiler.
pub fn begin(file: String) { FILE.set(file).unwrap() }

pub fn is_on() -> bool { FILE.get().is_some() }

pub fn set_code(code: Code) { let _ = CODE.set(code); }

/// Comes before the threads.
pub fn prepare(threads: usize) {
    if !is_on() { return }
    let new = || Seen { words: (0..ROOM).map(|_| AtomicU32::new(0)).collect(), written: AtomicUsize::new(0), read: AtomicUsize::new(0), busy: AtomicU64::new(0) };
    if SEEN.set((0..threads).map(|_| new()).collect()).is_err() { return }
    *SUM.lock().unwrap() = Some(Sum::default());
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = came as *const () as usize;
        // Not on the stack of an actor, which is small.
        action.sa_flags = libc::SA_RESTART | libc::SA_SIGINFO | libc::SA_ONSTACK;
        libc::sigaction(libc::SIGPROF, &action, std::ptr::null_mut());
    }
    let collecting = std::thread::Builder::new().name("profile".into()).spawn(|| loop {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(sum) = &mut *SUM.lock().unwrap() { collect(sum) } else { return }
    });
    collecting.expect("a thread");
}

/// The thread that calls this wants to be looked at.
pub fn watch_me() {
    if !is_on() { return }
    unsafe {
        let size = 128 << 10;
        let stack = libc::stack_t { ss_sp: Vec::<u128>::with_capacity(size / 16).leak().as_mut_ptr().cast(), ss_flags: 0, ss_size: size };
        libc::sigaltstack(&stack, std::ptr::null_mut());
        let mut event: libc::sigevent = std::mem::zeroed();
        event.sigev_notify = libc::SIGEV_THREAD_ID;
        event.sigev_signo = libc::SIGPROF;
        // `gettid` of libc is younger than some systems that Tetramorium runs on.
        event.sigev_notify_thread_id = libc::syscall(libc::SYS_gettid) as libc::pid_t;
        let mut timer: libc::timer_t = std::mem::zeroed();
        let every = libc::timespec { tv_sec: 0, tv_nsec: EVERY.as_nanos() as _ };
        let ok = libc::timer_create(libc::CLOCK_THREAD_CPUTIME_ID, &mut event, &mut timer) == 0
            && libc::timer_settime(timer, 0, &libc::itimerspec { it_interval: every, it_value: every }, std::ptr::null_mut()) == 0;
        if !ok { eprintln!("profile: the system gives this thread no timer, so its time is missing: {}", std::io::Error::last_os_error()) }
    }
}

/// Runs in the middle of anything, so it only reads, and writes to what is there already.
extern "C" fn came(_: libc::c_int, _: *const libc::siginfo_t, context: *const libc::ucontext_t) {
    let (Some(code), Some(seen)) = (CODE.get(), SEEN.get().and_then(|s| s.get(actors::thread_number()))) else { return };
    unsafe {
        let errno = *libc::__errno_location();
        let mut time: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time);
        let busy = time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64;
        let took = busy - seen.busy.swap(busy, Ordering::Relaxed);
        let mut stack = Stack { frames: [0; MOST_FRAMES + 1], count: 0 };
        let kind = match actors::what_runs() {
            Some((kind, top, link)) => {
                stack.walk(code, &Registers::of(&*context), top, link);
                kind as u32
            }
            None => NOBODY,
        };
        let frames = &stack.frames[..stack.count];
        let at = seen.written.load(Ordering::Relaxed);
        // If nobody has collected for so long, this one is lost, and its time goes to the next.
        if at + frames.len() + 3 - seen.read.load(Ordering::Acquire) <= ROOM {
            let head = [frames.len() as u32, took.min(u32::MAX as u64) as u32, kind];
            for (i, w) in head.iter().chain(frames).enumerate() { seen.words[(at + i) % ROOM].store(*w, Ordering::Relaxed) }
            seen.written.store(at + frames.len() + 3, Ordering::Release);
        } else {
            seen.busy.store(busy - took, Ordering::Relaxed);
        }
        *libc::__errno_location() = errno;
    }
}

struct Registers {
    pc: usize,
    frame: *const Frame,
    /// Where to go back to, if the function has just begun or is just ending. Then `frame` is still that
    /// of the one that called.
    back: [Option<usize>; 3], // before its first instruction, before its second, at its last
}

impl Registers {
    #[cfg(target_arch = "x86_64")]
    unsafe fn of(c: &libc::ucontext_t) -> Registers {
        let r = |i: libc::c_int| c.uc_mcontext.gregs[i as usize] as usize;
        let (pc, sp) = (r(libc::REG_RIP), r(libc::REG_RSP) as *const usize);
        let on_stack = |i| Some(unsafe { *sp.add(i) });
        // `push rbp` comes first, and the last one is `ret`.
        Registers { pc, frame: r(libc::REG_RBP) as _, back: [on_stack(0), on_stack(1), on_stack(0)] }
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn of(c: &libc::ucontext_t) -> Registers {
        let m = &c.uc_mcontext;
        Registers { pc: m.pc as usize, frame: m.regs[29] as _, back: [Some(m.regs[30] as usize); 3] }
    }

    /// The address to go back to, if it does not stand in the frame.
    unsafe fn back(&self, start: usize) -> Option<usize> {
        #[cfg(target_arch = "x86_64")]
        let (second, is_last) = (start + 1, matches!(unsafe { *(self.pc as *const u8) }, 0xc2 | 0xc3));
        #[cfg(target_arch = "aarch64")]
        let (second, is_last) = (start + 4, unsafe { *(self.pc as *const u32) } == 0xd65f03c0);
        match self.pc {
            pc if pc == start => self.back[0],
            pc if pc == second => self.back[1],
            _ if is_last => self.back[2],
            _ => None,
        }
    }
}

struct Stack {
    frames: [u32; MOST_FRAMES + 1], // from the inside
    count: usize,
}

impl Stack {
    /// Gives false if there is no more room.
    fn push(&mut self, label: u32) -> bool {
        if label == HIDDEN { return true }
        let has_room = self.count < MOST_FRAMES;
        self.frames[self.count] = if has_room { label } else { MORE };
        self.count += 1;
        has_room
    }

    unsafe fn walk(&mut self, code: &Code, now: &Registers, mut top: Top, mut link: *const Link) {
        // While compiled code runs, `top` is about a call that is over, and its frame may be gone.
        if let Some((start, label)) = code.at(now.pc) {
            if label != LEADS {
                self.push(label);
                let (back, frame) = match unsafe { now.back(start) } {
                    Some(back) => (back, now.frame),
                    None => unsafe { ((*now.frame).back, (*now.frame).before) },
                };
                if !unsafe { self.up(code, back, frame) } { return }
            }
            let Some(l) = (unsafe { link.as_ref() }) else { return };
            (top, link) = (l.before, l.link);
        }
        while let Some(frame) = unsafe { top.frame.as_ref() } {
            if !self.push(top.calls as u32) || !self.push((top.calls >> 32) as u32) || !unsafe { self.up(code, frame.back, frame.before) } { return }
            let Some(l) = (unsafe { link.as_ref() }) else { return };
            (top, link) = (l.before, l.link);
        }
    }

    /// Goes on to those that called, until it was the runtime.
    unsafe fn up(&mut self, code: &Code, mut back: usize, mut frame: *const Frame) -> bool {
        // The call may be the last thing in a function, so its own place is before the one to go back to.
        while let Some((_, label)) = code.at(back.wrapping_sub(1)) {
            if label == LEADS || !self.push(label) { return label == LEADS }
            let Some(f) = (unsafe { frame.as_ref() }) else { break };
            (back, frame) = (f.back, f.before);
        }
        true
    }
}

impl Code {
    /// The function that has this address: where it starts, and its label.
    fn at(&self, address: usize) -> Option<(usize, u32)> {
        let i = self.places.partition_point(|p| p.0 <= address).checked_sub(1)?;
        let (start, end, label) = self.places[i];
        (address < end).then_some((start, label))
    }
}

fn collect(sum: &mut Sum) {
    for s in SEEN.get().into_iter().flatten() {
        let (mut at, end) = (s.read.load(Ordering::Relaxed), s.written.load(Ordering::Acquire));
        let word = |i: usize| s.words[i % ROOM].load(Ordering::Relaxed);
        while at < end {
            let (count, took) = (word(at) as usize, word(at + 1) as u64);
            let stack: Vec<u32> = (at + 2..at + 3 + count).map(word).collect();
            sum.looks += 1;
            if sum.stacks.len() < MOST_STACKS || sum.stacks.contains_key(&stack) { *sum.stacks.entry(stack).or_default() += took } else { sum.rest += took }
            at += 3 + count;
        }
        s.read.store(at, Ordering::Release);
    }
}

const ROWS: usize = 40;

/// Comes when the program ends, also after Ctrl-C.
pub fn report() {
    let Some(file) = FILE.get() else { return };
    let Some(mut sum) = SUM.lock().unwrap().take() else { return };
    collect(&mut sum);
    let labels = &CODE.get().unwrap().labels;
    let all: u64 = sum.stacks.values().sum::<u64>() + sum.rest;
    let mut times: HashMap<u32, (u64, u64)> = HashMap::new(); // own, and with everything they call
    let mut itself = 0; // the time of Tetramorium outside of all functions
    let mut lines = vec![];
    for (stack, took) in &sum.stacks {
        let (kind, frames) = stack.split_first().unwrap();
        match frames.first() { Some(f) => times.entry(*f).or_default().0 += took, None => itself += took }
        for f in frames.iter().collect::<HashSet<_>>() { times.entry(*f).or_default().1 += took }
        let mut parts = vec![if *kind == NOBODY { "(terium)".into() } else { actors::kind_named(*kind as usize) }];
        parts.extend(frames.iter().rev().map(|f| match labels.get(*f as usize) {
            None => "(more)".into(),
            Some((name, place)) if place.is_empty() => name.clone(),
            Some((name, place)) => format!("{name} {place}"),
        }));
        if frames.is_empty() && *kind != NOBODY { parts.push("(terium)".into()) }
        lines.push(format!("{} {}\n", parts.join(";").replace('\n', " "), took / 1000));
    }
    if sum.rest > 0 { lines.push(format!("(stacks of too many kinds) {}\n", sum.rest / 1000)) }
    lines.sort();
    let share = |t: u64| t as f64 * 100.0 / all.max(1) as f64;
    let ms = |t: u64| t as f64 / 1e6;
    let mut out = format!("\nprofile: {:.0} ms of work, looked at {} times\n", ms(all), sum.looks);
    if all > 0 { out += &format!("{:>19}  {:>19}\n", "own", "with what it calls") }
    let mut rows: Vec<_> = times.into_iter().filter(|(l, (own, total))| *l != MORE && share((*own).max(*total)) >= 0.5).collect();
    rows.sort_by_key(|(l, (own, total))| (std::cmp::Reverse((*own, *total)), *l));
    let row = |own: u64, total: u64, name: &str| format!("{:>8.0} ms {:>5.1} %  {:>8.0} ms {:>5.1} %  {name}\n", ms(own), share(own), ms(total), share(total));
    for (l, (own, total)) in rows.iter().take(ROWS) {
        let (name, place) = &labels[*l as usize];
        out += &row(*own, *total, format!("{name}  {place}").trim_end());
    }
    if share(itself) >= 0.5 { out += &row(itself, itself, "(terium: messages, turns and connections)") }
    if rows.len() > ROWS { out += &format!("and {} more functions\n", rows.len() - ROWS) }
    out += &match std::fs::write(file, lines.concat()) {
        Ok(()) => format!("{file} has all of it, for https://speedscope.app or flamegraph.pl\n"),
        Err(e) => format!("cannot write {file}: {e}\n"),
    };
    eprint!("{out}");
}
