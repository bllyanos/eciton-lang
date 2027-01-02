//! A compiled program: machine code, and all that the runtime has to know about it. `eciton run` makes one and loads
//! it at once. `eciton build` writes it behind a small runtime, which loads it the same way.
//!
//! The code never changes, wherever it is. What only a running program knows, like where a function of the runtime is
//! or a text, stands in a slot behind the code, and the code reads it there.

use crate::chain;
use crate::packs;
use crate::rt::actors::{self, Entry, Super};
use crate::rt::bytes::Around;
use crate::rt::c::{self, Own, Param, Runs, Thunk, Way, What};
use crate::rt::decimal::Decimal;
use crate::rt::heap::{self, Kind};
use crate::rt::regex::Regex;
use crate::rt::rules::{Limit, Rule};
use crate::rt::values::{self, Form, Names, Shape};
use crate::rt::{bytes, decimal, library, text};
use crate::pack::{Pack, Reader, Writer};
use std::borrow::Cow;

/// How far something is from the start of the region that all code of a program is in.
pub type At = usize;

/// What stands in the word that compiled code reads.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Slot {
    /// A function of the runtime that compiled code calls on its own.
    Runtime(&'static str),
    /// One that a module of the library calls.
    Library(&'static str),
    Globals,
    Text(&'static str),
    Bytes(&'static [u8]),
    Decimal(String),
    /// A function that takes nothing along, as a value. Its code is there.
    Function(At),
    Around { is_text: bool, before: &'static [u8], after: &'static [u8] },
    /// Numbers that stand one behind the other.
    Numbers(Vec<i64>),
}

pub struct Function {
    pub start: At,
    pub size: usize,
    pub name: &'static str,
    pub kind: chain::Kind,
    pub file: usize,
    pub calls: Box<[(u32, u32)]>,
}

pub struct Handler {
    pub name: &'static str,
    pub params: Vec<usize>,
    pub ret: usize,
    pub run: At,
}

pub struct Spec {
    pub name: String,
    pub home: String,
    pub is_quiet: bool,
    pub params: Vec<usize>,
    pub state: Vec<usize>,
    pub init: At,
    pub handlers: Vec<Handler>,
    pub sup: Option<Super>,
    pub keeps: Vec<usize>,
}

pub struct Image {
    pub start: At,
    pub code: Cow<'static, [u8]>,
    pub slots_at: At,
    pub slots: Vec<Slot>,
    pub functions: Vec<Function>,
    pub specs: Vec<Spec>,
    pub registries: Vec<(String, Option<usize>, Option<String>)>,
    pub files: Vec<String>,
    pub globals: Vec<usize>,
    pub notes: Vec<(i64, i64, usize)>,
    pub thunks: Vec<At>, // for the functions of C
    pub constants: At,
    pub invoke: At,
    pub address: usize, // types
    pub down: usize,
    pub main: Option<At>,
    pub tests: Vec<(&'static str, &'static str, At)>,
}

impl Image {
    /// Whether the small runtime has all that this calls.
    pub fn fits_small(&self) -> bool {
        self.slots.iter().all(|s| if let Slot::Library(name) = s { library::is_in_small(name) } else { true })
    }
}

/// What `eciton build` writes, and the runtime has to know before it loads an image.
pub struct Whole {
    pub forms: Vec<Form>,
    pub rules: Vec<(usize, usize)>,
    pub c: Vec<&'static c::Function>,
    pub image: Image,
}

packs! {
    enum Slot { 0 Runtime(a), 1 Library(a), 2 Globals, 3 Text(a), 4 Bytes(a), 5 Decimal(a), 6 Function(a), 7 Around { is_text, before, after }, 8 Numbers(a) }
    struct Function { start, size, name, kind, file, calls }
    struct Handler { name, params, ret, run }
    struct Spec { name, home, is_quiet, params, state, init, handlers, sup, keeps }
    struct Image { start, code, slots_at, slots, functions, specs, registries, files, globals, notes, thunks, constants, invoke, address, down, main, tests }
    struct Whole { forms, rules, c, image }
    enum chain::Kind { 0 Named, 1 Lambda, 2 Handler, 3 State }
    struct Super { strategy, count, per }
    enum Form {
        0 Unit, 1 Int, 2 Infinity, 3 Float, 4 Bool, 5 Text, 6 Bytes, 7 Decimal, 8 Sized { name, bits, signed }, 9 List(a), 10 Map(a, b), 11 Shapes { name, is_struct, shapes },
        12 New(a, b, c), 13 Function, 14 Address, 15 Table(a), 16 Caller(a), 17 Pointer(a),
    }
    struct Shape { name, fields, names, rules, defaults }
    struct Names { own, fields }
    enum Rule { 0 Min(a), 1 Max(a), 2 Email, 3 Url, 4 Pattern(a, b) }
    enum Limit { 0 Fixed(a), 1 Config(a) }
    enum What { 0 Nothing, 1 Whole { bits, signed }, 2 Bool, 3 Double, 4 Float, 5 Text, 6 Bytes, 7 Pointer }
    enum Way { 0 In, 1 Out, 2 InOut }
    enum Runs { 0 Here, 1 Others, 2 One }
    struct Param { name, way, what, is_option }
    struct c::Function { name, file, line, library, own, symbol, runs, params, ret }
}

impl Pack for &'static c::Function {
    fn put(&self, w: &mut Writer) { (**self).put(w) }
    fn get(r: &mut Reader) -> Self { Box::leak(Box::new(Pack::get(r))) }
}

/// As the pattern was written. Its steps are made again.
impl Pack for Regex {
    fn put(&self, w: &mut Writer) { self.source.put(w) }
    fn get(r: &mut Reader) -> Self { Regex::new(<&str>::get(r)).unwrap_or_else(|(_, why)| panic!("{why}")) }
}

/// With the library itself, as the file of it is not there where the program runs.
impl Pack for Own {
    fn put(&self, w: &mut Writer) {
        self.full.put(w);
        let data = self.data.flatten().map(Cow::Borrowed).unwrap_or_else(|| self.read().unwrap_or_else(|why| crate::fail(why)).into());
        Some(data).put(w);
    }
    fn get(r: &mut Reader) -> Self {
        let full = String::get(r);
        Own { place: (&full).into(), full, data: Some(Option::get(r)) }
    }
}

/// Memory that code is put into. Everything in it is near enough for a call.
pub struct Region {
    base: *mut u8,
    size: usize,
}

unsafe impl Send for Region {}

/// Code and slots have to be on different pages, as nothing that runs can be written. No system has larger ones, so this
/// is for files that go to other computers.
pub const PAGE: usize = 1 << 16;

/// How large they are here.
pub fn own_page() -> usize { unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize } }

/// How far a call reaches, and so how much code there can be at most.
const REACH: usize = if cfg!(target_arch = "aarch64") { 1 << 27 } else { 1 << 31 };

impl Region {
    /// For code that comes bit by bit.
    pub fn that_grows() -> Region { Region::new(REACH) }

    /// Whether there is room behind this place, for more than anybody writes at once.
    pub fn has_room(&self, at: At) -> bool { at + (REACH >> 4) < self.size }

    pub fn new(size: usize) -> Region {
        let (access, flags) = (libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE);
        let base = unsafe { libc::mmap(std::ptr::null_mut(), size, access, flags, -1, 0) };
        if base == libc::MAP_FAILED { crate::fail(format!("there is no memory for the program: {}", std::io::Error::last_os_error())) }
        Region { base: base.cast(), size }
    }

    pub fn at(&self, at: At) -> *const u8 {
        assert!(at < self.size);
        unsafe { self.base.add(at) }
    }

    fn entry(&self, at: At) -> Entry { unsafe { std::mem::transmute::<*const u8, Entry>(self.at(at)) } }

    fn allow(&self, at: At, size: usize, how: i32) {
        if size == 0 { return }
        assert!(at % own_page() == 0 && at + size <= self.size, "a program has no more than {} MB of code", self.size >> 20);
        if unsafe { libc::mprotect(self.base.add(at).cast(), size, how) } != 0 { crate::fail(format!("this system does not let the program run its code: {}", std::io::Error::last_os_error())) }
    }

    /// What is there is never changed again.
    fn put(&self, at: At, data: &[u8], how: i32) {
        self.allow(at, data.len(), libc::PROT_READ | libc::PROT_WRITE);
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), self.base.add(at), data.len()) };
        self.allow(at, data.len(), how);
    }
}

