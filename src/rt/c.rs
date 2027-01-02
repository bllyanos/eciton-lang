//! Functions of C libraries. The compiler makes a small function for each (see `compile/code.rs`),
//! which takes words out of memory and calls C with them. In here is what stands around that: what C
//! gets pointers to, on which thread it runs, and what comes back.

use crate::rt::actors::{self, crash};
use crate::rt::heap::{is_object, word};
use crate::rt::values::shapes;
use crate::rt::{bytes, heap, library, text};
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_void, CStr, CString};
use std::io::Write;
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// Code has names and texts that stay as long as the program.
type Str = &'static str;

/// Which thread calls the functions of a C library.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// The one that the actor runs in.
    Here,
    /// `on other threads`
    Others,
    /// `on one thread`: always the same.
    One,
}

/// What a value is for C.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Nothing,
    Whole { bits: u32, signed: bool },
    Bool,
    Double,
    Float, // which is a Float with 64 bits in Eciton
    Text,
    Bytes,
    Pointer,
}

/// Whether a parameter takes a value there, brings one back, or both. The last two are pointers to it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    In,
    Out,
    InOut,
}

pub struct Param {
    pub name: Str,
    pub way: Way,
    pub what: What,
    pub is_option: bool, // NULL is None
}

impl Param {
    /// Whether whoever calls gives something for it: the value, or how much room there is.
    pub fn is_given(&self) -> bool {
        self.way != Way::Out || self.what == What::Bytes
    }
}

/// A library that a project or package brings along.
pub struct Own {
    /// Its path from the root of the project.
    pub full: String,
    pub place: PathBuf,
    /// In a program from `eciton build`, its content. None if it is not in there.
    pub data: Option<Option<&'static [u8]>>,
}

impl Own {
    pub fn read(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.place).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { format!("there is no file {}", self.place.display()) } else { format!("cannot read {}: {e}", self.place.display()) })
    }

    /// Opens it, if need be from a file that is only in the memory.
    fn open(&self) -> Result<*mut c_void, String> {
        let open = |path: &str| {
            let path = CString::new(path).map_err(|_| "its path has a 0 in it".to_string())?;
            let found = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            if found.is_null() { Err(format!("The system says: {}", why())) } else { Ok(found) }
        };
        let Some(data) = self.data else {
            if !self.place.is_file() { return Err(format!("There is no file {}", self.place.display())) }
            return open(&self.place.canonicalize().map_err(|e| e.to_string())?.to_string_lossy());
        };
        let data = data.ok_or("It is not in this program")?;
        let fd = unsafe { libc::memfd_create(c"eciton-library".as_ptr(), libc::MFD_CLOEXEC) };
        if fd < 0 { return Err(format!("The system says: {}", std::io::Error::last_os_error())) }
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        file.write_all(data).map_err(|e| format!("The system says: {e}"))?;
        // It stays open until the end: with the same number, the system would take the next library for this one.
        std::mem::forget(file);
        open(&format!("/proc/self/fd/{fd}"))
    }
}

pub struct Function {
    pub name: Str,
    pub file: Str,
    pub line: u32,
    pub library: Str,
    pub own: Option<Own>,
    pub symbol: Str,
    pub runs: Runs,
    pub params: Vec<Param>,
    pub ret: Param,
}

impl Function {
    /// The same name can be another file in another package.
    fn key(&self) -> &str { self.own.as_ref().map_or(self.library, |o| &o.full) }
}

/// Calls the function at an address with words that stand in memory.
pub type Thunk = extern "C" fn(*const i64, usize) -> i64;

#[derive(Clone, Copy)]
struct Loaded {
    of: &'static Function,
    address: usize,
    thunk: Option<Thunk>,
    lane: Option<&'static Lane>,
}

static LOADED: AtomicPtr<Vec<Loaded>> = AtomicPtr::new(std::ptr::null_mut());

fn loaded() -> &'static [Loaded] {
    unsafe { LOADED.load(Ordering::Acquire).as_ref() }.map_or(&[], |all| all)
}

