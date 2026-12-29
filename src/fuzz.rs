//! Throws broken input at everything that reads what others send, for `tests/fuzz.py`. Inputs that come to a
//! place nobody was at before are kept, and changed further. Only with the feature `fuzz`, and only of use
//! with the flags of the compiler that stand in that script: they count where the program comes by.
//!
//!     Tetramorium fuzz <what> <seconds> <folder> [<seed>]      a folder with inputs, which gets the new ones
//!     Tetramorium fuzz <what> <file>                           only this one, to look at a mistake

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub type Target = (&'static str, fn(&[u8]), &'static [&'static [u8]], &'static [&'static [u8]]);

/// Longer ones are only slow, but some mistakes need much of the same.
const USUAL: usize = 6_000;
const LONGEST: usize = 120_000;
/// Both are for `LONGEST`, and with a build that counts everything.
const SLOW: Duration = Duration::from_millis(900);
const LARGE: usize = 200 << 20;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(l.size(), Relaxed) + l.size();
        if now > MOST.load(Relaxed) { MOST.store(now, Relaxed) }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALL: Counting = Counting;

static COUNTERS: Mutex<Vec<(usize, usize)>> = Mutex::new(vec![]);

#[unsafe(no_mangle)]
extern "C" fn __sanitizer_cov_8bit_counters_init(start: *mut u8, stop: *mut u8) {
    let mut all = COUNTERS.lock().unwrap();
    let one = (start as usize, stop as usize - start as usize);
    if one.1 > 0 && !all.contains(&one) { all.push(one) }
}

fn counters() -> Vec<&'static mut [u8]> {
    COUNTERS.lock().unwrap().iter().map(|(at, n)| unsafe { std::slice::from_raw_parts_mut(*at as *mut u8, *n) }).collect()
}

pub struct Random(pub u64);
impl Random {
    pub fn next(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n.max(1)
    }
}

static PLACE: Mutex<String> = Mutex::new(String::new());

/// Why it is wrong, if it is.
fn once(f: fn(&[u8]), data: &[u8]) -> Option<String> {
    let before = LIVE.load(Relaxed);
    MOST.store(before, Relaxed);
    let begun = Instant::now();
    let found = catch_unwind(AssertUnwindSafe(|| f(data)));
    let took = begun.elapsed();
    if found.is_err() { return Some(PLACE.lock().unwrap().clone()) }
    if MOST.load(Relaxed) - before > LARGE { return Some(format!("needs {} MB", (MOST.load(Relaxed) - before) >> 20)) }
    if took > SLOW {
        // Others may have been in the way.
        let least = (0..3).map(|_| { let t = Instant::now(); f(data); t.elapsed() }).min().unwrap();
        if least > SLOW { return Some(format!("takes long: {} ms", least.as_millis())) }
    }
    None
}

fn change(r: &mut Random, all: &[Vec<u8>], words: &[&[u8]]) -> Vec<u8> {
    let mut s = all[r.next(all.len())].clone();
    for _ in 0..1 + r.next(5) {
        let at = r.next(s.len() + 1);
        let far = if r.next(4) == 0 { 400 } else { 8 };
        let end = (at + 1 + r.next(far)).min(s.len());
        match r.next(12) {
            0 if at < s.len() => s[at] ^= 1 << r.next(8),
            1 if at < s.len() => s[at] = r.next(256) as u8,
            2 if at < s.len() => s[at] = s[at].wrapping_add(r.next(9) as u8).wrapping_sub(4),
            3 => { s.drain(at..end); }
            4 => { let part = s[at..end].to_vec(); let to = r.next(s.len() + 1); s.splice(to..to, part); }
            5 => s.insert(at, r.next(256) as u8),
            6 => {
                let other = &all[r.next(all.len())];
                let from = r.next(other.len() + 1);
                let to = (from + 1 + r.next(600)).min(other.len());
                s.splice(at..at, other[from..to].iter().copied());
            }
            7 if r.next(20) == 0 && at < end => {
                let part = s[at..end].to_vec();
                let times = r.next((LONGEST - s.len().min(LONGEST)) / part.len() + 1);
                s.splice(at..at, part.repeat(times));
            }
            7 => s.truncate(at),
            8 if at < s.len() => s[at] = [0, 1, 0x7f, 0x80, 0xff, b'0', b'9', b'\n'][r.next(8)],
            _ if !words.is_empty() => {
                let word = words[r.next(words.len())];
                if r.next(3) == 0 { s.splice(at..(at + word.len()).min(s.len()), word.iter().copied()); } else { s.splice(at..at, word.iter().copied()); }
            }
            _ => {}
        }
    }
    s.truncate(LONGEST);
    s
}

fn hash(data: &[u8]) -> u64 { data.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)) }