/// A processor of ARM does not look on its own whether code that it knows has changed.
#[cfg(target_arch = "aarch64")]
fn make_visible(from: *const u8, size: usize) {
    unsafe extern "C" { fn __clear_cache(from: *const u8, to: *const u8); }
    unsafe {
        __clear_cache(from, from.add(size));
        // Other threads also have to forget what they have already read: to say so once, and then to ask for it.
        libc::syscall(libc::SYS_membarrier, 64, 0, 0);
        libc::syscall(libc::SYS_membarrier, 32, 0, 0);
    }
}

#[cfg(not(target_arch = "aarch64"))]
fn make_visible(_: *const u8, _: usize) {}

/// A program that is ready to start.
pub struct Compiled {
    pub main: Option<Entry>,
    pub tests: Vec<(&'static str, &'static str, Entry)>, // with their files
    pub constants: Entry,
}

/// Makes something that belongs to the program.
fn forever(f: impl FnOnce() -> i64) -> i64 {
    static mut LASTING: heap::Heap = heap::Heap::new();
    heap::with_heap(&raw mut LASTING, || {
        let w = f();
        heap::head(w).count = heap::FOREVER;
        w
    })
}

fn word_of(slot: &Slot, region: &Region, runtime: &[(&'static str, *const u8, usize)]) -> i64 {
    match slot {
        Slot::Runtime(name) => runtime.iter().find(|f| f.0 == *name).unwrap_or_else(|| panic!("the runtime has no {name}")).1 as i64,
        Slot::Library(name) => library::find(name).unwrap_or_else(|| panic!("the library has no {name}")) as usize as i64,
        Slot::Globals => &raw const actors::GLOBALS as i64,
        Slot::Text(s) => forever(|| text::make(s)),
        Slot::Bytes(b) => forever(|| bytes::forever(b)),
        Slot::Decimal(s) => forever(|| Decimal::parse(s).unwrap().write()),
        Slot::Function(at) => forever(|| {
            let w = heap::new(Kind::Parts, 0, 0, 8);
            heap::set(w, 0, region.at(*at) as i64);
            w
        }),
        Slot::Around { is_text, before, after } => Box::leak(Box::new(Around { is_text: *is_text, before, after })) as *const Around as i64,
        Slot::Numbers(all) => all.clone().leak().as_ptr() as i64,
    }
}

/// The types come first, as the compiler looks at them too.
pub fn set_types(forms: Vec<Form>, rules: &[(usize, usize)]) {
    values::set_types(forms, rules);
    let find = |f: fn(&Form) -> bool| values::types().iter().position(|t| f(&t.form)).unwrap();
    text::set_type(find(|f| matches!(f, Form::Text)));
    decimal::set_type(find(|f| matches!(f, Form::Decimal)));
}

/// Puts a program to its place and gets the runtime ready for it. The C libraries and types have to be there.
pub fn load(image: Image, region: &Region) -> Compiled {
    region.put(image.start, &image.code, libc::PROT_READ | libc::PROT_EXEC);
    make_visible(region.at(image.start), image.code.len());
    let runtime = library::functions();
    let words: Vec<u8> = image.slots.iter().flat_map(|s| word_of(s, region, &runtime).to_ne_bytes()).collect();
    region.put(image.slots_at, &words, libc::PROT_READ);
    chain::add(image.functions.into_iter().map(|f| chain::Code { start: region.at(f.start) as usize, size: f.size, name: f.name, kind: f.kind, file: f.file, calls: f.calls }).collect());
    let specs = image.specs.into_iter().map(|s| actors::Spec {
        name: s.name, home: s.home, is_quiet: s.is_quiet, params: s.params, state: s.state, init: region.entry(s.init),
        handlers: s.handlers.into_iter().map(|h| actors::Handler { name: h.name, params: h.params, ret: h.ret, run: region.entry(h.run) }).collect(),
        sup: s.sup, keeps: s.keeps,
    }).collect();
    c::set_thunks(image.thunks.iter().map(|at| unsafe { std::mem::transmute::<*const u8, Thunk>(region.at(*at)) }).collect());
    library::set_notes(image.notes);
    actors::set_program(actors::Program {
        specs, registries: image.registries.into_iter().map(|r| actors::Registry { name: r.0, holds: r.1, across: r.2 }).collect(), files: image.files,
        globals: image.globals, constants: region.entry(image.constants), invoke: region.entry(image.invoke), address: image.address, down: image.down,
    });
    Compiled { main: image.main.map(|at| region.entry(at)), tests: image.tests.into_iter().map(|(n, f, at)| (n, f, region.entry(at))).collect(), constants: region.entry(image.constants) }
}

impl Whole {
    /// Fails if a C library is missing.
    #[allow(dead_code)] // only `eciton-rt` has a whole one
    pub fn load(self) -> Result<Compiled, String> {
        c::load(&self.c)?;
        set_types(self.forms, &self.rules);
        let region = Region::new((self.image.slots_at + self.image.slots.len() * 8).next_multiple_of(PAGE));
        Ok(load(self.image, &region))
    }
}