/// Finds what a program uses of C, before anything of it runs. Those from before are the first of them.
pub fn load(all: &[&'static Function]) -> Result<(), String> {
    let mut libraries: HashMap<&str, *mut c_void> = HashMap::new();
    let mut alone: HashMap<&str, &'static Lane> = HashMap::new();
    let mut out = loaded().to_vec();
    alone.extend(out.iter().filter(|l| matches!(l.of.runs, Runs::One)).filter_map(|l| Some((l.of.key(), l.lane?))));
    for &of in &all[out.len()..] {
        let place = format!("{}:{}", of.file, of.line);
        let library = match libraries.get(of.key()) {
            Some(l) => *l,
            None => {
                let failed = |why| format!("{place}: cannot load the C library `{}`, which `{}` is in. {why}", of.library, of.name);
                if let Some(own) = &of.own {
                    let found = own.open().map_err(failed)?;
                    libraries.insert(of.key(), found);
                    found
                } else {
                let name = CString::new(of.library).expect("a name that the checker has seen");
                let found = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
                if found.is_null() { return Err(failed(format!("The system says: {}", why()))) }
                libraries.insert(of.key(), found);
                found
                }
            }
        };
        let symbol = CString::new(of.symbol).expect("a name that the checker has seen");
        let address = unsafe { libc::dlsym(library, symbol.as_ptr()) } as usize;
        if address == 0 { return Err(format!("{place}: the C library `{}` has no function `{}`", of.library, of.symbol)) }
        let lane = match of.runs {
            Runs::Here => None,
            Runs::Others => Some(&OTHERS),
            Runs::One => Some(*alone.entry(of.key()).or_insert_with(|| Box::leak(Box::new(Lane::new(1))))),
        };
        out.push(Loaded { of, address, thunk: None, lane });
    }
    LOADED.store(Box::leak(Box::new(out)), Ordering::Release);
    Ok(())
}

fn why() -> String {
    let s = unsafe { libc::dlerror() };
    if s.is_null() { "nothing".into() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() }
}

/// The code that calls them, in the same order.
pub fn set_thunks(all: Vec<Thunk>) {
    let more: Vec<_> = loaded().iter().zip(all).map(|(l, t)| Loaded { thunk: Some(t), ..*l }).collect();
    LOADED.store(Box::leak(Box::new(more)), Ordering::Release);
}

// ---- threads

type Job = Box<dyn FnOnce(bool) + Send>;

/// Threads that only wait for C, so no actor has to.
struct Lane {
    most: usize,
    queue: Mutex<Queue>,
    news: Condvar,
}

struct Queue {
    jobs: VecDeque<Job>,
    threads: usize,
    idle: usize,
}

static OTHERS: Lane = Lane::new(256);
/// A thread without work ends after this time.
const REST: Duration = Duration::from_secs(10);
/// What C is used to have.
pub const STACK: usize = 8 << 20;

impl Lane {
    const fn new(most: usize) -> Lane {
        Lane { most, queue: Mutex::new(Queue { jobs: VecDeque::new(), threads: 0, idle: 0 }), news: Condvar::new() }
    }

    /// Does a job as soon as a thread is free. It hears `false` if there will never be one.
    fn put(&'static self, job: Job) {
        let mut q = self.queue.lock().unwrap();
        q.jobs.push_back(job);
        if q.jobs.len() > q.idle && q.threads < self.most {
            match std::thread::Builder::new().name("eciton-c".into()).stack_size(STACK).spawn(|| self.work()) {
                Ok(_) => q.threads += 1,
                Err(_) if q.threads == 0 => {
                    let job = q.jobs.pop_back().unwrap();
                    drop(q);
                    return job(false);
                }
                Err(_) => {}
            }
        }
        self.news.notify_one();
    }

    fn work(&self) {
        let mut q = self.queue.lock().unwrap();
        loop {
            if let Some(job) = q.jobs.pop_front() {
                drop(q);
                job(true);
                q = self.queue.lock().unwrap();
                continue;
            }
            q.idle += 1;
            // The only thread of a library stays the same until the end.
            q = if self.most == 1 { self.news.wait(q).unwrap() } else { self.news.wait_timeout(q, REST).unwrap().0 };
            q.idle -= 1;
            if self.most > 1 && q.jobs.is_empty() {
                q.threads -= 1;
                return;
            }
        }
    }
}

// ---- calling

/// Everything that C gets to see. It goes to another thread as a whole, so it outlives an actor that
/// ends in the meantime.
struct Call {
    words: Vec<i64>,
    buffers: Vec<Vec<u8>>, // the words point into these
    cells: Vec<i64>,       // and to these, so there is room for all of them from the beginning
}

/// What came back, and the text that it points to: the next call can be the end of that.
type Back = (Call, i64, Option<Vec<u8>>);

fn done(call: Call, thunk: Thunk, address: usize, ret: What) -> Back {
    let w = thunk(call.words.as_ptr(), address);
    let text = (matches!(ret, What::Text | What::Bytes) && w != 0).then(|| unsafe { CStr::from_ptr(w as *const _) }.to_bytes().to_vec());
    (call, w, text)
}

/// Calls a function of C with the values of its parameters that take one, and gives what comes back.
pub extern "C" fn call(i: i64, given: i64, t: i64) -> i64 {
    let c = &loaded()[i as usize];
    // Nothing that has to be given back is held where it crashes.
    match run(c, given as *const i64, t) {
        Ok(w) => w,
        Err(why) => crash(why),
    }
}

fn run(c: &'static Loaded, given: *const i64, t: i64) -> Result<i64, String> {
    let (f, thunk, address, ret) = (c.of, c.thunk.unwrap(), c.address, c.of.ret.what);
    let call = ready(c, given)?;
    let (call, w, text) = match c.lane {
        None => actors::on_thread_stack(move || done(call, thunk, address, ret)),
        Some(lane) => actors::handed_in("a function of C", move |give| lane.put(Box::new(move |can| give(can.then(|| done(call, thunk, address, ret))))))
            .ok_or_else(|| format!("`{}` needs a thread, and the system gives no more", f.name))?,
    };
    let back: Vec<(&Param, i64)> = f.params.iter().zip(call.words.iter().copied()).filter(|(p, _)| p.way != Way::In).collect();
    let count = back.len() + (ret != What::Nothing) as usize;
    let kind = |i: usize| if count == 1 { t as usize } else { shapes(t as usize)[0].fields[i].1 };
    let mut out = Vec::with_capacity(count);
    if ret != What::Nothing { out.push(value(f, &f.ret, w, text, kind(0))?) }
    for (p, at) in back {
        out.push(if p.what == What::Bytes {
            bytes::make(call.buffers.iter().find(|b| b.as_ptr() as i64 == at).unwrap())
        } else {
            value(f, p, read(unsafe { *(at as *const i64) }, p.what), None, kind(out.len()))?
        });
    }
    if count < 2 { return Ok(out.pop().unwrap_or(0)) }
    let w = library::make(count as i64, t, 0);
    for (i, v) in out.into_iter().enumerate() { heap::set(w, i, v) }
    Ok(w)
}

/// Turns values of Eciton into what C takes.
fn ready(c: &Loaded, mut given: *const i64) -> Result<Call, String> {
    let (f, n) = (c.of, c.of.params.len());
    let back = f.params.iter().filter(|p| p.way != Way::In).count();
    let mut call = Call { words: Vec::with_capacity(n), buffers: vec![], cells: Vec::with_capacity(back) };
    for p in &f.params {
        let mut w = 0;
        if p.is_given() {
            w = unsafe { *given };
            given = unsafe { given.add(1) };
        }
        if p.is_option { w = if is_object(w) { word(w, 0) } else { 0 } }
        let mut hold = |b: Vec<u8>| {
            let at = b.as_ptr() as i64;
            call.buffers.push(b);
            at
        };
        let w = match (p.way, p.what) {
            (Way::In, What::Text | What::Bytes) if w == 0 => 0,
            (Way::In, What::Text) => {
                let s = text::raw(w);
                if s.contains(&0) { return Err(format!("`{}` for `{}` has a `\\0` in it, which is the end of a string for C", p.name, f.name)) }
                let mut all = Vec::with_capacity(s.len() + 1);
                all.extend(s);
                all.push(0);
                hold(all)
            }
            // The actor waits here, and so its value stays.
            (Way::In, What::Bytes) if c.lane.is_none() => bytes::data(w).as_ptr() as i64,
            (Way::In | Way::InOut, What::Bytes) => hold(bytes::data(w).to_vec()),
            (Way::Out, What::Bytes) => {
                if w < 0 { return Err(format!("`{}` for `{}` cannot have room for {w} bytes", p.name, f.name)) }
                if w as usize > actors::most_memory() { return Err(format!("`{}` for `{}` wants room for {w} bytes, which is more memory than this actor may have", p.name, f.name)) }
                hold(vec![0; w as usize])
            }
            (Way::In, _) => w,
            _ => {
                call.cells.push(if p.what == What::Float { (f64::from_bits(w as u64) as f32).to_bits() as i64 } else { w });
                call.cells.last().unwrap() as *const i64 as i64
            }
        };
        call.words.push(w);
    }
    Ok(call)
}

/// The word for what C wrote into a cell. It only wrote as much as its type has.
fn read(cell: i64, what: What) -> i64 {
    match what {
        What::Whole { bits, signed: true } => cell << (64 - bits) >> (64 - bits),
        What::Whole { bits, signed: false } => ((cell as u64) << (64 - bits) >> (64 - bits)) as i64,
        What::Bool => (cell as u8 != 0) as i64,
        What::Float => (f32::from_bits(cell as u32) as f64).to_bits() as i64,
        _ => cell,
    }
}

/// What C gave, as a value of the type t.
fn value(f: &Function, p: &Param, w: i64, text: Option<Vec<u8>>, t: usize) -> Result<i64, String> {
    if !matches!(p.what, What::Text | What::Bytes | What::Pointer) { return Ok(w) }
    if w == 0 && p.is_option { return Ok(2) }
    if w == 0 { return Err(format!("`{}` gave NULL. If that can happen, it has to give an Option", f.name)) }
    let v = match text {
        Some(b) if p.what == What::Bytes => bytes::make(&b),
        Some(b) => text::make(std::str::from_utf8(&b).map_err(|_| format!("`{}` gave a string that is no UTF-8. If that can happen, it has to give Bytes", f.name))?),
        None => w,
    };
    if !p.is_option { return Ok(v) }
    let some = library::make(1, t as i64, 0);
    heap::set(some, 0, v);
    Ok(some)
}