/// Notes where the last input came by, and says whether something of that is new.
fn is_new(seen: &mut [u8]) -> bool {
    let (mut at, mut new) = (0, false);
    for part in counters() {
        // Hardly anything of the program is about one input.
        for few in part.chunks_mut(64) {
            if few.iter().fold(0, |a, b| a | b) == 0 { at += few.len(); continue }
            for c in few { if *c != 0 {
                let how = match *c { 1 => 1, 2 => 2, 3 => 4, 4..=7 => 8, 8..=15 => 16, 16..=31 => 32, 32..=127 => 64, _ => 128 };
                if seen[at] & how == 0 { seen[at] |= how; new = true }
                *c = 0;
            }
            at += 1; }
        }
    }
    new
}

pub fn run(args: &[String]) -> i32 {
    let all = crate::rt::fuzz::targets();
    let names = || all.iter().map(|t| t.0).collect::<Vec<_>>().join(" ");
    let Some((name, f, seeds, words)) = args.first().and_then(|n| all.iter().find(|t| t.0 == n)) else { println!("{}", names()); return 2 };
    let is_one = args.len() == 2;
    std::panic::set_hook(Box::new(move |p| {
        if is_one { eprintln!("{p}\n{}", std::backtrace::Backtrace::force_capture()) }
        *PLACE.lock().unwrap() = p.to_string();
    }));
    if is_one {
        let why = once(*f, &std::fs::read(&args[1]).expect("the file"));
        println!("{}", why.as_deref().unwrap_or("fine"));
        return why.is_some() as i32;
    }
    let (time, folder) = (Duration::from_secs(args[1].parse().expect("seconds")), Path::new(&args[2]));
    std::fs::create_dir_all(folder).expect("the folder");
    let mut r = Random(args.get(3).map_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64, |s| s.parse().expect("a seed")));
    // If the whole program goes down, the last input is still there.
    let last = folder.join("last");
    let file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&last).unwrap();
    file.set_len(LONGEST as u64 + 8).unwrap();
    let map = unsafe { libc::mmap(std::ptr::null_mut(), LONGEST + 8, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, std::os::fd::AsRawFd::as_raw_fd(&file), 0) } as *mut u8;
    let mut kept: Vec<Vec<u8>> = vec![];
    let mut waiting: Vec<Vec<u8>> = seeds.iter().map(|s| s.to_vec()).collect();
    let mut files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.file_name().unwrap().to_str().unwrap().starts_with("in-")).collect();
    files.sort();
    waiting.extend(files.iter().map(|p| std::fs::read(p).unwrap()));
    let known: HashSet<u64> = waiting.iter().map(|w| hash(w)).collect();
    let size: usize = counters().iter().map(|c| c.len()).sum();
    if size == 0 { println!("this was built without the flags that count"); return 2 }
    let mut seen = vec![0; size];
    let (mut times, mut problems) = (0u64, HashMap::<String, usize>::new());
    is_new(&mut vec![0; size]);
    let begun = Instant::now();
    // With what is there already it always comes to its end.
    while begun.elapsed() < time || !waiting.is_empty() {
        let data = waiting.pop().unwrap_or_else(|| change(&mut r, &kept, words));
        let data = if data.len() > USUAL && r.next(30) != 0 && !kept.is_empty() { data[..USUAL].to_vec() } else { data };
        unsafe {
            std::ptr::copy_nonoverlapping(data.len().to_le_bytes().as_ptr(), map, 8);
            std::ptr::copy_nonoverlapping(data.as_ptr(), map.add(8), data.len());
        }
        times += 1;
        let why = once(*f, &data);
        let new = is_new(&mut seen);
        if let Some(why) = why {
            // Numbers in a message do not make it another one.
            let kind: String = why.chars().filter(|c| !c.is_ascii_digit()).take(90).collect();
            let count = problems.entry(kind).or_default();
            *count += 1;
            if *count <= 2 {
                let to = folder.join(format!("wrong-{:016x}", hash(&data)));
                std::fs::write(&to, &data).unwrap();
                println!("{name}: {} bytes in {}\n  {}", data.len(), to.display(), why.replace('\n', "\n  "));
            }
        } else if new || kept.is_empty() {
            if !known.contains(&hash(&data)) { std::fs::write(folder.join(format!("in-{:016x}", hash(&data))), &data).unwrap() }
            kept.push(data);
        }
    }
    std::fs::remove_file(last).ok();
    println!("{name}: {times} inputs, {} kept, {} places, {} kinds of mistakes", kept.len(), seen.iter().filter(|s| **s != 0).count(), problems.len());
    !problems.is_empty() as i32
}
