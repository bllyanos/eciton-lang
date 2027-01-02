//! Actors, and the threads that run them. Each actor has a stack and a heap of its
//! own, so it can be interrupted, go on in another thread, be thrown away where it
//! stands, or run out of stack without anybody else noticing.
//!
//! What an actor has for itself is in `Mine`: whichever thread runs it uses that
//! without asking. Everything that others see is in `World`, and there are two ways to it:
//!
//! - `shared`: all threads at once, for what happens all the time, like messages, turns and
//!   connections. What changes has a lock of its own: each actor and each connection (`grip`),
//!   and the queue of each thread. Most actors also come and go here. So one that was just found
//!   may be gone a moment later, and `grip` says so. Its memory stays until nobody can be looking
//!   at it any more (`Graves`).
//! - `locked`: one thread alone, for what concerns several at once: names, supervisors, links,
//!   and crashes.
//!
//! What is sent is copied before and after, and not while somebody holds a lock. Whoever has
//! the grip of an actor may take the lock of a queue or of the timers, but no second grip.
//!
//! An end that takes others along waits until no actor runs. Then one thread sorts it
//! out alone, so nobody is ever stopped in the middle of something.

use crate::chain;
use crate::profile::{self, Link, Top};
use crate::rt::heap::*;
use crate::rt::sort::{self, Sorting};
use crate::rt::stack::{self, Own, LARGE, SMALL};
use crate::rt::values::{self, copy, release, ty};
use crate::rt::traces::{self, Context, Open};
use crate::rt::{c, client, data::Data, database, folders, guests, http, http2, log, metrics, net, otlp, system, terminal, text, websocket, world, table, tls};
use std::any::Any;
use std::os::fd::{IntoRawFd, OwnedFd, RawFd};
use corosensei::{on_stack, Coroutine, CoroutineResult, Yielder};
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Write as _;
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::ptr::{null, null_mut};
use std::sync::atomic::{fence, AtomicBool, AtomicI32, AtomicI64, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::thread::Thread;
use std::time::{Duration, Instant};

pub mod far;
pub mod processes;
pub mod sockets;
pub mod topics;

/// How many calls and loop turns an actor gets before the next one runs.
const FUEL: i64 = 20_000;
const MAILBOX: usize = 16;
/// Whoever calls waits for the answer anyway, so a full mailbox need not hold it back. There is still an
/// end to it, as some give up and ask again.
const CALLS: usize = 1024;
/// How long a call waits, unless it says otherwise.
pub const PATIENCE: i64 = 5000;
pub const FOR_EVER: i64 = i64::MAX;
/// How often a thread without work looks for some, while others are busy.
const GLANCE: Duration = Duration::from_millis(1);
/// How long news about connections and printed lines can wait, while there is something
/// else to do.
const SLICE: u64 = 200_000;
/// How long a thread that finds nothing waits before it goes to sleep.
const NAP: Duration = Duration::from_micros(25);
/// Whoever waits behind a turn that takes longer than this can go to another thread, in ns.
const LONG: u64 = if SCATTERS { 0 } else { 50_000 };
/// So much work has to wait at a thread before others help, in ns. An actor runs best where the
/// one is that sent it something, as the message is still in the cache there.
const WORTH: u64 = if SCATTERS { 0 } else { 20_000 };
/// Everything moves between threads as often as it can, to find what goes wrong only rarely: see
/// `tests/stress.py`.
const SCATTERS: bool = cfg!(feature = "scatter");
/// With fewer turns than this in a second it is quiet, and after fewer there is hardly any
/// memory to give back.
const QUIET: u64 = 1000;

/// What compiled code reads directly. The offsets are in code.rs.
#[repr(C)]
pub struct Ctx {
    pub stack_limit: usize,
    pub fuel: i64,
    pub state: *mut i64,
    pub place: i64, // the file and the line of what runs, if it can crash
    pub top: Top, // these two only change with `--profile`
    pub link: *const Link,
}

/// Where the heap of an actor is, seen from the Ctx that compiled code has.
pub const HEAP_AT: i32 = std::mem::offset_of!(Mine, heap) as i32 - std::mem::offset_of!(Mine, ctx) as i32;

const NO_TOP: Top = Top { frame: null(), calls: 0 };

/// A function with its arguments in memory.
pub type Entry = extern "C" fn(*mut Ctx, *const i64) -> i64;

pub struct Handler {
    pub name: &'static str,
    pub params: Vec<usize>,
    pub ret: usize,
    pub run: Entry, // means nothing in a protocol
}

pub struct Super {
    pub strategy: String,
    pub count: usize,
    pub per: u64,
}

/// An actor, a supervisor or a protocol.
pub struct Spec {
    pub name: String,
    pub home: String, // the module and the name
    pub is_quiet: bool, // it is a part of the library, and has no spans of its own
    pub params: Vec<usize>,
    pub state: Vec<usize>,
    pub init: Entry, // not for supervisors
    pub handlers: Vec<Handler>,
    pub sup: Option<Super>,
    pub keeps: Vec<usize>, // these protocols
}

pub struct Registry {
    pub name: String,
    pub holds: Option<usize>,
    pub across: Option<String>, // what other nodes know it as, if they have it too
}

/// What a compiled program is made of.
pub struct Program {
    pub specs: Vec<Spec>,
    pub registries: Vec<Registry>,
    pub files: Vec<String>,
    pub globals: Vec<usize>,
    pub constants: Entry,
    pub invoke: Entry, // runs a function without arguments, which stands where they would
    pub address: usize, // types
    pub down: usize,
}

static PROGRAM: AtomicPtr<Program> = AtomicPtr::new(null_mut());

pub fn program() -> &'static Program {
    unsafe { &*PROGRAM.load(Ordering::Acquire) }
}

/// The first one comes before anything runs. `eciton repl` puts others in its place, which have the same at the
/// same numbers and more behind that. What the old ones were made of stays.
pub fn set_program(p: Program) {
    let is_running = !unsafe { WORLD }.is_null();
    if is_running {
        let old = globals();
        set_globals((0..p.globals.len()).map(|i| old.get(i).map_or(0, |g| g.load(Ordering::Acquire))));
        locked(|w| w.names.resize_with(p.registries.len(), HashMap::new));
    }
    PROGRAM.store(Box::leak(Box::new(p)), Ordering::Release);
}

enum Pause {
    Turn,
    Wait,
    /// As before, but nothing on the stack is needed again.
    Rest,
    End { reason: String, failed: bool, at: Option<Box<Spot>> }, // small, as every pause hands one over
}

/// Where something crashed.
#[derive(Default)]
struct Spot {
    place: String, // the file and the line
    handler: &'static str, // of the message that the actor worked on
    chain: Vec<String>, // who called whom, see `chain`
}

impl Spot {
    /// The lines below the message. Only one of them says nothing new if it is `main` or has no name of its own, like a
    /// handler or a lambda.
    fn lines(&self) -> String {
        if let [one] = &self.chain[..] && one.strip_suffix(&*self.place).is_some_and(|name| name == "main " || name.trim_end().contains(' ')) { return String::new() }
        let word = |i: usize, c: &str| if c.starts_with("...") { "" } else if i == 0 { "at " } else { "by " };
        self.chain.iter().enumerate().map(|(i, c)| format!("\n  {}{c}", word(i, c))).collect()
    }

    /// The same where the place does not stand behind the message.
    fn lines_or_place(&self) -> String {
        match self.lines() { l if l.is_empty() && !self.place.is_empty() => format!("\n  at {}", self.place), l => l }
    }

    /// Behind the message.
    fn behind(&self) -> String { if self.place.is_empty() { String::new() } else { format!(" {}", self.place) } }
}

type Routine = Coroutine<(), Pause, (), Own>;

struct Standing {
    routine: Routine,
    top: usize, // where its small stack begins
}

enum Life {
    /// Nothing is on its stack, so it has none: it did not start yet, or it is an actor
    /// without a message.
    Rests,
    Stands(Standing),
    /// The same, but what was on its stack is in here, and that is empty.
    Packed(Standing, Box<[u8]>),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Restart {
    Always,
    OnCrash,
    Never,
}

/// Values on their way from one heap to another, in memory of their own.
struct Parcel {
    words: Box<[i64]>,
    _heap: Option<Box<Heap>>, // none if there is nothing but numbers
}

/// An actor that is about to start.
pub struct Plan {
    spec: usize,
    args: Parcel,
    pub children: Vec<(Plan, Option<Place>, Restart)>,
}

/// A name in a registry.
pub type Place = (usize, String);

#[derive(Clone, Copy)]
enum Job {
    Main(Entry),
    Task, // its arguments are the function
    Errand, // the same, for whoever started it
    Deputy(usize), // the same, for whoever an actor would have answered, with a value of this type
    Server(usize),
    Super(usize),
}

struct Message {
    spec: u32, // what the sender knew the receiver as: itself, or a protocol it keeps
    tag: u32, // which handler of that
    args: Parcel,
    caller: Option<(usize, u64)>,
    trace: Option<Box<Sent>>,
}

/// Where a message belongs, and since when somebody could have taken it.
struct Sent {
    context: Context,
    at: Instant,
}

/// What the running actor works on is a part of a trace.
struct Following {
    context: Context,
    open: Option<Open>,             // the step that ends here
    before: Option<Box<Following>>, // where it goes on after that
}

enum News {
    /// The actor has just begun, again or for the first time.
    Start,
    Message(Message),
    /// It sent this to itself, also with `after`. It belongs to its life, so a timer does not run twice after a crash.
    Own(Message),
    Down { who: Who, kind: u32, reason: String },
    /// Something happened to its connection, or the last message with a receipt is done.
    Ready,
    /// Its connection is over, so it is too.
    Stop,
}

/// Instead of the number of a call: the sender only wants to know when the message is done.
const RECEIPT: u64 = u64::MAX;

/// Who sent this waits for nothing.
const NOBODY: u64 = u64::MAX - 1;

/// Somebody on another node sent this, and wants to know when there is room for more. The rest of the number says
/// for which actor. So whatever is smaller is a call.
const CREDIT: u64 = 1 << 63;

/// It is the program itself that waits, to end.
const ENDING: u64 = u64::MAX - 2;

/// An address outside of any heap.
#[derive(Clone, PartialEq)]
pub enum Who {
    Name(Place),
    Id(usize),
}

enum Reply {
    Value(Parcel),
    /// For somebody on another node.
    Written(Vec<u8>),
    Failed(String),
}

/// A list that most actors never have, so it takes only one word until then. Changing
/// it makes it, so look first whether there is anything in it.
struct Rare<T>(Option<Box<T>>);

impl<T> Default for Rare<T> {
    fn default() -> Self { Rare(None) }
}

impl<T: Default> Rare<T> {
    fn take(&mut self) -> T {
        self.0.take().map_or_else(T::default, |all| *all)
    }
}

impl<T> Deref for Rare<Vec<T>> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> { self.0.as_deref().unwrap_or(const { &Vec::new() }) }
}

impl<T> Deref for Rare<VecDeque<T>> {
    type Target = VecDeque<T>;
    fn deref(&self) -> &VecDeque<T> { self.0.as_deref().unwrap_or(const { &VecDeque::new() }) }
}

impl<T: Default> DerefMut for Rare<T> where Rare<T>: Deref<Target = T> {
    fn deref_mut(&mut self) -> &mut T { self.0.get_or_insert_default() }
}

// There can be very many actors, so the size of these two counts.

/// What only the actor itself uses, or whoever ends it.
struct Mine {
    id: usize,
    whole: *mut Actor, // what this is a part of
    job: Job,
    place: Option<Place>,
    args: Parcel,
    taken: Rare<VecDeque<News>>, // out of the mailbox, and comes before what is still there
    unread: AtomicUsize, // how many those are, for `eciton top`
    given: Box<[i64]>, // with the message, and not on the stack, which nobody clears after a `stop`
    ctx: Ctx,
    heap: Heap,
    state: Box<[i64]>,
    next: Vec<(usize, i64)>, // the state after this message, where it changes
    yielder: *const Yielder<(), Pause>,
    later: Vec<i64>, // functions that were put off
    files: Rare<Vec<i64>>,
    databases: Rare<Vec<i64>>,
    connections: Rare<Vec<RawFd>>,
    exchanges: Rare<Vec<(i64, Exchange)>>, // with other servers, that go on
    held: Rare<Vec<Box<dyn Any + Send>>>, // see `hold`
    answers: Option<(RawFd, u32)>, // the connection, and its serial, whose request it works on
    receipt: bool, // for the next message it sends
    listens: bool, // to a topic
    serving: Option<(usize, u64)>,
    asked: Option<Arc<Waiting>>, // the same, if the handler wants to know
    ending: Option<Box<(String, bool)>>,
    crash: Option<Box<(String, Spot)>>,
    works_on: &'static str, // the name of the handler that runs
    large: Option<Box<Own>>, // where it goes on when its own stack is full
    is_large: bool,          // it is there
    has_begun: bool,
    is_done: bool, // it said its last word
    trace: Option<Box<Following>>,
    deadline: Option<(Instant, i64)>, // what it does now has to be done by then, and how many ms that were
}

struct Actor {
    name: &'static str,
    // Whoever decides about it, and how.
    parent: Option<usize>,
    restart: Restart,
    joined: bool, // later on, with `under`
    starter: usize,
    grip: AtomicBool, // somebody uses what follows, but for `mine`
    is_gone: bool,    // whoever still finds it came too late
    // Its life.
    mine: Box<Mine>,
    life: Option<Life>, // not while it runs
    lives: u64,
    is_ready: bool, // it is in the queue
    is_drowsy: bool, // it slept when `Sweep` came by, and did not wake up since
    dormant: bool,  // it only starts again along with its supervisor
    // What it waits for, or is about to.
    waits: Option<Wait>,
    asleep: bool,
    woken: bool, // something came before it was asleep
    until: Option<Instant>,
    alarm: Option<Instant>, // when a timer looks at it
    // Messages.
    mailbox: VecDeque<News>,
    senders: Rare<VecDeque<usize>>, // they wait for room
    calls: u64,
    reply: Option<Reply>,
    errands: Option<Box<Errands>>,
    fetched: Option<Box<dyn Any + Send>>, // what another thread did for it
    // Who else cares.
    watchers: Rare<Vec<(usize, Who)>>,
    links: Rare<Vec<usize>>,
    // Only for supervisors.
    children: Rare<Vec<usize>>,
    recent: Rare<Vec<Instant>>,
}

/// The tasks that an actor can still wait for, and what came out, once they are done.
type Errands = BTreeMap<usize, Option<Result<Parcel, String>>>;

/// What somebody waits for, and from whom.
type Wait = (&'static str, &'static str);

/// In the place of a life: the actor did not end yet, and somebody else wants it to.
const CUT: u64 = u64::MAX;

/// An actor that said its last word.
struct End {
    id: usize,
    life: u64,
    reason: String,
    failed: bool,
    at: Spot,
    trace: Option<(u128, u64)>, // for the log
}

/// When something is due, and what: an actor wants to be looked at, or the message with this number
/// goes out.
type Due = (Instant, Alarm);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Alarm {
    Look(usize),
    Send(u64),
}

/// An open connection, what its actor wants to hear, and what is known. The system only
/// tells what changes, so this is forgotten before somebody tries, and never after.
struct Connection {
    grip: AtomicBool,
    actor: usize,
    serial: u32,
    is_watched: bool, // the system tells what happens to it
    reads: bool,      // `Ready`, when something comes in
    writes: bool,     // to be woken, when there is room to write
    sends: bool,      // `Ready`, when there is room to write
    pulls: bool,      // to be woken, when something comes in
    came: bool,       // there may be something to read
    ended: bool,      // and nothing more after that
    room: bool,       // there may be room to write
    server: usize,    // the HttpServer that it came to, or 0
    was_told: bool,   // that this server is closing
    http: Option<Box<http::Reader>>,
    socket: Option<Box<websocket::Reader>>,
    many: Option<Box<http2::Session>>,
    unsent: Vec<u8>, // nobody waits until it is out, see `flush_many`
    moves: bool,     // some of it went out since the last look
    tls: Option<Box<Secret>>, // what goes over it is secret
    papers: Option<Box<tls::Papers>>, // connections that come in at this port are, and this is their certificate
    early: Vec<u8>, // it came while nobody asked for it, see `pull`
    held: usize, // so many bytes are counted in `HELD` for it
}

/// What makes a connection secret.
struct Secret {
    tls: rustls::Connection,
    since: Instant,
    has_begun: bool, // something came
    is_over: bool,   // the other side said that nothing more comes
}

impl Secret {
    fn new(tls: impl Into<rustls::Connection>) -> Box<Secret> {
        Box::new(Secret { tls: tls.into(), since: Instant::now(), has_begun: false, is_over: false })
    }
}

/// The actors by their numbers, which are never used twice. A page goes away with the last
/// actor in it, and so does a block of pages, so those that are gone take no memory.
struct Table {
    blocks: Vec<AtomicPtr<Block>>, // only whoever is alone makes it longer
    room: AtomicUsize,             // for so many blocks
    count: AtomicUsize,            // of all actors there ever were
}

const PAGE: usize = 256;
const PAGES: usize = 1024;

struct Page {
    actors: [AtomicPtr<Actor>; PAGE],
    left: AtomicUsize, // they are there, or still to come
}

struct Block {
    pages: [AtomicPtr<Page>; PAGES],
    left: AtomicUsize,
}

impl Default for Page {
    fn default() -> Self { Page { actors: [const { AtomicPtr::new(null_mut()) }; PAGE], left: AtomicUsize::new(PAGE) } }
}

impl Default for Block {
    fn default() -> Self { Block { pages: [const { AtomicPtr::new(null_mut()) }; PAGES], left: AtomicUsize::new(PAGES) } }
}

/// What is there, or a new one. Several threads may need the first one at once.
fn made<T: Default>(at: &AtomicPtr<T>) -> &T {
    let mut it = at.load(Ordering::SeqCst);
    if it.is_null() {
        let new = Box::into_raw(Box::<T>::default());
        it = match at.compare_exchange(null_mut(), new, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => new,
            Err(other) => {
                drop(unsafe { Box::from_raw(new) });
                other
            }
        };
    }
    unsafe { &*it }
}

fn there<T>(at: &AtomicPtr<T>) -> Option<&T> {
    unsafe { at.load(Ordering::SeqCst).as_ref() }
}

impl Table {
    fn new() -> Table {
        let mut t = Table { blocks: vec![], room: AtomicUsize::new(0), count: AtomicUsize::new(0) };
        t.grow();
        t
    }

    /// With some to spare, for those who come at the same time.
    fn is_full(&self) -> bool {
        self.count.load(Ordering::Relaxed) / PAGE / PAGES + 1 >= self.room.load(Ordering::Relaxed)
    }

    fn grow(&mut self) {
        if !self.is_full() { return }
        self.blocks.resize_with((self.blocks.len() * 2).max(16), AtomicPtr::default);
        self.room.store(self.blocks.len(), Ordering::Relaxed);
    }

    /// Nobody else knows the number yet.
    fn put(&self, id: usize, a: Box<Actor>) -> *mut Actor {
        let page = made(&made(&self.blocks[id / PAGE / PAGES]).pages[id / PAGE % PAGES]);
        let a = Box::into_raw(a);
        page.actors[id % PAGE].store(a, Ordering::SeqCst);
        a
    }

    fn get(&self, id: usize) -> Option<*mut Actor> {
        let page = there(&there(self.blocks.get(id / PAGE / PAGES)?)?.pages[id / PAGE % PAGES])?;
        let a = page.actors[id % PAGE].load(Ordering::SeqCst);
        (!a.is_null()).then_some(a)
    }

    /// Nobody will be at this place any more.
    fn remove(&self, id: usize) {
        let block = &self.blocks[id / PAGE / PAGES];
        let pages = there(block).unwrap();
        let page = &pages.pages[id / PAGE % PAGES];
        let actors = there(page).unwrap();
        bury(&actors.actors[id % PAGE]);
        if actors.left.fetch_sub(1, Ordering::SeqCst) > 1 { return }
        bury(page);
        if pages.left.fetch_sub(1, Ordering::SeqCst) == 1 { bury(block); }
    }

    fn iter(&mut self) -> impl Iterator<Item = &mut Actor> {
        self.all().map(|a| unsafe { &mut *a })
    }

    fn all(&self) -> impl Iterator<Item = *mut Actor> {
        self.blocks.iter().filter_map(there).flat_map(|b| &b.pages).filter_map(there).flat_map(|p| &p.actors).map(|a| a.load(Ordering::SeqCst)).filter(|a| !a.is_null())
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        let throw = |at| drop(Dead::from(at));
        for block in &self.blocks {
            for page in there(block).into_iter().flat_map(|b| &b.pages) {
                there(page).into_iter().flat_map(|p| &p.actors).for_each(|a| drop(Dead::from(a)));
                drop(Dead::from(page));
            }
            throw(block);
        }
    }
}

/// The connections by their numbers, which the system uses again and again.
struct Lines {
    all: Vec<AtomicPtr<Connection>>, // only whoever is alone makes it longer
    room: AtomicUsize,
}

impl Lines {
    fn get(&self, fd: RawFd) -> Option<*mut Connection> {
        let c = self.all.get(fd as usize)?.load(Ordering::SeqCst);
        (!c.is_null()).then_some(c)
    }

    /// Before it is closed, as somebody else may get the number then.
    fn remove(&self, fd: RawFd) {
        guests::leave(fd);
        if let Some(c) = self.get(fd) { HELD.fetch_sub(std::mem::take(unsafe { &mut (*c).held }), Ordering::Relaxed); }
        if self.all.get(fd as usize).is_some_and(bury) { CONNECTIONS.fetch_sub(1, Ordering::SeqCst); }
    }
}

impl Drop for Lines {
    fn drop(&mut self) {
        self.all.iter().for_each(|c| drop(Dead::from(c)));
    }
}

/// Something that nobody finds any more. When this goes, its memory does too.
struct Dead(*mut (), unsafe fn(*mut ()));

unsafe impl Send for Dead {}

impl Dead {
    fn from<T>(at: &AtomicPtr<T>) -> Option<Dead> {
        let it = at.swap(null_mut(), Ordering::SeqCst);
        (!it.is_null()).then(|| Dead(it.cast(), |it| drop(unsafe { Box::from_raw(it.cast::<T>()) })))
    }
}

impl Drop for Dead {
    fn drop(&mut self) { unsafe { self.1(self.0) } }
}

/// Takes something away from where others find it. Gives whether it was there.
fn bury<T>(at: &AtomicPtr<T>) -> bool {
    let dead = Dead::from(at);
    let was_there = dead.is_some();
    open(&desk().unwrap_or(&desks()[0]).graves).fresh.extend(dead);
    was_there
}

/// Whoever is in `shared` may have found something just before it went. So it stays until every
/// thread was outside of that once.
#[derive(Default)]
struct Graves {
    fresh: Vec<Dead>,
    waiting: Vec<Dead>,
    seen: Vec<u64>, // `shares` of every desk, when these began to wait
}

const MANY: usize = 32;

struct World {
    number: u64, // every test has a world of its own
    actors: Table,
    names: Vec<HashMap<String, usize>>,
    lasting: Heap,
    fetching: usize,
    outside: usize, // so many of them wait for more than this program
    idle_since: Option<Instant>, // the clock is paused, and all wait for something from outside
    connections: Lines,
    ends: VecDeque<End>, // they wait until no actor runs
    looked: (Instant, u64), // when somebody last looked whether it is quiet, and the turns by then
    given_back: u64,        // the turns by the time that memory went back to the system
    is_test: bool,
    over: Option<(i32, String)>,
}

/// What a thread writes all the time and others rarely read. So it has a place of its own in the cache, where
/// nobody takes it away by looking at the rest.
#[repr(align(128))]
struct Apart {
    shares: AtomicU64, // odd while the thread is in `shared`
    turns: AtomicU64,
    calm: AtomicU64, // when it had nothing else to do, or looked for news
}

impl Apart {
    const fn new() -> Apart { Apart { shares: AtomicU64::new(0), turns: AtomicU64::new(0), calm: AtomicU64::new(0) } }
}

/// What a thread works on. Others only look, or take some of it.
#[repr(align(128))]
struct Desk {
    own: Apart,
    is_running: AtomicBool, // an actor
    is_away: AtomicBool,    // it sleeps, or waits for news
    is_called: AtomicBool,  // and should get up
    thread: Mutex<Option<Thread>>,
    begun: AtomicU64, // when its last turn began
    usual: AtomicU64, // how long its turns take
    ready: Mutex<VecDeque<usize>>,
    queued: AtomicUsize, // so many of them
    news: Mutex<VecDeque<net::News>>, // about connections, and nobody heard it yet
    heard: AtomicUsize,               // so much of it
    graves: Mutex<Graves>,
    tallies: Box<[Tally]>, // by `sort_of`
}

/// What one thread knows about all actors of a kind. Only that thread writes, so this costs nothing.
#[derive(Default)]
struct Tally {
    started: AtomicU64,
    crashed: AtomicU64,
    handled: AtomicU64,
    busy: AtomicU64, // in ns
}

fn tally(d: &Desk, of: usize, what: impl Fn(&Tally) -> &AtomicU64, more: u64) {
    // Kinds that `eciton repl` gets to know later may have no room.
    let Some(t) = d.tallies.get(of) else { return };
    let n = what(t);
    n.store(n.load(Ordering::Relaxed) + more, Ordering::Relaxed);
}

/// The kinds of actors: first these, then those of the program.
const OTHERS: [&str; 4] = ["main", "a function", "a task", "a reply"];

fn sort_of(job: Job) -> usize {
    match job { Job::Main(_) => 0, Job::Task => 1, Job::Errand => 2, Job::Deputy(_) => 3, Job::Server(spec) | Job::Super(spec) => OTHERS.len() + spec }
}

/// What is known about all actors of one name.
#[derive(Default)]
pub struct Sort {
    pub name: String,
    pub alive: u64,
    pub started: u64,
    pub crashed: u64,
    pub handled: u64,
    pub busy: u64,
    pub waiting: u64, // messages
    pub longest: u64, // so many of them for one actor
    pub memory: u64,
    pub largest: u64,
}

/// The name of a sort, as `look` gives it.
pub fn name_of_sort(sort: usize) -> &'static str {
    OTHERS.get(sort).copied().unwrap_or_else(|| program().specs.get(sort - OTHERS.len()).map_or("an actor", |s| &*s.name))
}

pub struct Look {
    pub kinds: Vec<Sort>,
    pub mailboxes: Vec<(u64, String)>, // the longest ones, and whose they are
    pub threads: usize,
    pub ready: usize,
    pub connections: usize,
}

/// So many mailboxes are shown by themselves.
const MAILBOXES: usize = 5;

/// Counts everything. That can be a million actors, so the others go on in between.
pub fn look() -> Look {
    let p = program();
    let mut all: Vec<Sort> = OTHERS.into_iter().chain(p.specs.iter().map(|s| s.name.as_str())).map(|n| Sort { name: n.into(), ..Sort::default() }).collect();
    let mut longest: Vec<(u64, usize, usize, Option<Place>)> = vec![];
    let mut out = Look { kinds: vec![], mailboxes: vec![], threads: 0, ready: 0, connections: CONNECTIONS.load(Ordering::Relaxed) };
    let mut next = 0;
    let mut is_over = false;
    while !is_over {
        locked(|_| {
            if unsafe { WORLD }.is_null() { return is_over = true }
            let table = &seen().actors;
            // So many at once take about a tenth of a millisecond.
            let mut left = 4;
            while left > 0 {
                if next >= table.count.load(Ordering::Relaxed) { return is_over = true }
                let Some(block) = table.blocks.get(next / PAGE / PAGES).and_then(there) else { next = (next / PAGE / PAGES + 1) * PAGE * PAGES; continue };
                if let Some(page) = there(&block.pages[next / PAGE % PAGES]) {
                    left -= 1;
                    for a in &page.actors {
                        let Some(a) = there(a) else { continue };
                        if a.dormant { continue }
                        let Some(k) = all.get_mut(sort_of(a.mine.job)) else { continue };
                        // It may be running, and then this is only about right.
                        let size = a.mine.heap.size() as u64;
                        let waiting = (a.mailbox.len() + a.mine.unread.load(Ordering::Relaxed)) as u64;
                        k.alive += 1;
                        k.waiting += waiting;
                        k.longest = k.longest.max(waiting);
                        if waiting > 0 && (longest.len() < MAILBOXES || longest[MAILBOXES - 1].0 < waiting) {
                            longest.truncate(MAILBOXES - 1);
                            let i = longest.partition_point(|l| l.0 >= waiting);
                            longest.insert(i, (waiting, sort_of(a.mine.job), a.mine.id, a.mine.place.clone()));
                        }
                        k.memory += size;
                        k.largest = k.largest.max(size);
                    }
                }
                next = (next / PAGE + 1) * PAGE;
            }
        });
    }
    out.mailboxes = longest.into_iter().map(|(waiting, sort, id, place)| {
        let mut name = all[sort].name.clone();
        if let Some(place) = place {
            name.push(' ');
            show_place(&place, &mut name);
        } else { write!(name, "#{id}").unwrap() }
        (waiting, log::plain(&name))
    }).collect();
    for d in desks() {
        out.threads += 1;
        out.ready += d.queued.load(Ordering::Relaxed);
        for (k, t) in all.iter_mut().zip(&d.tallies) {
            for (to, from) in [(&mut k.started, &t.started), (&mut k.crashed, &t.crashed), (&mut k.handled, &t.handled), (&mut k.busy, &t.busy)] { *to += from.load(Ordering::Relaxed) }
        }
    }
    // Two modules can have actors with the same name.
    for k in all.into_iter().filter(|k| k.started > 0) {
        match out.kinds.iter_mut().find(|o| o.name == k.name) {
            None => out.kinds.push(k),
            Some(o) => {
                for (to, more) in [(&mut o.alive, k.alive), (&mut o.started, k.started), (&mut o.crashed, k.crashed), (&mut o.handled, k.handled), (&mut o.busy, k.busy), (&mut o.waiting, k.waiting), (&mut o.memory, k.memory)] { *to += more }
                (o.longest, o.largest) = (o.longest.max(k.longest), o.largest.max(k.largest));
            }
        }
    }
    out
}

impl Desk {
    fn new() -> Desk {
        Desk {
            tallies: (0..OTHERS.len() + program().specs.len() + if talks() { 1000 } else { 0 }).map(|_| Tally::default()).collect(),
            own: Apart::new(), is_running: AtomicBool::new(false), is_away: AtomicBool::new(false), is_called: AtomicBool::new(false), thread: Mutex::new(None),
            begun: AtomicU64::new(0), usual: AtomicU64::new(1000), ready: Mutex::default(), queued: AtomicUsize::new(0), news: Mutex::default(), heard: AtomicUsize::new(0), graves: Mutex::default(),
        }
    }

    fn push(&self, id: usize) {
        let mut all = open(&self.ready);
        all.push_back(id);
        self.queued.store(all.len(), Ordering::Release);
    }

    fn pop(&self) -> Option<usize> {
        if self.queued.load(Ordering::Acquire) == 0 { return None }
        let mut all = open(&self.ready);
        let id = all.pop_front();
        self.queued.store(all.len(), Ordering::Release);
        id
    }

    fn add_news(&self, news: impl IntoIterator<Item = net::News>) {
        let mut all = open(&self.news);
        all.extend(news);
        self.heard.store(all.len(), Ordering::Release);
    }

    fn next_news(&self) -> Option<net::News> {
        if self.heard.load(Ordering::Acquire) == 0 { return None }
        let mut all = open(&self.news);
        let n = all.pop_front();
        self.heard.store(all.len(), Ordering::Release);
        n
    }

    /// Gives back the memory of what went away here, if there is enough of it, or if there is time.
    fn tidy(&self, has_time: bool) {
        let mut g = open(&self.graves);
        loop {
            if g.waiting.is_empty() {
                if g.fresh.len() < if has_time { 1 } else { MANY } { return }
                g.waiting = std::mem::take(&mut g.fresh);
                // What was taken away has to be out of sight before this looks who is there.
                fence(Ordering::SeqCst);
                g.seen = everybody().map(|a| a.shares.load(Ordering::SeqCst)).collect();
            }
            let is_past = || g.seen.iter().zip(everybody()).all(|(seen, a)| seen % 2 == 0 || a.shares.load(Ordering::SeqCst) != *seen);
            if has_time { spin_until(is_past) } else if !is_past() { return }
            g.waiting.clear();
        }
    }

    /// How much of its queue and of its news others should take now.
    fn too_much(&self, now: u64) -> (usize, usize) {
        let (queued, heard) = (self.queued.load(Ordering::Acquire), self.heard.load(Ordering::Acquire));
        if queued + heard == 0 { return (0, 0) }
        // The one who sits there does not come back to it soon, or not at all.
        if self.is_away.load(Ordering::SeqCst) || self.is_running.load(Ordering::Relaxed) && now.saturating_sub(self.begun.load(Ordering::Relaxed)) > LONG { return (queued.div_ceil(2), heard.div_ceil(2)) }
        if (queued + heard) as u64 * self.usual.load(Ordering::Relaxed) < WORTH { return (0, 0) }
        if SCATTERS { (queued.div_ceil(2), heard.div_ceil(2)) } else { (queued / 2, heard / 2) }
    }
}

/// When actors want to be woken, and messages for later. An actor is in here once at most, and not any
/// more when it ends: most of them get their answer long before their time is over.
struct Timers {
    /// With a message to itself goes the number of the life that sent it. For others that is 0.
    all: BTreeMap<Due, Option<Box<(Who, Message, u64)>>>,
    count: u64,
}

/// Whoever is in `locked`. The others wait for `ALL_MINE`.
static LOCK: Mutex<()> = Mutex::new(());
static ALL_MINE: AtomicBool = AtomicBool::new(false);
/// The program is over.
static OVER: Condvar = Condvar::new();
static mut WORLD: *mut World = std::ptr::null_mut();
static mut DESKS: Vec<Desk> = Vec::new();
/// The constants of the program, which compiled code reads as well, and how many there are.
pub static GLOBALS: AtomicPtr<AtomicI64> = AtomicPtr::new(null_mut());
static GLOBAL_COUNT: AtomicUsize = AtomicUsize::new(0);

static TIMERS: Mutex<Timers> = Mutex::new(Timers { all: BTreeMap::new(), count: 0 });
/// When the next of them is due.
static DUE: AtomicU64 = AtomicU64::new(u64::MAX);
static OUT: Mutex<Vec<u8>> = Mutex::new(vec![]);
static HAS_OUT: AtomicBool = AtomicBool::new(false);
/// There are ends that wait until no actor runs, so nobody should begin a turn.
static ENDS: AtomicBool = AtomicBool::new(false);
static IS_OVER: AtomicBool = AtomicBool::new(false);
static CONNECTIONS: AtomicUsize = AtomicUsize::new(0);
/// How many bytes wait at connections: of requests and messages that are not complete, and of answers over HTTP/2.
static HELD: AtomicUsize = AtomicUsize::new(0);
/// Threads that look around for something to do, those that sleep, and whether one waits for
/// news and for timers, was told to stop that, and when it stops by itself.
static NAPPING: AtomicUsize = AtomicUsize::new(0);
static SLEEPERS: Mutex<Vec<usize>> = Mutex::new(vec![]);
static ASLEEP: AtomicUsize = AtomicUsize::new(0);
static WATCHED: AtomicBool = AtomicBool::new(false);
static RUNG: AtomicBool = AtomicBool::new(false);
static WATCHED_UNTIL: AtomicU64 = AtomicU64::new(0);

static BEGINNING: LazyLock<Instant> = LazyLock::new(Instant::now);

/// The time in ns, as the clock for turns.
fn time_of(at: Instant) -> u64 {
    at.saturating_duration_since(*BEGINNING).as_nanos() as u64
}

/// After `time.pause` in a test, the time in ns that everything goes by that a program sees: timers, limits and
/// `time.now`. 0 if it is that of the system. It stands still while an actor runs, and only changes with the lock
/// of the world, see `World::jumps` and `World::catch_up`.
static CLOCK: AtomicU64 = AtomicU64::new(0);
/// What `system::now` was when this clock was at 0, in ms.
static WALL: AtomicI64 = AtomicI64::new(0);

/// A moment of the system, or what the paused clock says instead.
fn on_clock(now: Instant) -> Instant {
    match CLOCK.load(Ordering::Relaxed) { 0 => now, ns => *BEGINNING + Duration::from_nanos(ns) }
}

/// The time for all that a program waits for.
pub fn clock() -> Instant {
    on_clock(Instant::now())
}

/// The same for `time.ticks`, in ms.
pub fn ticks() -> i64 {
    (time_of(clock()) / 1_000_000) as i64
}

/// For `time.now`, if the clock is paused.
pub fn paused_now() -> Option<i64> {
    match CLOCK.load(Ordering::Relaxed) { 0 => None, ns => Some(WALL.load(Ordering::Relaxed) + (ns / 1_000_000) as i64) }
}

/// From here on the time only goes on when nothing else does. There is no way back, as every test is a program of its own.
pub fn pause_clock() {
    if !shared(|| seen().is_test) { crash("`time.pause` only works in tests") }
    locked(|_| if CLOCK.load(Ordering::Relaxed) == 0 {
        let now = time_of(Instant::now()).max(1);
        WALL.store(system::now() - (now / 1_000_000) as i64, Ordering::Relaxed);
        CLOCK.store(now, Ordering::Relaxed);
    })
}

fn open<T>(all: &Mutex<T>) -> MutexGuard<'_, T> {
    all.lock().unwrap_or_else(|e| e.into_inner())
}

/// Nobody has these for long, and to sleep and be woken takes much longer.
fn spin_until(is_so: impl Fn() -> bool) {
    let mut times = 0;
    while !is_so() {
        times += 1;
        if times < 500 { std::hint::spin_loop() } else { std::thread::yield_now() }
    }
}

/// The same in the middle of a turn. This is no work, so it does not count as such: helpers would
/// only make it longer.
#[inline(never)]
fn wait_until(is_so: impl Fn() -> bool) {
    let start = Instant::now();
    spin_until(is_so);
    WAITED.set(WAITED.get() + start.elapsed().as_nanos() as u64);
}

fn desks() -> &'static [Desk] {
    unsafe { &*(&raw const DESKS) }
}

/// The one of this thread, if it runs actors. Not inlined, for the reason that stands at
/// `heap::heap`.
#[inline(never)]
fn desk() -> Option<&'static Desk> {
    desks().get(NUMBER.get())
}

/// Threads that run no actors and still share the world: those that hear other nodes.
static SEATS: [Apart; 256] = [const { Apart::new() }; 256];
static IS_TAKEN: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
/// So many of them were ever in use at once.
static SEATED: AtomicUsize = AtomicUsize::new(0);

struct Seat(usize);

impl Seat {
    fn take() -> Seat {
        loop {
            if let Some(i) = IS_TAKEN.iter().position(|t| !t.swap(true, Ordering::SeqCst)) {
                SEATED.fetch_max(i + 1, Ordering::SeqCst);
                SEAT.set(i);
                return Seat(i);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        SEAT.set(usize::MAX);
        IS_TAKEN[self.0].store(false, Ordering::SeqCst);
    }
}

/// All who may be in `shared`. More can come at the end, and they see what is there by then.
fn everybody() -> impl Iterator<Item = &'static Apart> {
    desks().iter().map(|d| &d.own).chain(&SEATS[..SEATED.load(Ordering::SeqCst)])
}

/// This thread is alone with the world.
struct Held(Option<MutexGuard<'static, ()>>);

fn lock() -> Held {
    let mut held = Held(Some(open(&LOCK)));
    held.take_all();
    held
}

impl Held {
    fn take_all(&mut self) {
        ALL_MINE.store(true, Ordering::SeqCst);
        for a in everybody() { spin_until(|| a.shares.load(Ordering::SeqCst) % 2 == 0) }
    }

    fn wait_for(&mut self, bell: &Condvar) {
        ALL_MINE.store(false, Ordering::SeqCst);
        self.0 = Some(bell.wait(self.0.take().unwrap()).unwrap_or_else(|e| e.into_inner()));
        self.take_all();
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        ALL_MINE.store(false, Ordering::SeqCst);
    }
}

/// Only for whoever is alone with it.
fn world() -> &'static mut World {
    unsafe { &mut *WORLD }
}

/// For whoever is in `shared` too.
fn seen() -> &'static World {
    unsafe { &*WORLD }
}

/// Does something alone with the world. An actor must neither pause nor crash in here, as it
/// would keep the lock.
fn locked<T>(f: impl FnOnce(&'static mut World) -> T) -> T {
    let _lock = if is_alone() { None } else { Some(lock()) };
    f(world())
}

/// Does something while others may do so too. The same is forbidden in here, and `locked` too.
fn shared<T>(f: impl FnOnce() -> T) -> T {
    let _share = if is_alone() { None } else { Some(share()) };
    f()
}

struct Share(&'static Apart);

fn share() -> Share {
    let own = match desk() {
        Some(d) => &d.own,
        None => SEATS.get(SEAT.get()).expect("only threads with a desk or a seat share the world"),
    };
    loop {
        let n = own.shares.load(Ordering::Relaxed);
        own.shares.store(n + 1, Ordering::SeqCst);
        if !ALL_MINE.load(Ordering::SeqCst) { return Share(own) }
        own.shares.store(n + 2, Ordering::SeqCst);
        wait_until(|| !ALL_MINE.load(Ordering::Relaxed));
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        self.0.shares.store(self.0.shares.load(Ordering::Relaxed) + 1, Ordering::Release);
    }
}

/// An actor or a connection that nobody else changes now.
struct Grip<T: 'static>(&'static mut T, *const AtomicBool);

impl<T> Grip<T> {
    fn new(it: *mut T, grip: *const AtomicBool) -> Grip<T> {
        let grip_it = || !unsafe { &*grip }.swap(true, Ordering::Acquire);
        // Only looking does not take it away from whoever has it.
        if !grip_it() { wait_until(|| !unsafe { &*grip }.load(Ordering::Relaxed) && grip_it()) }
        Grip(unsafe { &mut *it }, grip)
    }
}

impl<T> Drop for Grip<T> {
    fn drop(&mut self) { unsafe { &*self.1 }.store(false, Ordering::Release) }
}

impl<T> Deref for Grip<T> {
    type Target = T;
    fn deref(&self) -> &T { self.0 }
}

impl<T> DerefMut for Grip<T> {
    fn deref_mut(&mut self) -> &mut T { self.0 }
}

/// None if it is gone, also if that was just now.
fn grip(id: usize) -> Option<Grip<Actor>> {
    let a = seen().actors.get(id)?;
    Some(Grip::new(a, unsafe { &raw const (*a).grip })).filter(|a| !a.is_gone)
}

/// The running actor. It is there, so nobody has to look for it.
fn grip_me() -> Grip<Actor> {
    let a = me().whole;
    Grip::new(a, unsafe { &raw const (*a).grip })
}

/// The connection itself. Its actor may use what it reads with without asking.
fn line(fd: RawFd) -> *mut Connection {
    seen().connections.get(fd).unwrap()
}

fn grip_line(fd: RawFd) -> Grip<Connection> {
    let c = line(fd);
    Grip::new(c, unsafe { &raw const (*c).grip })
}

thread_local! {
    static ME: Cell<*mut Mine> = const { Cell::new(std::ptr::null_mut()) };
    static ALONE: Cell<bool> = const { Cell::new(false) };
    /// Of its desk.
    static NUMBER: Cell<usize> = const { Cell::new(usize::MAX) };
    /// The same for `SEATS`.
    static SEAT: Cell<usize> = const { Cell::new(usize::MAX) };
    /// How long this thread waited for others in this turn, in ns.
    static WAITED: Cell<u64> = const { Cell::new(0) };
}

// These are not inlined, for the reason that stands at `heap::heap`.

#[inline(never)]
fn my_part() -> *mut Mine {
    ME.get()
}

#[inline(never)]
fn become_(mine: *mut Mine) -> *mut Mine {
    ME.replace(mine)
}

/// Whether this thread has the lock already, as no other actor runs.
#[inline(never)]
fn is_alone() -> bool {
    ALONE.get()
}

fn me() -> &'static mut Mine {
    unsafe { &mut *my_part() }
}

/// For whoever is alone with the world. Others only read what never changes: its name, its job and
/// who started it.
fn actor(id: usize) -> Option<&'static mut Actor> {
    seen().actors.get(id).map(|a| unsafe { &mut *a })
}

/// Whether it is there, and not only waits for its supervisor to start again.
fn awake(id: usize) -> bool {
    actor(id).is_some_and(|a| !a.dormant)
}

pub fn ctx() -> &'static mut Ctx {
    &mut me().ctx
}

// ---- what a running actor does

/// Keeps something while the running actor waits or may end. Nobody clears a stack that is thrown away, so what
/// only stood there would never be freed. `let_loose` gives it back, and the last one comes first.
fn hold<T: Any + Send>(it: T) -> &'static mut T {
    let mut it = Box::new(it);
    let at: *mut T = &mut *it;
    me().held.push(it);
    unsafe { &mut *at }
}

fn let_loose<T: Any>() -> T {
    *me().held.pop().unwrap().downcast().unwrap()
}

/// Keeps something until the running actor ends.
pub fn hold_on<T: Any + Send>(it: T) { me().held.push(Box::new(it)) }

/// Lets go of what `hold_on` keeps, where it is of no use any more.
pub fn forget_held<T: Any>(is_over: impl Fn(&T) -> bool) {
    if !me().held.is_empty() { me().held.retain(|h| !h.downcast_ref::<T>().is_some_and(&is_over)) }
}

/// Does something with data that may take until the other side has read it.
fn holding<T>(data: Vec<u8>, f: impl FnOnce(&[u8]) -> T) -> T {
    let out = f(hold(data));
    let_loose::<Vec<u8>>();
    out
}

fn pause(why: Pause) {
    let mine = me();
    // Whoever waits may do so for long.
    if !mine.is_large && matches!(why, Pause::Wait) { mine.large = None }
    unsafe { (*mine.yielder).suspend(why) };
    if me().ending.is_some() { give_up() }
    look_at_deadline();
}

fn look_at_deadline() {
    if let Some((at, ms)) = me().deadline && clock() >= at { crash(format!("this took longer than {ms} ms. `actors.limit_time` sets another limit")) }
}

/// The running actor has too much memory, so its next step is a turn, where it can crash.
#[cold]
pub fn look_soon() {
    if !my_part().is_null() { ctx().fuel = 0 }
}

/// The most memory that one actor has if nobody says otherwise: a quarter of what there is, so one
/// that never has enough does not take the others along.
fn usual_memory() -> usize {
    static USUAL: LazyLock<usize> = LazyLock::new(|| (system::memory() / 4).max(32 << 20));
    *USUAL
}

pub fn limit_memory(bytes: i64) {
    if bytes < 1 { crash(format!("an actor cannot do with {bytes} bytes of memory")) }
    me().heap.most = bytes as usize;
    look_soon();
}

/// The most that the running actor could ever have.
pub fn most_memory() -> usize {
    static ALL: LazyLock<usize> = LazyLock::new(system::memory);
    me().heap.most.min(*ALL)
}

/// From now on, and only for the message that an actor is at.
pub fn limit_time(ms: i64) {
    me().deadline = moment(ms).map(|at| (at, ms));
}

/// It was told to end: what it put off still runs, and then it is gone.
fn give_up() -> ! {
    let (reason, failed) = *me().ending.take().unwrap();
    run_later(0);
    end(reason, failed, None)
}

fn end(reason: String, failed: bool, at: Option<Box<Spot>>) -> ! {
    let yielder = me().yielder;
    unsafe { (*yielder).suspend(Pause::End { reason, failed, at }) };
    unreachable!("whoever ended never runs again")
}

pub fn crash(message: impl Into<String>) -> ! {
    let at = ctx().place;
    let file = &program().files[(at >> 32) as usize];
    let place = if file.is_empty() { String::new() } else { format!("{file}:{}", at as u32) };
    // What it put off needs time and memory too.
    me().deadline = None;
    me().heap.most = usize::MAX;
    if me().crash.is_none() {
        // Everything began right below this.
        let base = me().yielder as usize;
        let chain = chain::now(base - SMALL.bytes + 64..base + 1, &program().files);
        me().crash = Some(Box::new((message.into(), Spot { place, handler: me().works_on, chain })));
        if me().is_large { ctx().stack_limit -= LARGE.reserve / 2 } // there has to be room again for what was put off
    }
    run_later(0);
    let (reason, at) = *me().crash.take().unwrap(); // the first one counts
    end(reason, true, Some(Box::new(at)))
}

pub fn stop() -> ! {
    run_later(0);
    end("normal".into(), false, None)
}

/// Runs what was put off, up to a mark, the last first.
pub fn run_later(mark: usize) {
    while me().later.len() > mark {
        let f = me().later.pop().unwrap();
        (program().invoke)(ctx(), &f);
    }
}

pub fn put_off(f: i64) {
    me().later.push(f);
}

pub fn later_mark() -> usize {
    me().later.len()
}

/// A function of the program, which has its arguments in memory.
pub type Thunk = extern "C" fn(*mut Ctx, *const i64, i64) -> i64;

/// Runs a function whose stack is at its end, somewhere with more room.
pub fn grow(thunk: Thunk, code: i64, args: *const i64) -> i64 {
    in_large(|| thunk(ctx(), args, code))
}

fn in_large<T>(f: impl FnOnce() -> T) -> T {
    let mine = me();
    if mine.is_large { crash("stack overflow") }
    let large = mine.large.get_or_insert_with(|| Box::new(Own::new(&LARGE)));
    let small = std::mem::replace(&mut mine.ctx.stack_limit, large.limit());
    mine.is_large = true;
    /// Also after a panic, see `careful` in `library.rs`.
    struct Back(usize);
    impl Drop for Back {
        fn drop(&mut self) { (me().ctx.stack_limit, me().is_large) = (self.0, false) }
    }
    let _back = Back(small);
    on_stack(large.lend(), f)
}

/// For functions of the runtime that go deep into a value.
pub fn with_room<T>(f: impl FnOnce() -> T) -> T {
    let here = 0u8;
    if my_part().is_null() { return f() }
    let mine = me();
    let below = if mine.is_large { LARGE.reserve / 4 } else { SMALL.reserve / 2 };
    if (&raw const here as usize) < mine.ctx.stack_limit - below { in_large(f) } else { f() }
}

/// For C, which is used to more stack than an actor has. f must not pause.
pub fn on_thread_stack<T>(f: impl FnOnce() -> T + Send) -> T {
    unsafe { (*me().yielder).on_parent_stack(f) }
}

pub fn turn() {
    ctx().fuel = FUEL;
    let heap = &me().heap;
    if heap.size() > heap.most { crash(format!("this needs more than {} of memory, the most that one actor may have. `actors.limit_memory` sets another limit", shown_size(heap.most))) }
    look_at_deadline();
    // Whoever says its last words does not get to talk for ever.
    if is_alone() || is_wanted() { pause(Pause::Turn) }
}

/// Sorts, and lets others run meanwhile.
pub fn sorted<T: Copy + Send + 'static>(mut all: Vec<T>, order: impl Fn(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    if all.len() <= sort::PART || my_part().is_null() {
        all.sort_by(order);
        return all;
    }
    hold(Sorting::new(all)).run(order, turn);
    let_loose::<Sorting<T>>().done()
}

fn shown_size(bytes: usize) -> String {
    if bytes < 10_000_000 { format!("{} KB", bytes / 1000) } else { format!("{} MB", bytes / 1_000_000) }
}

fn moment(ms: i64) -> Option<Instant> {
    clock().checked_add(Duration::from_millis(ms.max(0) as u64)).filter(|_| ms < FOR_EVER / 1_000_000)
}

fn is_over(until: Option<Instant>) -> bool {
    until.is_some_and(|t| clock() >= t)
}

pub fn sleep(ms: i64) {
    let until = moment(ms);
    if until.is_none() && me().id == 0 && shared(|| seen().is_test) { crash("this test would sleep forever") }
    while !is_over(until) {
        shared(|| will_wait(until, ("the end of time", "")));
        pause(Pause::Wait);
    }
}

// ---- addresses

/// An address: the registry and the name, or a number and what stands there, below zero.
/// So everybody knows what kind an actor was, also when it is gone.
fn address_of(who: &Who, kind: u32) -> i64 {
    let w = new(Kind::Address, program().address, 0, 24);
    let (reg, id, name) = match who {
        Who::Name((reg, name)) => (*reg as i64, kind.wrapping_add(1) as i64, text::make(name)),
        Who::Id(id) => (-1 - kind as i64, *id as i64, text::make("")),
    };
    set(w, 0, reg);
    set(w, 1, id);
    set(w, 2, name);
    w
}

/// The address of a place, whoever has it.
pub fn address(place: Place) -> i64 {
    address_of(&Who::Name(place), NO_KIND)
}

/// What an actor is, by its number in the program. Main and tasks are nothing.
const NO_KIND: u32 = u32::MAX;

fn kind_of(job: Job) -> u32 {
    match job { Job::Server(spec) | Job::Super(spec) => spec as u32, _ => NO_KIND }
}

/// Whether an address leads to an actor of this kind, or to one that keeps this protocol.
pub fn is_kind(w: i64, spec: usize) -> bool {
    // Nobody told this node what that one is.
    if word(w, 0) == -1 - NO_KIND as i64 && far::is_far(word(w, 1) as usize) { return far::kind_there(word(w, 1) as usize).is_some_and(|k| is_one_of(k, spec)) }
    let kind = shared(|| match (word(w, 0), word(w, 1)) {
        (reg, _) if reg < 0 => Some((-1 - reg) as u32),
        (_, 1..) => Some(word(w, 1) as u32 - 1),
        // Without anybody there, it is what its registry holds.
        (reg, _) => find(w).and_then(|id| actor(id).map(|a| kind_of(a.mine.job)).or_else(|| far::kind_at(w))).or(program().registries[reg as usize].holds.map(|k| k as u32)),
    });
    kind.is_some_and(|k| is_one_of(k, spec))
}

fn is_one_of(kind: u32, spec: usize) -> bool {
    kind as usize == spec || program().specs.get(kind as usize).is_some_and(|s| s.keeps.contains(&spec))
}

/// Takes the name.
pub fn address_at(reg: i64, name: i64) -> i64 {
    if text::str(name).is_empty() { crash(format!("a name in `{}` cannot be empty", program().registries[reg as usize].name)) }
    let w = new(Kind::Address, program().address, 0, 24);
    set(w, 0, reg);
    set(w, 1, 0);
    set(w, 2, name);
    w
}

fn who(w: i64) -> Who {
    if word(w, 0) < 0 { Who::Id(word(w, 1) as usize) } else { Who::Name((word(w, 0) as usize, text::str(word(w, 2)).into())) }
}

pub fn show_address(w: i64, out: &mut String) {
    match who(w) {
        Who::Name(place) => show_place(&place, out),
        Who::Id(_) => out.push_str(&shared(|| shown_at(w))),
    }
}

fn show_place((reg, name): &Place, out: &mut String) {
    write!(out, "{}(", program().registries[*reg].name).unwrap();
    values::quote(name, out);
    out.push(')');
}

// From here on, functions that look at other actors are for whoever is in `shared` or `locked`.

fn shown(who: &Who) -> String {
    match who {
        Who::Name(place) => {
            let mut out = String::new();
            show_place(place, &mut out);
            out
        }
        Who::Id(id) => shown_id(*id, NO_KIND),
    }
}

fn shown_id(id: usize, kind: u32) -> String {
    let name = actor(id).map(|a| a.name).or(program().specs.get(kind as usize).map(|s| &*s.name)).unwrap_or("an actor");
    format!("{name}#{}{}", far::there_of(id), far::suffix(id))
}

fn shown_at(w: i64) -> String {
    match who(w) { Who::Id(id) => shown_id(id, (-1 - word(w, 0)) as u32), name => shown(&name) }
}

/// Whether messages can go to it. Of one on another node, only that one knows more.
fn is_there(id: usize) -> bool { awake(id) || far::is_far(id) && far::link_of(id).is_some() }

/// Gives the number of an actor, and it may be one on another node. Those are not among the actors here.
fn find(w: i64) -> Option<usize> {
    if word(w, 0) < 0 {
        let id = word(w, 1) as usize;
        return is_there(id).then_some(id);
    }
    seen().names[word(w, 0) as usize].get(text::str(word(w, 2))).copied()
}

fn find_who(who: &Who) -> Option<usize> {
    match who {
        Who::Name((reg, name)) => seen().names[*reg].get(name).copied(),
        Who::Id(id) => is_there(*id).then_some(*id),
    }
}

fn must_find(w: i64) -> Result<usize, String> {
    find(w).ok_or_else(|| format!("nobody is registered as {}", shown_at(w)))
}

fn or_crash<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|why| crash(why))
}

pub fn own_address() -> i64 {
    address_of(&me().place.clone().map_or(Who::Id(me().id), Who::Name), if me().place.is_some() { NO_KIND } else { kind_of(me().job) })
}

pub fn alive(w: i64) -> bool {
    match shared(|| find(w)) { Some(id) if far::is_far(id) => far::kind_there(id).is_some(), found => found.is_some() }
}

pub fn registered(reg: usize) -> Vec<i64> {
    let mut all: Vec<(usize, String)> = locked(|w| w.names[reg].iter().map(|(name, id)| (*id, name.clone())).collect());
    all.sort();
    all.into_iter().map(|(_, name)| address((reg, name))).collect()
}

// ---- messages

fn pack(params: &[usize], args: &[i64]) -> Parcel {
    if !params.iter().any(|t| ty(*t).counted) { return Parcel { words: args.into(), _heap: None } }
    let mut heap = Box::new(Heap::new());
    let words = with_heap(&mut *heap, || args.iter().zip(params).map(|(v, t)| copy(*v, *t)).collect());
    Parcel { words, _heap: Some(heap) }
}

impl Parcel {
    fn open(&self, params: &[usize]) -> Box<[i64]> {
        self.words.iter().zip(params).map(|(v, t)| copy(*v, *t)).collect()
    }
}

fn message(spec: usize, tag: usize, args: &[i64], caller: Option<(usize, u64)>) -> Message {
    Message { spec: spec as u32, tag: tag as u32, args: pack(&handler(spec, tag).params, args), caller, trace: following().map(|c| Box::new(Sent { context: c.clone(), at: Instant::now() })) }
}

fn handler(spec: usize, tag: usize) -> &'static Handler {
    &program().specs[spec].handlers[tag]
}

enum Delivered {
    Yes,
    Nobody,
    TooLate,
    /// It is not here, and the message has to go to another node.
    Far(usize, Message),
}

/// Puts a message into a mailbox, and waits while that is full.
fn deliver(to: i64, message: Message, until: Option<Instant>) -> Delivered {
    let ends = until.into_iter().chain(me().deadline.map(|d| d.0)).min();
    let (me, mut message, mut waited) = (me().id, Some(message), false);
    let most = if message.as_ref().is_some_and(|m| m.caller.is_some_and(|c| c.1 < CREDIT)) { CALLS } else { MAILBOX };
    loop {
        let sent = shared(|| {
            let Some(id) = find(to) else { return Some(Delivered::Nobody) };
            if far::is_far(id) { return Some(Delivered::Far(id, message.take().unwrap())) }
            let Some(mut a) = grip(id) else { return Some(Delivered::Nobody) };
            // The registry of a protocol can hold another kind of actor by now.
            if !is_one_of(kind_of(a.mine.job), message.as_ref().unwrap().spec as usize) { return Some(Delivered::Nobody) }
            // Whoever made room has taken it out of there, so it only stands there still if it had enough.
            if waited && is_over(ends) { a.senders.retain(|s| *s != me) }
            // There is only one with a receipt at a time. Its sender has to stay free, as
            // the receiver may be waiting for it.
            let has_receipt = message.as_ref().is_some_and(|m| m.caller.is_some_and(|c| c.1 == RECEIPT));
            // Whoever waited for room in its own mailbox would wait for ever.
            if a.mailbox.len() >= most && !has_receipt && id != me {
                if is_over(until) { return Some(Delivered::TooLate) }
                let name = a.name;
                drop(a);
                // Whatever makes room from here on wakes it. There may be some already.
                will_wait(until, ("room in the mailbox of ", name));
                let Some(again) = grip(id) else { return Some(Delivered::Nobody) };
                a = again;
                if a.mailbox.len() >= most {
                    a.senders.push_back(me);
                    return None;
                }
            }
            let message = message.take().unwrap();
            a.mailbox.push_back(if id == me && !has_receipt { News::Own(message) } else { News::Message(message) });
            tell_it(id, &mut a);
            Some(Delivered::Yes)
        });
        if let Some(sent) = sent { return sent }
        hold(message);
        pause(Pause::Wait);
        message = let_loose();
        waited = true;
    }
}

/// Everything here is borrowed.
pub fn send(to: i64, spec: usize, tag: usize, args: &[i64], delay: i64) {
    let at = if delay > 0 { moment(delay) } else { None };
    if delay > 0 && at.is_none() { return }
    let call = if std::mem::take(&mut me().receipt) { RECEIPT } else { NOBODY };
    let message = message(spec, tag, args, Some((me().id, call)));
    match at {
        None => if let Delivered::Far(id, message) = deliver(to, message, None) { far::cast(id, &message) },
        Some(at) => {
            let to = who(to);
            let mut message = message;
            if let Some(t) = &mut message.trace { t.at = at }
            let life = if shared(|| find_who(&to)) == Some(me().id) { unsafe { (*me().whole).lives } } else { 0 };
            send_at(at, to, message, life);
        }
    }
}

pub fn ask(to: i64, spec: usize, tag: usize, args: &[i64], limit: Option<i64>) -> i64 {
    let is_quiet = program().specs[spec].is_quiet;
    let step = following().filter(|_| !is_quiet).and_then(|c| traces::begin(Some(c), traces::Kind::Client, name_of(spec, handler(spec, tag))));
    let answer = ask_for(to, spec, tag, args, limit, step.as_ref().map(|s| &s.context));
    if let Some(step) = step { step.end(answer.as_ref().err().cloned()) }
    or_crash(answer)
}

fn ask_for(to: i64, spec: usize, tag: usize, args: &[i64], limit: Option<i64>, step: Option<&Context>) -> Result<i64, String> {
    let now = me().id;
    let limit = limit.unwrap_or(PATIENCE);
    let until = moment(limit);
    let h = handler(spec, tag);
    let mut message = Some(message(spec, tag, args, None));
    if let (Some(m), Some(step)) = (&mut message, step) { m.trace = Some(Box::new(Sent { context: step.clone(), at: Instant::now() })) }
    let (id, name) = shared(|| {
        let id = must_find(to)?;
        if far::is_far(id) { return Ok((id, "")) }
        let name = actor(id).unwrap().name;
        if id == now { return Ok((id, name)) }
        let mut a = grip_me();
        a.calls += 1;
        a.until = until;
        a.reply = None;
        message.as_mut().unwrap().caller = Some((now, a.calls));
        // The answer may be there before this one sleeps.
        will_wait_it(now, &mut a, until, ("an answer from ", name));
        drop(a);
        // Mostly it can go there at once, without looking again.
        if let Some(mut to) = grip(id) && limit > 0 && to.mailbox.len() < CALLS && is_one_of(kind_of(to.mine.job), spec) {
            to.mailbox.push_back(News::Message(message.take().unwrap()));
            tell_it(id, &mut to);
        }
        Ok::<_, String>((id, name))
    })?;
    if far::is_far(id) { return far::call(id, to, message.unwrap(), until, limit) }
    if id == now { return Err("an actor that waits for its own reply would wait forever".into()) }
    match message {
        None => pause(Pause::Wait),
        Some(message) => match deliver(to, message, until) {
            Delivered::Yes => {}
            Delivered::Nobody => return Err(format!("{name} has stopped")),
            Delivered::Far(id, message) => return far::call(id, to, message, until, limit),
            Delivered::TooLate => return Err(format!("{name} did not answer {} within {limit} ms", plain_name(h))),
        },
    }
    loop {
        let reply = shared(|| {
            let mut a = grip_me();
            if let Some(r) = a.reply.take() { return Some(r) }
            if is_over(until) {
                a.calls += 1; // an answer that still comes is for nobody
                return Some(Reply::Failed(format!("{name} did not answer {} within {limit} ms", plain_name(h))));
            }
            will_wait_it(now, &mut a, until, ("an answer from ", name));
            None
        });
        match reply {
            Some(Reply::Value(v)) => return Ok(v.open(&[h.ret])[0]),
            Some(Reply::Failed(why)) => return Err(why),
            Some(Reply::Written(_)) => unreachable!("this one is here"),
            None => pause(Pause::Wait),
        }
    }
}

/// The next one in the mailbox. If there is none, it has to pause now, or stop before
/// `until`. The reply to the last one goes out first.
fn next_news(until: Option<Instant>, what: &'static str, answer: Option<Answer>) -> Option<News> {
    let id = me().id;
    if !me().taken.is_empty() {
        if let Some((caller, reply)) = answer { shared(|| self::answer(caller, reply)); }
        let news = me().taken.pop_front();
        me().unread.store(me().taken.len(), Ordering::Relaxed);
        return news;
    }
    shared(|| {
        if let Some((caller, reply)) = answer { self::answer(caller, reply); }
        let mut a = grip_me();
        let Some(news) = a.mailbox.pop_front() else {
            will_wait_it(id, &mut a, until, (what, ""));
            return None;
        };
        // All at once, as it needs the mailbox for itself each time, and many may be sending.
        if !a.mailbox.is_empty() {
            me().unread.store(a.mailbox.len(), Ordering::Relaxed);
            *me().taken = std::mem::take(&mut a.mailbox);
        }
        // There is room again.
        let mut room = MAILBOX;
        while room > 0 && !a.senders.is_empty() {
            let sender = a.senders.pop_front().unwrap();
            drop(a);
            if wake(sender) { room -= 1 }
            a = grip_me();
        }
        Some(news)
    })
}

/// Waits for the end of an actor that is watched. 0 if none came in time.
pub fn receive(limit: i64) -> i64 {
    let until = moment(limit);
    loop {
        match next_news(until, NEWS, None) {
            Some(News::Down { who, kind, reason }) => {
                let w = new(Kind::Parts, program().down, 0, 16);
                set(w, 0, address_of(&who, kind));
                set(w, 1, text::make(&reason));
                return w;
            }
            Some(_) => unreachable!("only actors accept them"),
            None if is_over(until) => return 0,
            None => pause(Pause::Wait),
        }
    }
}

/// What an actor does first. Nobody can send it.
const START: &str = "Start/0";

const WORK: &str = "work";
const NEWS: &str = "a message";

/// Works until the mailbox is empty.
fn serve(own: usize) {
    let spec = &program().specs[own];
    let a = me();
    let c: *mut Ctx = &mut a.ctx;
    let mut first = None;
    if !std::mem::replace(&mut a.has_begun, true) {
        a.state[..spec.params.len()].copy_from_slice(&a.args.open(&spec.params));
        a.works_on = "";
        (spec.init)(c, std::ptr::null());
        first = spec.handlers.iter().any(|h| h.name == START).then_some(News::Start);
    }
    let mut answer = None;
    while let Some(news) = first.take().or_else(|| next_news(None, WORK, answer.take())) {
        let (h, args, caller) = match news {
            News::Start => (spec.handlers.iter().find(|h| h.name == START).unwrap(), [].into(), None),
            News::Message(m) | News::Own(m) => {
                let mut h = handler(m.spec as usize, m.tag as usize);
                if m.spec as usize != own { h = spec.handlers.iter().find(|o| o.name == h.name).unwrap() }
                if m.trace.is_some() || a_trace_is_left() { follow(own, h, m.trace, m.caller) }
                (h, m.args.open(&h.params), m.caller)
            }
            News::Down { who, kind, reason } => {
                let Some(h) = spec.handlers.iter().find(|h| h.name == "Down") else { continue };
                (h, [address_of(&who, kind), text::make(&reason)].into(), None)
            }
            News::Ready => (spec.handlers.iter().find(|h| h.name == "Ready").unwrap(), [].into(), None),
            News::Stop => stop(),
        };
        let is_message = caller.is_some();
        me().serving = caller;
        me().given = args;
        me().works_on = plain_name(h);
        let value = (h.run)(c, me().given.as_ptr());
        if me().asked.is_some() {
            // A handler without a type for its reply has no way to say that it replies now.
            if matches!(ty(h.ret).form, values::Form::Unit) { answers_later() }
            me().asked = None;
        }
        let a = me();
        a.given = [].into();
        a.deadline = None;
        let params = spec.params.len();
        for (i, v) in a.next.drain(..) {
            if ty(spec.state[i - params]).counted { release(a.state[i]) }
            a.state[i] = v;
        }
        answer = answer_with(h.ret, value);
        if is_message && let Some(d) = desk() { tally(d, OTHERS.len() + own, |t| &t.handled, 1) }
        if a.trace.is_some() { stop_following(&mut a.trace, None); }
    }
}

// ---- traces: see traces.rs

fn a_trace_is_left() -> bool { me().trace.is_some() }

/// What the running actor works on, if that is a part of a trace.
fn following() -> Option<&'static Context> {
    me().trace.as_ref().map(|f| &f.context)
}

/// The same for whoever may not be an actor.
pub fn context() -> Option<&'static Context> {
    if my_part().is_null() { None } else { following() }
}

/// Without the number of its arguments.
fn plain_name(h: &Handler) -> &'static str { h.name.split('/').next().unwrap() }

fn name_of(spec: usize, h: &Handler) -> String {
    format!("{}.{}", program().specs[spec].name, plain_name(h))
}

/// An actor takes a message that belongs to a trace. Whoever waits for the answer has a step for
/// that, so only a message that nobody waits for gets one here.
fn follow(own: usize, h: &Handler, sent: Option<Box<Sent>>, caller: Option<(usize, u64)>) {
    let Some(sent) = sent else { return me().trace = None };
    let has_step = program().specs[own].is_quiet || caller.is_some_and(|c| c.1 < CREDIT);
    me().trace = Some(Box::new(if has_step { Following { context: sent.context, open: None, before: None } } else {
        let mut open = traces::begin(Some(&sent.context), traces::Kind::Consumer, name_of(own, h));
        if let Some(o) = &mut open { o.add("eciton.waited_ms", Data::Float(sent.at.elapsed().as_micros() as f64 / 1000.0)) }
        Following { context: open.as_ref().map_or(sent.context, |o| o.context.clone()), open, before: None }
    }));
}

/// Ends every step that is still open. Gives where that was.
fn stop_following(trace: &mut Option<Box<Following>>, problem: Option<&str>) -> Option<(u128, u64)> {
    let mut last = None;
    while let Some(f) = trace.take() {
        last = Some((f.context.trace, f.context.span));
        if let Some(open) = f.open { open.end(problem.map(String::from)) }
        *trace = f.before;
    }
    last
}

/// What an actor works on that this one starts. It has a step of its own if there is a name.
fn hand_down(name: Option<&str>) -> Option<Box<Following>> {
    let context = following()?;
    let open = name.and_then(|name| traces::begin(Some(context), traces::Kind::Internal, name));
    Some(Box::new(Following { context: open.as_ref().map_or(context, |o| &o.context).clone(), open, before: None }))
}

/// Begins a step inside of the running actor, and gives its number.
pub fn begin_span(name: &str) -> i64 {
    let Some(open) = traces::begin(following(), traces::Kind::Internal, name) else { return 0 };
    let id = open.context.span as i64;
    let before = me().trace.take();
    me().trace = Some(Box::new(Following { context: open.context.clone(), open: Some(open), before }));
    id
}

pub fn finish_span(id: i64) {
    let mine = me();
    if id == 0 || mine.trace.as_ref().is_none_or(|f| f.context.span as i64 != id) { return }
    let f = *mine.trace.take().unwrap();
    mine.trace = f.before;
    let problem = mine.crash.as_ref().map(|c| c.0.clone());
    if let Some(open) = f.open { open.end(problem) }
}

/// A request to another server that is on its way.
struct Asking {
    method: String,
    start: Instant,
    step: Option<traces::Open>,
}

impl Asking {
    /// Gives it the header that lets the other server go on with the trace.
    fn begin(asked: &mut client::Asked) -> Asking {
        let mut step = traces::begin(following(), traces::Kind::Client, &*asked.method);
        if let Some(step) = &mut step {
            // What stands behind the `?` can be a secret, and so can a name before the `@`.
            let url = asked.url.split(['?', '#']).next().unwrap();
            let (scheme, rest) = url.split_once("://").unwrap_or(("", url));
            let host = rest.split('/').next().unwrap();
            let place = host.rsplit('@').next().unwrap();
            step.add("http.request.method", otlp::text(&asked.method));
            step.add("url.full", otlp::text(&format!("{scheme}://{place}{}", &rest[host.len()..])));
            step.add("server.address", otlp::text(place));
            if !asked.headers.iter().any(|h| h.0.eq_ignore_ascii_case("traceparent")) { asked.headers.push(("traceparent".into(), step.context.header())) }
        }
        Asking { method: asked.method.clone(), start: Instant::now(), step }
    }

    /// What came of it: a status or a mistake.
    fn end(self, answer: Result<i64, &str>) {
        let status = answer.unwrap_or(0) as u16;
        metrics::CLIENT.add(metrics::method(&self.method), status, self.start.elapsed());
        if let Some(step) = self.step { match answer { Ok(_) => step.end_with(status), Err(why) => step.end(Some(why.into())) } }
    }
}

fn asking<T>(mut asked: client::Asked, status: impl Fn(&T) -> i64, f: impl FnOnce(client::Asked) -> Result<T, String>) -> Result<T, String> {
    hold(Asking::begin(&mut asked));
    let answer = f(asked);
    let_loose::<Asking>().end(answer.as_ref().map(status).map_err(String::as_str));
    answer
}

/// Who waits, and for what.
type Answer = ((usize, u64), Reply);

/// The answer to a call, in the form that this caller needs.
fn value_for(caller: usize, t: usize, value: i64) -> Reply {
    if far::is_far(caller) { far::written(caller, t, value) } else { Reply::Value(pack(&[t], &[value])) }
}

/// What goes to whoever waits, if somebody does. Takes the value.
fn answer_with(t: usize, value: i64) -> Option<Answer> {
    let answer = me().serving.take().filter(|c| c.1 != NOBODY).map(|caller| (caller, if caller.1 < CREDIT { value_for(caller.0, t, value) } else { Reply::Failed(String::new()) }));
    if ty(t).counted { release(value) }
    answer
}

/// Somebody whose reply comes after the handler that got the message.
pub struct Waiting {
    caller: (usize, u64),
    ret: usize,
    name: &'static str, // of the server
    is_open: AtomicBool, // until then the handler itself is the one who replies
}

/// Those who will never get their reply, and why. They hear it in the next round of the thread: whoever
/// lets go of a value may be in the middle of something.
static FORSAKEN: Mutex<Vec<((usize, u64), String)>> = Mutex::new(vec![]);
static ANY_FORSAKEN: AtomicBool = AtomicBool::new(false);

impl Waiting {
    fn give_up(&self, why: &str) {
        if !self.is_open.swap(false, Ordering::AcqRel) { return }
        open(&FORSAKEN).push((self.caller, format!("{} {why}", self.name)));
        ANY_FORSAKEN.store(true, Ordering::Release);
    }

    /// One who had it does not need it any more, and lives on.
    pub fn forget(this: Arc<Waiting>) {
        if let Some(w) = Arc::into_inner(this) { w.give_up("let go of its caller before it answered") }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.give_up("stopped before it answered");
    }
}

fn tell_the_forsaken() {
    if !ANY_FORSAKEN.load(Ordering::Acquire) { return }
    ANY_FORSAKEN.store(false, Ordering::Release);
    let all = std::mem::take(&mut *open(&FORSAKEN));
    for (caller, why) in all { answer(caller, Reply::Failed(why)); }
}

/// Whoever sent the message that this actor has now, as a value of this type.
pub fn caller(t: usize) -> i64 {
    let a = me();
    let values::Form::Caller(ret) = ty(t).form else { unreachable!() };
    let name = unsafe { (*a.whole).name };
    let who = Arc::new(Waiting { caller: a.serving.unwrap_or((a.id, NOBODY)), ret, name, is_open: AtomicBool::new(false) });
    a.asked = Some(who.clone());
    table::new_caller(t, who)
}

/// The handler ends without a reply, and whoever has the caller gives it.
pub fn answers_later() {
    let a = me();
    let Some(who) = a.asked.take() else { return };
    // A connection that sends only wants to know that the actor is done with this message.
    if a.serving.is_some_and(|c| c.1 < CREDIT) {
        a.serving = None;
        who.is_open.store(true, Ordering::Release);
    }
    Waiting::forget(who);
}

/// Gives whether somebody still waited.
pub fn reply(to: i64, value: i64) -> bool {
    let to = table::waiting(to);
    if to.caller.1 >= CREDIT { return false }
    let reply = value_for(to.caller.0, to.ret, value);
    to.is_open.store(false, Ordering::Release);
    shared(|| answer(to.caller, reply))
}

pub fn address_of_caller(to: i64) -> i64 {
    let id = table::waiting(to).caller.0;
    let (who, kind) = shared(|| match grip(id) {
        Some(a) => a.mine.place.clone().map_or((Who::Id(id), kind_of(a.mine.job)), |p| (Who::Name(p), NO_KIND)),
        None => (Who::Id(id), NO_KIND),
    });
    address_of(&who, kind)
}

/// Lets a new actor work out the reply to the message that this actor has now. Whoever
/// waits for it hears how that one ends. Takes the function.
pub fn delegate(f: i64, name: &'static str, t: usize) {
    let caller = me().serving.take();
    me().asked = None;
    let theirs = pack(&[head(f).ty as usize], &[f]);
    release(f);
    let mut a = Actor::new(name, None, Job::Deputy(t), theirs, None, Restart::Never);
    a.mine.serving = caller;
    a.mine.trace = hand_down(None);
    come(a, |_| {});
}

/// The state after this message. Takes the value.
pub extern "C" fn next_state(i: i64, v: i64) {
    let (a, i) = (me(), i as usize);
    let Some(old) = a.next.iter_mut().find(|n| n.0 == i) else { return a.next.push((i, v)) };
    let old = std::mem::replace(&mut old.1, v);
    let Job::Server(spec) = a.job else { unreachable!() };
    let spec = &program().specs[spec];
    if ty(spec.state[i - spec.params.len()]).counted { release(old) }
}

// ---- starting and watching

/// Copies arguments, which the caller keeps, to where they outlive every restart.
pub fn plan(spec: usize, args: &[i64]) -> Plan {
    Plan { spec, args: pack(&program().specs[spec].params, args), children: vec![] }
}

pub fn place(address: i64) -> Option<Place> {
    match who(address) { Who::Name(p) => Some(p), Who::Id(_) => crash("only a registry gives an address that can be taken") }
}

/// Gives the address. If the name has to be free and is not, it is the address of whoever has it, or a crash.
pub fn spawn(plan: Plan, at: Option<Place>, under: Option<i64>, unless_taken: bool) -> i64 {
    let kind = plan.spec as u32;
    let spec = &program().specs[plan.spec];
    if at.is_none() && under.is_none() && spec.sup.is_none() {
        let mut a = Actor::new(&spec.name, None, Job::Server(plan.spec), plan.args, None, Restart::OnCrash);
        a.starter = me().id;
        return address_of(&Who::Id(come(a, |_| {})), kind);
    }
    // Either all names are free, or nobody starts.
    let mut wanted = vec![];
    collect(&plan, &at, &mut wanted);
    if far::is_joined() {
        // Other nodes have a say in this, and that takes a while.
        for place in &wanted {
            if far::claim(place) { continue }
            if unless_taken && at.as_ref() == Some(place) { return address(at.unwrap()) }
            crash(far::is_taken(place));
        }
    }
    let id = or_crash(locked(|w| {
        if unless_taken && let Some((reg, name)) = &at && w.names[*reg].contains_key(name) { return Ok(usize::MAX) }
        let boss = under.map(must_find).transpose()?;
        if boss.is_some_and(far::is_far) { return Err("a supervisor only looks after actors of its own node".into()) }
        if let Some(b) = boss && !matches!(actor(b).unwrap().mine.job, Job::Super(_)) {
            return Err(format!("{} is not a supervisor", actor(b).unwrap().name));
        }
        for (i, (reg, name)) in wanted.iter().enumerate() {
            let taken = w.names[*reg].get(name).map(|id| actor(*id).map_or("an actor on another node", |a| a.name))
                .or_else(|| wanted[..i].contains(&(*reg, name.clone())).then_some("another actor"));
            if let Some(holder) = taken { return Err(format!("{holder} is already registered as {}", shown(&Who::Name((*reg, name.clone()))))) }
        }
        let id = w.add(plan, at.clone(), boss, Restart::OnCrash);
        if let Some(b) = boss {
            actor(id).unwrap().joined = true;
            actor(b).unwrap().children.push(id);
        }
        w.start(id);
        Ok(id)
    }));
    match at { Some(place) => address(place), None => address_of(&Who::Id(id), kind) }
}

/// A new actor begins, while others go on. `first` happens before it can do anything.
fn come(mut a: Box<Actor>, first: impl FnOnce(usize)) -> usize {
    if seen().actors.is_full() { locked(|w| w.actors.grow()) }
    a.begin();
    shared(|| {
        let all = &seen().actors;
        let id = all.count.fetch_add(1, Ordering::Relaxed);
        a.mine.id = id;
        first(id);
        queue_up(id, unsafe { &mut *all.put(id, a) });
        id
    })
}

fn collect(plan: &Plan, at: &Option<Place>, out: &mut Vec<Place>) {
    out.extend(at.clone());
    plan.children.iter().for_each(|(p, at, _)| collect(p, at, out));
}

/// Runs a function on its own. Takes it.
pub fn spawn_function(f: i64, name: &'static str) -> i64 {
    let theirs = pack(&[head(f).ty as usize], &[f]);
    release(f);
    let mut a = Actor::new(name, None, Job::Task, theirs, None, Restart::Never);
    a.mine.trace = hand_down(Some(name));
    let id = come(a, |_| {});
    address_of(&Who::Id(id), NO_KIND)
}

/// Runs a function for the running actor, which can wait for what comes out. Gives its
/// number, and does not keep the function.
pub fn start_errand(f: i64) -> usize {
    let now = me().id;
    let theirs = pack(&[head(f).ty as usize], &[f]);
    let mut a = Actor::new("a task", None, Job::Errand, theirs, None, Restart::Never);
    a.starter = now;
    a.mine.trace = hand_down(Some("task"));
    come(a, |id| { grip_me().errands.get_or_insert_default().insert(id, None); })
}

/// The last thing that a task does.
pub fn errand_is_done(v: i64, t: usize) {
    let (id, found) = (me().id, pack(&[t], &[v]));
    shared(|| errand_ended(id, Ok(found)))
}

/// Keeps what came out of a task for whoever started it.
fn errand_ended(id: usize, found: Result<Parcel, String>) {
    let starter = actor(id).unwrap().starter;
    let Some(mut a) = grip(starter) else { return };
    let Some(e) = a.errands.as_mut().and_then(|all| all.get_mut(&id)).filter(|e| e.is_none()) else { return };
    *e = Some(found);
    if !a.asleep || a.waits.is_some_and(|w| w.0 == TASK) { wake_it(starter, &mut a); }
}

const TASK: &str = "a task";

/// Waits for what comes out of a task. Afterwards nobody can ask again, unless it is not
/// done yet.
pub fn outcome(id: usize, limit: i64, t: usize) -> Result<i64, String> {
    let now = me().id;
    let until = moment(limit);
    loop {
        let found = shared(|| {
            let mut a = grip_me();
            let all = a.errands.get_or_insert_default();
            match all.get(&id) {
                None => return Some(Err("only the actor that started a task can wait for it, and once".to_string())),
                Some(Some(_)) => return all.remove(&id).unwrap(),
                Some(None) => {}
            }
            if is_over(until) { return Some(Err(format!("the task is not done after {limit} ms"))) }
            will_wait_it(now, &mut a, until, (TASK, ""));
            None
        });
        match found {
            Some(found) => return found.map(|v| v.open(&[t])[0]),
            None => pause(Pause::Wait),
        }
    }
}

/// Many come and go while one stays, so now and then this forgets those that are gone.
fn add_watcher(a: &mut Actor, id: usize, who: Who) {
    let n = a.watchers.len();
    if n >= 64 && n.is_power_of_two() { a.watchers.retain(|w| actor(w.0).is_some() || far::is_far(w.0) && far::link_of(w.0).is_some()) }
    a.watchers.push((id, who));
}

pub fn watch(at: i64, link: bool) {
    let now = me().id;
    let other = || {
        let id = must_find(at)?;
        if id == now { return Err(format!("`{}` needs another actor, not the one that runs it", if link { "link" } else { "monitor" })) }
        Ok(id)
    };
    if !link {
        // Those over there can go at any moment, so this is no mistake of whoever watches.
        if far::watch(at) { return }
        let (who, kind) = (who(at), if word(at, 0) < 0 { (-1 - word(at, 0)) as u32 } else { NO_KIND });
        return or_crash(shared(|| {
            let id = find(at);
            if id == Some(now) { return other().map(drop) }
            // It can end just before, and nobody could know. So the news come at once.
            match id.and_then(grip) {
                Some(mut a) => add_watcher(&mut a, now, who),
                None => {
                    let reason = if matches!(who, Who::Name(_)) { format!("nobody is registered as {}", shown(&who)) } else { "it has ended already".into() };
                    put(now, News::Down { who, kind, reason })
                }
            }
            Ok(())
        }));
    }
    or_crash(locked(|_| {
        let id = other()?;
        if far::is_far(id) { return Err(format!("{} is on another node, and `link` only binds actors of the same one. Use `monitor`", shown_at(at))) }
        let a = actor(id).unwrap();
        if !a.links.contains(&now) {
            a.links.push(now);
            actor(now).unwrap().links.push(id);
        }
        Ok(())
    }))
}

pub fn own_database(i: i64) {
    me().databases.push(i);
}

/// Who sent the message that this actor has now, whether they wait for a reply, and until when.
pub fn who_asks() -> (usize, bool, Option<Instant>) {
    let Some((id, call)) = me().serving else { return (me().id, false, None) };
    if call >= CREDIT && call != ENDING { return (id, false, None) }
    (id, true, shared(|| grip(id).and_then(|a| a.until)))
}

pub fn owns_file(i: i64) {
    me().files.push(i);
}

pub fn attach_file(path: &str, access: i64) -> Result<i64, String> {
    if !world::is_special(path) { return world::attach(path, access) }
    let path = path.to_string();
    elsewhere("a file", move || world::attach(&path, access))
}

/// Does something with an open file. A pipe has to wait for others.
pub fn with_file<T: Send + 'static>(i: i64, is_large: bool, f: impl FnOnce() -> T + Send + 'static) -> T {
    if world::is_slow(i) || is_large { elsewhere("a file", f) } else { f() }
}

static HELPERS: Pool = Pool::new("eciton-waits");
/// They mostly wait. If all of them wait for each other, as at pipes, nothing would go on, so there are many.
const MOST_HELPERS: usize = 512;

/// Does something that takes long in another thread, so the other actors go on.
pub fn elsewhere<T: Send + 'static>(what: &'static str, f: impl FnOnce() -> T + Send + 'static) -> T {
    in_pool(&HELPERS, MOST_HELPERS, what, f)
}

/// The same for what nobody waits for.
pub fn aside(f: impl FnOnce() + Send + 'static) {
    HELPERS.run(MOST_HELPERS, Box::new(|_| f()));
}

/// The same for the hash of a password, which keeps a core busy and needs much memory. More at the same time than
/// there are cores would not be faster. What waits for actors that ended meanwhile is left out, and so is what waits for a
/// client that went away: otherwise a flood of log-ins would hold up the others long after everybody gave up. Then the
/// actor of the request ends too. A client may also say that it sends nothing more, and still wait, which looks the
/// same. So this only looks after `PATIENCE`, when many wait.
pub fn hashing<T: Send + 'static>(what: &'static str, f: impl FnOnce() -> T + Send + 'static) -> T {
    static HASHERS: Pool = Pool::new("eciton-hashes");
    const PATIENCE: Duration = Duration::from_secs(1);
    let (id, answers, since) = (me().id, me().answers, Instant::now());
    let done = handed_in(what, |give| {
        let (number, call) = shared(|| (world().number, actor(id).unwrap().calls));
        HASHERS.run(std::thread::available_parallelism().map_or(1, |n| n.get()), Box::new(move |can_run| {
            let (is_wanted, has_left) = {
                let _lock = lock();
                let is_wanted = !unsafe { WORLD }.is_null() && world().number == number && actor(id).is_some_and(|a| !a.is_gone && a.calls == call);
                (is_wanted, is_wanted && since.elapsed() >= PATIENCE && answers.is_some_and(has_left))
            };
            give(if has_left { None } else if is_wanted { Some(tried(can_run, f)) } else { Some(Err("nobody waits for it any more")) })
        }));
    });
    let Some(done) = done else { hang_up() };
    done.unwrap_or_else(|why| crash(format!("cannot wait for {what}: {why}")))
}

/// From here on, this actor works on a request that came over this connection.
pub fn answers(fd: RawFd) {
    me().answers = shared(|| seen().connections.get(fd).map(|c| (fd, unsafe { (*c).serial })));
}

/// Whether the other side of a connection is gone, or sends nothing more. Only for whoever has the lock, so nobody closes it.
fn has_left((fd, serial): (RawFd, u32)) -> bool {
    world().connections.get(fd).is_none_or(|c| unsafe { (*c).serial } != serial) || net::has_left(fd)
}

fn tried<T>(can_run: bool, f: impl FnOnce() -> T) -> Result<T, &'static str> {
    if !can_run { return Err("the system has no thread for this") }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|_| "Eciton itself made a mistake")
}

fn in_pool<T: Send + 'static>(pool: &'static Pool, most: usize, what: &'static str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let done = handed_in(what, |give| pool.run(most, Box::new(move |can_run| give(tried(can_run, f)))));
    done.unwrap_or_else(|why| crash(format!("cannot wait for {what}: {why}")))
}

/// Gets whether it has a thread to run in.
type Work = Box<dyn FnOnce(bool) + Send>;

/// Threads for work that would stop an actor and with it others. They stay a while for the next piece of it.
struct Pool {
    name: &'static str,
    todo: Mutex<Todo>,
    more: Condvar,
}

struct Todo {
    waiting: VecDeque<Work>,
    threads: usize,
    idle: usize,
}

impl Pool {
    const fn new(name: &'static str) -> Pool {
        Pool { name, todo: Mutex::new(Todo { waiting: VecDeque::new(), threads: 0, idle: 0 }), more: Condvar::new() }
    }

    fn run(&'static self, most: usize, work: Work) {
        let mut todo = open(&self.todo);
        todo.waiting.push_back(work);
        if todo.idle >= todo.waiting.len() { return self.more.notify_one() }
        if todo.threads >= most { return }
        todo.threads += 1;
        if std::thread::Builder::new().name(self.name.into()).spawn(move || self.work()).is_ok() { return }
        todo.threads -= 1;
        // The threads that are there will come to it, if there are any.
        if todo.threads > 0 { return }
        let work = todo.waiting.pop_back();
        drop(todo);
        if let Some(work) = work { work(false) }
    }

    fn work(&self) {
        let mut todo = open(&self.todo);
        loop {
            if let Some(work) = todo.waiting.pop_front() {
                drop(todo);
                work(true);
                todo = open(&self.todo);
                continue;
            }
            todo.idle += 1;
            let (back, waited) = self.more.wait_timeout(todo, Duration::from_secs(5)).unwrap_or_else(|e| e.into_inner());
            todo = back;
            todo.idle -= 1;
            if waited.timed_out() && todo.waiting.is_empty() {
                todo.threads -= 1;
                return;
            }
        }
    }
}

/// What only changes when this program does something. So a paused clock does not wait for it.
pub const CHANGE: &str = "a change in a database";

/// Waits for something that another thread makes. `begin` starts that, and gets what hands it in.
pub fn handed_in<T: Send + 'static>(what: &'static str, begin: impl FnOnce(Box<dyn FnOnce(T) + Send>)) -> T {
    handed_in_until(what, None, begin, || false).unwrap()
}

/// The same, but not for ever. When the time is over, `withdraw` says whether nothing will come
/// any more, and then this gives nothing.
pub fn handed_in_until<T: Send + 'static>(what: &'static str, until: Option<Instant>, begin: impl FnOnce(Box<dyn FnOnce(T) + Send>), withdraw: impl FnOnce() -> bool) -> Option<T> {
    let (id, is_outside) = (me().id, what != CHANGE);
    let (number, call) = locked(|w| {
        w.fetching += 1;
        w.outside += is_outside as usize;
        let a = actor(id).unwrap();
        a.calls += 1;
        a.fetched = None;
        (w.number, a.calls)
    });
    begin(Box::new(move |found| {
        let found = Box::new(found);
        let _lock = lock();
        // That world may be gone by now.
        if !unsafe { WORLD }.is_null() && world().number == number {
            world().catch_up();
            world().outside -= is_outside as usize;
            world().arrived(id, call, found);
            ring();
        }
    }));
    let (mut until, mut withdraw) = (until, Some(withdraw));
    loop {
        let found = locked(|_| {
            let found = actor(id).unwrap().fetched.take();
            if found.is_none() { will_wait(until, (what, "")) }
            found
        });
        if let Some(found) = found { return Some(*found.downcast().unwrap()) }
        if is_over(until) {
            until = None;
            if withdraw.take().is_some_and(|w| w()) {
                locked(|w| {
                    w.fetching -= 1;
                    w.outside -= is_outside as usize;
                });
                return None;
            }
            continue;
        }
        pause(Pause::Wait);
    }
}

pub fn fetch(asked: client::Asked) -> Result<client::Page, String> {
    asking(asked, |p: &client::Page| p.status, |asked| elsewhere("an answer from another server", move || client::send(asked)))
}

/// What an actor has begun with another server.
enum Exchange {
    Sends(#[allow(dead_code)] Sender), // only there to end along with the actor
    Reads(client::Coming),
}

/// A request whose body is still made. Whoever sent it waits meanwhile, and another actor passes the pieces on,
/// so it stands here.
struct Sending {
    going: client::Going,
    asking: Asking,
    maker: Option<usize>, // who makes the body
}

/// None while somebody works with it.
static SENDING: Mutex<BTreeMap<i64, Option<Box<Sending>>>> = Mutex::new(BTreeMap::new());

struct Sender(i64);

impl Drop for Sender {
    fn drop(&mut self) {
        // Closing takes time, and others wait for the lock.
        let _gone = open(&SENDING).remove(&self.0);
    }
}

fn next_exchange() -> i64 {
    static COUNT: AtomicU64 = AtomicU64::new(1);
    COUNT.fetch_add(1, Ordering::Relaxed) as i64
}

const PAGE_ELSEWHERE: &str = "an answer from another server";

/// Begins to read an answer. Its number is 0 if all of it is here.
pub fn open_answer(asked: client::Asked) -> Result<(i64, client::Page), String> {
    Ok(numbered(asking(asked, |p: &client::Opened| p.0.status, |asked| elsewhere(PAGE_ELSEWHERE, move || client::open_answer(asked)))?))
}

fn numbered((page, coming): client::Opened) -> (i64, client::Page) {
    let Some(coming) = coming else { return (0, page) };
    let number = next_exchange();
    me().exchanges.push((number, Exchange::Reads(coming)));
    (number, page)
}

fn take_answer(number: i64) -> Option<client::Coming> {
    let at = me().exchanges.iter().position(|e| e.0 == number)?;
    match me().exchanges.swap_remove(at).1 { Exchange::Reads(coming) => Some(coming), Exchange::Sends(_) => None }
}

/// The next piece of an answer. None is the end.
pub fn next_of_answer(number: i64) -> Result<Option<Vec<u8>>, String> {
    let Some(mut coming) = take_answer(number) else { return Ok(None) };
    let (coming, piece) = elsewhere(PAGE_ELSEWHERE, move || {
        let piece = coming.next();
        (coming, piece)
    });
    if let Ok(Some(_)) = piece { me().exchanges.push((number, Exchange::Reads(coming))) }
    piece
}

pub fn close_answer(number: i64) {
    drop(take_answer(number));
}

/// Begins a request whose body comes in pieces. It is over when the running actor ends.
pub fn begin_request(mut asked: client::Asked) -> Result<i64, String> {
    hold(Asking::begin(&mut asked));
    let going = elsewhere(PAGE_ELSEWHERE, move || client::Going::begin(asked));
    let asking: Asking = let_loose();
    match going {
        Ok(going) => {
            let number = next_exchange();
            open(&SENDING).insert(number, Some(Box::new(Sending { going, asking, maker: None })));
            me().exchanges.push((number, Exchange::Sends(Sender(number))));
            Ok(number)
        }
        Err(why) => {
            asking.end(Err(&why));
            Err(why)
        }
    }
}

/// Does something with such a request. None if it is over. If somebody else has it, that is only for a moment.
fn with_request<T>(number: i64, f: impl FnOnce(Box<Sending>) -> (Option<Box<Sending>>, T)) -> Option<T> {
    let sending = loop {
        let found = open(&SENDING).get_mut(&number)?.take();
        if let Some(sending) = found { break sending }
        sleep(1);
    };
    let (sending, found) = f(sending);
    // Whoever sent it may be gone by now, and the rest with it.
    if let Some(place) = open(&SENDING).get_mut(&number) { *place = sending }
    Some(found)
}

/// The server can have its answer before there is any body. If it wants one, the running actor makes it.
pub fn makes_body(number: i64) -> bool {
    let id = me().id;
    with_request(number, |mut s| {
        s.maker = Some(id);
        let is_open = s.going.is_open();
        (Some(s), is_open)
    }) == Some(true)
}

/// Sends a piece, or with none only looks after the connection. If the body is not wanted any more,
/// whoever makes it is stopped.
pub fn send_piece(number: i64, data: &[u8], is_last: bool) {
    let maker = with_request(number, |mut s| {
        if !s.going.add(data) || is_last {
            s = elsewhere("another server to read", move || {
                s.going.go_on();
                if is_last { s.going.end() }
                s
            });
        }
        let maker = s.maker.filter(|_| !s.going.is_open());
        (Some(s), maker)
    });
    if let Some(Some(id)) = maker { cut_it(id) }
}

/// The body is complete, or `why` says what went wrong with it. None if it has to be made once more, for
/// another server.
pub fn end_request(number: i64, why: &str, is_whole: bool) -> Result<Option<(i64, client::Page)>, String> {
    let end = with_request(number, |s| {
        let Sending { going, asking, .. } = *s;
        // If nobody wanted the body, it does not matter.
        if going.is_open() && !why.is_empty() {
            asking.end(Err(why));
            return (None, Err(why.to_string()));
        }
        hold(asking);
        let next = elsewhere(PAGE_ELSEWHERE, move || going.finish(is_whole));
        let asking: Asking = let_loose();
        match next {
            Ok(client::Next::Again(going)) => (Some(Box::new(Sending { going: *going, asking, maker: None })), Ok(None)),
            Ok(client::Next::Answer(answer)) => {
                asking.end(Ok(answer.0.status));
                (None, Ok(Some(answer)))
            }
            Err(why) => {
                asking.end(Err(&why));
                (None, Err(why))
            }
        }
    }).expect("whoever sent a request has it");
    if matches!(end, Ok(None)) { return Ok(None) }
    me().exchanges.retain(|e| e.0 != number);
    Ok(end?.map(numbered))
}

/// Everything in a file. What is small is there at once, and a thread for it would cost more.
pub fn read_file(path: &str) -> Result<String, String> {
    if world::is_small(path) { return world::read(path) }
    let path = path.to_string();
    elsewhere("a file", move || world::read(&path))
}

pub fn read_bytes(path: &str) -> Result<Vec<u8>, String> {
    if world::is_small(path) { return world::read_bytes(path) }
    let path = path.to_string();
    elsewhere("a file", move || world::read_bytes(&path))
}

/// Writing something large, or into a pipe, may take a while.
pub fn write_file(path: &str, data: &[u8], adds: bool) -> Result<(), String> {
    if data.len() < 1 << 20 && !world::is_special(path) { return world::write(path, data, adds) }
    let (path, data) = (path.to_string(), data.to_vec());
    elsewhere("a file", move || world::write(&path, &data, adds))
}

pub fn read_input_line() -> Result<Option<String>, String> {
    if world::has_input_line() { return world::read_input_line() }
    elsewhere("somebody to type", world::read_input_line)
}

pub fn read_input() -> Result<String, String> {
    elsewhere("somebody to type", world::read_input)
}

// ---- connections

/// Connects to another machine. Whoever gets the number has to own it.
pub fn dial(host: &str, port: i64) -> Result<RawFd, String> {
    let host = host.to_string();
    elsewhere("a connection", move || net::dial(&host, port)).map(OwnedFd::into_raw_fd)
}

/// Connects to a WebSocket of another server. Whoever gets the number has to `take_over`.
pub fn dial_socket(asked: client::Asked) -> Result<RawFd, String> {
    let client::Socket { stream, tls, came } = elsewhere("a connection", move || client::open(asked))?;
    let fd = stream.into_raw_fd();
    net::give_up_on_silence(fd);
    own_connection(fd);
    let reader = Box::new(websocket::Reader::new(came, websocket::MOST, true));
    shared(|| {
        let mut c = grip_line(fd);
        (c.socket, c.tls) = (Some(reader), tls.map(|t| Secret::new(*t)));
    });
    me().connections.retain(|c| *c != fd);
    Ok(fd)
}

/// From here on it is closed when the running actor ends.
pub fn own_connection(fd: RawFd) {
    // One with TLS is known since it came in.
    if shared(|| seen().connections.get(fd).is_some()) { return take_over(fd) }
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let mine = me();
    mine.connections.push(fd);
    let serial = COUNT.fetch_add(1, Ordering::Relaxed);
    // Often something is there already, so the first one just tries.
    let c = Connection { grip: AtomicBool::new(false), actor: mine.id, serial, is_watched: false, reads: false, writes: false, sends: false, pulls: false, came: true, ended: false, room: false, server: 0, was_told: false, http: None, socket: None, many: None, unsent: vec![], moves: false, tls: None, papers: None, early: vec![], held: 0 };
    let c = Box::into_raw(Box::new(c));
    let at = fd as usize;
    if at >= seen().connections.room.load(Ordering::Relaxed) {
        locked(|w| {
            let all = &mut w.connections.all;
            if at >= all.len() { all.resize_with((at + 1).next_power_of_two().max(256), AtomicPtr::default) }
            w.connections.room.store(all.len(), Ordering::Relaxed);
        });
    }
    shared(|| seen().connections.all[at].store(c, Ordering::SeqCst));
    CONNECTIONS.fetch_add(1, Ordering::SeqCst);
}

/// `Ready` comes when there is something to read or to accept.
pub fn await_connection(fd: RawFd) {
    shared(|| {
        let mut c = grip_line(fd);
        if !c.came {
            c.reads = true;
            return c.watch(fd);
        }
        let id = c.actor;
        drop(c);
        put(id, News::Ready);
    })
}

impl Connection {
    fn watch(&mut self, fd: RawFd) {
        if !std::mem::replace(&mut self.is_watched, true) { net::watch(fd, self.serial) }
    }
}

/// Whether it is worth to try. What comes from here on is news.
pub fn may_come(fd: RawFd) -> bool {
    shared(|| {
        let mut c = grip_line(fd);
        let ended = c.ended;
        std::mem::replace(&mut c.came, ended)
    })
}

fn may_be_more(fd: RawFd) {
    shared(|| grip_line(fd).came = true)
}

/// From here on, whoever comes to this port has to speak TLS.
pub fn show_papers(fd: RawFd, certificate: &str, key: &str, protocols: &'static [&'static [u8]]) -> Result<(), String> {
    let papers = tls::Papers::read(certificate, key, protocols)?;
    shared(|| grip_line(fd).papers = Some(Box::new(papers)));
    Ok(())
}

/// The next connection. If there can be no more now, that may pass.
pub fn accept(fd: RawFd, is_http: bool) -> Option<RawFd> {
    if !may_come(fd) { return None }
    let port = shared(|| line(fd));
    let is_secret = unsafe { &(*port).papers }.is_some();
    let mut left = guests::AT_ONCE;
    let next = loop {
        match net::accept(fd) {
            Ok(Some(new)) if !guests::come(new) => {
                guests::refuse(new, is_http && !is_secret);
                left -= 1;
                if left == 0 { may_be_more(fd); return None }
            }
            other => break other,
        }
    };
    if !matches!(next, Ok(None)) { may_be_more(fd) }
    if let Ok(Some(new)) = next && let Some(papers) = unsafe { &mut (*port).papers } {
        let Some(tls) = papers.greet() else {
            guests::leave(new);
            net::close(new);
            return None;
        };
        own_connection(new);
        shared(|| grip_line(new).tls = Some(Secret::new(tls)));
        hand_on(new);
    }
    next.unwrap_or_else(|_| {
        sleep(100);
        None
    })
}

/// Waits until something may have come, and says whether it was in time.
fn wait_for_more(fd: RawFd, until: Option<Instant>) -> bool {
    if is_over(until) { return false }
    let waits = shared(|| {
        will_wait(until, ("the other side of a connection to send more", ""));
        let mut c = grip_line(fd);
        if c.came { return false }
        c.pulls = true;
        c.watch(fd);
        true
    });
    if waits { pause(Pause::Wait) }
    true
}

fn early(fd: RawFd) -> &'static mut Vec<u8> {
    let c = shared(|| line(fd));
    unsafe { &mut (*c).early }
}

/// Waits for what comes next over a connection, if that is read by asking. None is the end of it.
pub fn pull(fd: RawFd, limit: i64) -> Result<Option<Vec<u8>>, String> {
    let until = moment(limit);
    loop {
        let before = std::mem::take(early(fd));
        if !before.is_empty() { return Ok(Some(before)) }
        match read_piece(fd).map_err(|e| net::reason(&e))? {
            net::Read::Some(data) if data.is_empty() => {}
            net::Read::Some(data) => return Ok(Some(data)),
            net::Read::End => {
                // Whoever asks again hears it again.
                may_be_more(fd);
                return Ok(None);
            }
            net::Read::Later => if !wait_for_more(fd, until) { return Err(format!("nothing came for {limit} ms")) },
        }
    }
}

/// Whether the other side is there and said nothing that nobody read.
pub fn is_quiet(fd: RawFd) -> bool {
    loop {
        if !early(fd).is_empty() { return false }
        match read_piece(fd) {
            Ok(net::Read::Some(data)) => *early(fd) = data,
            Ok(net::Read::Later) => return true,
            Ok(net::Read::End) | Err(_) => {
                may_be_more(fd);
                return false;
            }
        }
    }
}

pub fn push(fd: RawFd, data: &[u8]) -> Result<(), String> {
    write_all(fd, data).map_err(|e| net::reason(&e))
}

/// From here on everything is secret, if the other side proves who it is.
pub fn secure(fd: RawFd, host: &str, file: &str) -> Result<(), String> {
    let failed = |why: String| format!("no secure connection to {host}: {why}");
    if with_tls(fd, |_| ()).is_some() { return Err(failed("it is one already".into())) }
    // What came before could be from anybody.
    if !is_quiet(fd) { return Err(failed("the other side did not wait for it, or is gone".into())) }
    let tls = client::secrets(host, file).map_err(failed)?;
    shared(|| grip_line(fd).tls = Some(Secret::new(tls)));
    shake_hands(fd).map_err(failed)
}

/// Waits until a connection with TLS is secure. Any other is ready at once.
fn shake_hands(fd: RawFd) -> Result<(), String> {
    let until = moment(HANDSHAKE);
    write_sealed(fd).map_err(|e| net::reason(&e))?;
    while is_shaking(fd) {
        match read_piece(fd).map_err(|e| net::reason(&e))? {
            net::Read::Some(data) => early(fd).extend(data),
            net::Read::End => return Err("the other side went away".into()),
            net::Read::Later => if !wait_for_more(fd, until) { return Err("it took too long".into()) },
        }
    }
    // It can have said something already, and that is no news.
    if !early(fd).is_empty() { may_be_more(fd) }
    Ok(())
}

/// The same for one that came in. Who does not manage it is not worth a word.
pub fn welcome(fd: RawFd) {
    if shake_hands(fd).is_err() { hang_up() }
}

/// Whether a connection is not secure yet, but should be.
fn is_shaking(fd: RawFd) -> bool {
    with_tls(fd, |s| s.tls.is_handshaking()).unwrap_or(false)
}

/// So many ms may pass until a connection is secure.
const HANDSHAKE: i64 = 10_000;
/// And only so long when the program is about to end.
const LAST_HANDSHAKE: Duration = Duration::from_secs(2);

/// When somebody has to look at a new connection for the first time, in ms. By then it has to be secure.
pub fn first_look(fd: RawFd) -> i64 {
    if is_shaking(fd) { HANDSHAKE } else { 30_000 }
}

/// What came from a terminal, or from a bell. None if nothing did, and empty if nothing ever will.
pub fn read_keys(fd: RawFd) -> Option<Vec<u8>> {
    match read_piece(fd) {
        Ok(net::Read::Some(data)) => Some(data),
        Ok(net::Read::Later) => None,
        Ok(net::Read::End) | Err(_) => Some(vec![]),
    }
}

fn read_piece(fd: RawFd) -> std::io::Result<net::Read> {
    if !may_come(fd) { return Ok(net::Read::Later) }
    if with_tls(fd, |s| s.is_over) == Some(true) {
        may_be_more(fd);
        return Ok(net::Read::End);
    }
    let piece = net::read(fd);
    match &piece {
        Ok(net::Read::Later) => {}
        Ok(net::Read::Some(data)) if data.len() < net::PIECE => {}
        _ => may_be_more(fd),
    }
    if let Ok(net::Read::Some(data)) = &piece && let Some(plain) = with_tls(fd, |s| opened(s, data)) {
        // It may have something to say about that too.
        write_sealed(fd)?;
        if with_tls(fd, |s| s.is_over) == Some(true) { may_be_more(fd) }
        return plain.map(net::Read::Some);
    }
    piece
}

/// Works with the secrets of a connection, if it has some. Only its own actor does.
fn with_tls<T>(fd: RawFd, f: impl FnOnce(&mut Secret) -> T) -> Option<T> {
    let c = shared(|| line(fd));
    unsafe { (*c).tls.as_mut() }.map(|s| f(s))
}

/// What came in, as the other side wrote it. That can be nothing yet.
fn opened(s: &mut Secret, mut data: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind, Read};
    let tls = &mut s.tls;
    // A request that begins with `GET` or the like went to the wrong port.
    if !std::mem::replace(&mut s.has_begun, true) && matches!(tls, rustls::Connection::Server(_)) && data[0].is_ascii_uppercase() { return Err(ErrorKind::Unsupported.into()) }
    let mut plain = vec![];
    while !data.is_empty() {
        if tls.read_tls(&mut data)? == 0 { break }
        s.is_over |= tls.process_new_packets().map_err(|e| Error::new(ErrorKind::InvalidData, e))?.peer_has_closed();
        match tls.reader().read_to_end(&mut plain) {
            Err(e) if e.kind() != ErrorKind::WouldBlock => return Err(e),
            _ => {}
        }
    }
    Ok(plain)
}

/// Sends what the secrets of a connection have made ready.
fn write_sealed(fd: RawFd) -> std::io::Result<()> {
    let mut out = vec![];
    with_tls(fd, |s| while s.tls.wants_write() && s.tls.write_tls(&mut out).is_ok() {});
    if out.is_empty() { return Ok(()) }
    let c = shared(|| line(fd));
    if unsafe { (*c).many.is_none() } { return holding(out, |out| write_plain(fd, out)) }
    unsafe { (*c).unsent.extend(out) }
    Ok(())
}

/// What came in. None if there is nothing yet, and at the end the actor ends too.
pub fn read(fd: RawFd, owner: i64) -> Option<Vec<u8>> {
    let before = std::mem::take(early(fd));
    if !before.is_empty() { return Some(before) }
    loop {
        match read_piece(fd) {
            Ok(net::Read::Later) => return None,
            Ok(net::Read::Some(data)) if data.is_empty() => {}
            Ok(net::Read::Some(data)) => return Some(data),
            Ok(net::Read::End) => leave(owner, "normal".into()),
            Err(e) => leave(owner, why(e)),
        }
        turn();
    }
}

/// Why something did not work. Whoever ends right after must not have the mistake any more.
fn why(e: std::io::Error) -> String { net::reason(&e) }

/// Waits until all of it is on its way.
pub fn write(fd: RawFd, data: &[u8], owner: i64) {
    if let Err(e) = write_all(fd, data) { leave(owner, why(e)) }
}

fn write_all(fd: RawFd, mut data: &[u8]) -> std::io::Result<()> {
    while let Some(n) = with_tls(fd, |s| std::io::Write::write(&mut s.tls.writer(), data)) {
        // It takes only so much at once.
        data = &data[n?..];
        write_sealed(fd)?;
        if data.is_empty() { return Ok(()) }
    }
    write_plain(fd, data)
}

fn write_plain(fd: RawFd, mut rest: &[u8]) -> std::io::Result<()> {
    loop {
        rest = &rest[net::write(fd, rest)?..];
        if rest.is_empty() { return Ok(()) }
        wait_for_room(fd);
    }
}

/// Waits until there may be room to write.
fn wait_for_room(fd: RawFd) {
    let waits = shared(|| {
        will_wait(None, ("the other side of a connection to read", ""));
        let mut c = grip_line(fd);
        if std::mem::take(&mut c.room) { return false }
        c.writes = true;
        c.watch(fd);
        true
    });
    if waits { pause(Pause::Wait) }
}

/// From here on a connection speaks HTTP.
pub fn begin_http(fd: RawFd) {
    net::give_up_on_silence(fd);
    let mut reader = Box::new(http::Reader::new(http::SMALL_BODY));
    reader.peer = net::peer(fd);
    let id = me().id;
    shared(|| {
        let server = actor(id).unwrap().starter;
        let mut c = grip_line(fd);
        (c.http, c.server) = (Some(reader), server);
    });
}

/// So many bytes wait at a connection now. False if there is no room for them: all connections together may hold a
/// quarter of the memory, and if they hold more, whoever has more than an equal part of that has to go. Each of
/// them has a limit too, but very many could still fill everything with things that never become complete.
fn may_hold(fd: RawFd, now: usize) -> bool {
    static MOST: LazyLock<usize> = LazyLock::new(|| system::memory() / 4);
    // Only its own actor uses this, as with what it holds.
    let held = unsafe { &mut (*shared(|| line(fd))).held };
    if now == *held && now == 0 { return true }
    let all = HELD.fetch_add(now, Ordering::Relaxed) + now - *held;
    HELD.fetch_sub(std::mem::replace(held, now), Ordering::Relaxed);
    all <= *MOST || now <= *MOST / CONNECTIONS.load(Ordering::Relaxed).max(1)
}

/// Works with what is known about the requests of a connection. Only its own actor does,
/// so nobody misses it in the meantime.
fn with_http<T>(fd: RawFd, f: impl FnOnce(&mut http::Reader) -> T) -> T {
    let c = shared(|| line(fd));
    f(unsafe { (*c).http.as_mut() }.unwrap())
}

/// Who sends the requests of a connection.
pub fn http_peer(fd: RawFd) -> String {
    let c = shared(|| line(fd));
    unsafe { (*c).many.as_ref() }.map_or_else(|| with_http(fd, |r| r.peer.clone()), |s| s.peer.clone())
}

/// The next look at a port or a connection really asks the system, and does not wait for news.
pub fn look_again(fd: RawFd) {
    may_be_more(fd);
}

/// Closes something before its actor ends.
pub fn let_go_of(fd: RawFd) {
    let mine = me();
    if !mine.connections.contains(&fd) { return }
    mine.connections.retain(|c| *c != fd);
    shared(|| seen().connections.remove(fd));
    net::close(fd);
}

/// Tells the connections of the running HttpServer that it is closing, each of them once, and gives
/// how many there still are.
pub fn drain() -> i64 {
    let id = me().id;
    shared(|| {
        // Some may not have come far enough to have a connection.
        let mut left = seen().actors.all().map(|a| unsafe { &*a }).filter(|a| a.starter == id && a.name == "HttpConnection").count();
        for c in seen().connections.all.iter().filter_map(there) {
            if c.server != id { continue }
            let at: *const Connection = c;
            let mut c = Grip::new(at.cast_mut(), unsafe { &raw const (*at).grip });
            left += 1;
            if std::mem::replace(&mut c.was_told, true) { continue }
            let id = c.actor;
            drop(c);
            tell(id, "Drain/0", NOBODY);
        }
        left as i64
    })
}

/// The next answer is the last one. Gives whether that was so already.
pub fn is_last(fd: RawFd) -> bool {
    with_http(fd, |r| std::mem::replace(&mut r.is_last, true))
}

pub fn is_idle(fd: RawFd) -> bool {
    // Who is about to be secure has a request in mind.
    if is_shaking(fd) { return with_tls(fd, |s| s.since.elapsed() > LAST_HANDSHAKE).unwrap() }
    with_http(fd, |r| r.is_idle())
}

/// Ends the actor of a connection. Whoever goes away does not have to say why.
pub fn hang_up() -> ! {
    end("normal".into(), false, None)
}

/// The next request. None if it is not there yet, and at the end the actor ends too.
pub fn read_request(fd: RawFd) -> Option<http::Request> {
    let mut has_more = false;
    loop {
        let next = with_http(fd, |r| {
            let next = r.next();
            if let Ok(Some(request)) = &next { r.asked = Some((metrics::method(&request.method), Instant::now(), None)) }
            next
        });
        match next {
            Ok(Some(request)) => {
                if let Some(step) = first_step(&request) { with_http(fd, |r| if let Some(a) = &mut r.asked { a.2 = Some(step) }) }
                return Some(request);
            }
            Ok(None) => {}
            Err(http::Refusal(status, why)) => if !write_response(fd, status, &[], why.as_bytes()) { hang_up() },
        }
        if with_http(fd, |r| r.take_greeting()) && write_all(fd, b"HTTP/1.1 100 Continue\r\n\r\n").is_err() { hang_up() }
        match read_piece(fd).map_err(|e| e.kind()) {
            Ok(net::Read::Later) => {
                if may_hold(fd, with_http(fd, |r| r.held())) { return None }
                with_http(fd, |r| r.refuse());
                if !write_response(fd, 503, &[("retry-after", "10")], b"there is no room for this request now") { hang_up() }
            }
            // Something about the secrets, or a part of what cannot be read yet.
            Ok(net::Read::Some(data)) if data.is_empty() => {}
            Ok(net::Read::Some(data)) => {
                let is_other = with_tls(fd, |s| s.tls.alpn_protocol() == Some(b"h2")) == Some(true);
                with_http(fd, |r| {
                    r.is_other |= is_other;
                    r.add(&data);
                })
            }
            Err(std::io::ErrorKind::Unsupported) => {
                is_last(fd);
                let answer = with_http(fd, |r| r.answer(400, &[], b"this port speaks TLS, so the address begins with https://"));
                let _ = holding(answer, |answer| write_plain(fd, answer));
                hang_up();
            }
            Ok(net::Read::End) | Err(_) => hang_up(),
        }
        // Others have a turn too, however fast something comes that brings no request any further.
        if std::mem::replace(&mut has_more, true) { turn() }
    }
}

/// What the running actor sends from here on belongs to a request, if somebody follows that.
fn first_step(request: &http::Request) -> Option<Box<Open>> {
    let path = request.target.split('?').next().unwrap();
    let step = traces::begin_request(&request.headers, &request.method, path)?;
    me().trace = Some(Box::new(Following { context: step.context.clone(), open: None, before: None }));
    Some(Box::new(step))
}

/// Whether the body of the last request is still to come: then this is the number of that request.
pub fn upload_of(fd: RawFd, request: &http::Request) -> i64 {
    if request.has_more { with_http(fd, |r| r.count) } else { 0 }
}

/// Waits for the next piece of the body of a request. None is the end of it.
pub fn next_piece(fd: RawFd, request: i64) -> Result<Option<Vec<u8>>, String> {
    if with_http(fd, |r| r.count != request || r.is_over) { return Err(http::TOO_LATE.into()) }
    let until = clock() + SILENCE;
    loop {
        match with_http(fd, |r| r.pull()).map_err(|r| r.1.to_string())? {
            http::Pulled::Some(data) => return Ok(Some(data)),
            http::Pulled::End => return Ok(None),
            http::Pulled::Later => {}
        }
        let gone = |_| "the other side went away in the middle of the body".to_string();
        if with_http(fd, |r| r.take_greeting()) { write_all(fd, b"HTTP/1.1 100 Continue\r\n\r\n").map_err(gone)? }
        match read_piece(fd).map_err(gone)? {
            net::Read::Some(data) => with_http(fd, |r| r.add(&data)),
            net::Read::End => {
                // The next one to look has to see it too.
                may_be_more(fd);
                return Err(gone(std::io::ErrorKind::UnexpectedEof.into()));
            }
            net::Read::Later => {
                if clock() >= until { return Err(format!("nothing more of the body came for {} s", SILENCE.as_secs())) }
                let waits = shared(|| {
                    will_wait(Some(until), ("the other side of a connection to send more", ""));
                    let mut c = grip_line(fd);
                    if c.came { return false }
                    c.pulls = true;
                    c.watch(fd);
                    true
                });
                if waits { pause(Pause::Wait) }
            }
        }
    }
}

/// So long a body may stop on its way.
const SILENCE: Duration = Duration::from_secs(60);

/// Takes away the limit of time, and gives what `go_on_with_limit` needs to set it again, so waiting
/// for others does not count.
pub fn hold_limit() -> i64 {
    // What takes weeks does not need it.
    let Some((at, ms)) = me().deadline.filter(|d| d.1 < 1 << 31) else { return 0 };
    me().deadline = None;
    ((at.saturating_duration_since(clock()).as_millis() as i64).max(1)) << 32 | ms
}

pub fn go_on_with_limit(held: i64) {
    if held != 0 { me().deadline = Some((clock() + Duration::from_millis((held >> 32) as u64), held as u32 as i64)) }
}

/// The answer to a request is known.
fn answered(asked: Option<http::Asked>, status: u16) {
    let (method, start, step) = asked.unwrap_or_else(|| (metrics::method(""), Instant::now(), None));
    metrics::SERVER.add(method, status, start.elapsed());
    if let Some(step) = step { step.end_with(status) }
}

/// False if the other side is gone.
pub fn write_response(fd: RawFd, status: u16, headers: &[(&str, &str)], body: &[u8]) -> bool {
    let (bytes, is_over) = with_http(fd, |r| (r.answer(status, headers, body), r.is_over));
    let is_there = holding(bytes, |bytes| write_all(fd, bytes)).is_ok();
    answered(with_http(fd, |r| r.asked.take()), status);
    if !is_there { return false }
    // Closed at once, the answer could be lost with what was not read yet. So the other
    // side hears the end, and closes.
    if is_over { say_end(fd) }
    true
}

/// Begins an answer whose body comes in pieces, and says whether it has one. Then the next actor has
/// to `take_over` the connection.
pub fn begin_pieces(fd: RawFd, status: u16, headers: &[(&str, &str)], size: Option<u64>) -> bool {
    let (head, has_body) = with_http(fd, |r| r.begin_pieces(status, headers, size));
    answered(with_http(fd, |r| r.asked.take()), status);
    if holding(head, |head| write_all(fd, head)).is_err() { hang_up() }
    if has_body { hand_on(fd) } else if with_http(fd, |r| r.is_over) { say_end(fd) }
    has_body
}

/// From here on the running actor has nothing to do with a connection. Another one takes it over.
fn hand_on(fd: RawFd) {
    me().connections.retain(|c| *c != fd);
}

/// Sends a piece. If the other side is gone, so is `maker`, who makes them.
pub fn write_piece(fd: RawFd, data: &[u8], maker: i64) {
    let piece = with_http(fd, |r| r.piece(data));
    if holding(piece, |piece| write_all(fd, piece)).is_err() { abandon(maker) }
}

pub fn end_pieces(fd: RawFd, maker: i64) {
    let last = with_http(fd, |r| r.end_pieces());
    if write_all(fd, last).is_err() { abandon(maker) }
    if with_http(fd, |r| r.is_over) { say_end(fd) }
    cut(maker);
    hand_on(fd);
}

/// Hears whether the other side goes away. What it says is for later. False if that is too much
/// already, and then nobody listens any more.
pub fn listen_for_end(fd: RawFd, maker: i64) -> bool {
    while with_http(fd, |r| r.has_room()) {
        match read_piece(fd).map_err(drop) {
            Ok(net::Read::Later) => return true,
            Ok(net::Read::Some(data)) => with_http(fd, |r| r.add(&data)),
            Ok(net::Read::End) | Err(()) => abandon(maker),
        }
        turn();
    }
    false
}

fn abandon(maker: i64) -> ! {
    cut(maker);
    hang_up()
}

/// Ends another actor wherever it stands, and nobody is told that something went wrong. What it put
/// off still runs.
pub fn cut(who: i64) {
    if let Some(id) = shared(|| find(who)) { cut_it(id) }
}

fn cut_it(id: usize) {
    locked(|w| {
        if !awake(id) { return }
        w.ends.push_back(End { id, life: CUT, reason: String::new(), failed: false, at: Spot::default(), trace: None });
        ENDS.store(true, Ordering::SeqCst);
    })
}

// ---- HTTP/2, where many requests share a connection. Its actor never waits for the other side: what that
// does not take yet stays in `unsent`.

/// Whether a connection goes on with HTTP/2. Then the next actor has to `begin_many`.
pub fn is_many(fd: RawFd) -> bool {
    let is_other = with_http(fd, |r| r.is_other);
    if is_other { hand_on(fd) }
    is_other
}

/// The running actor takes over a connection that does.
pub fn begin_many(fd: RawFd) {
    let (came, peer) = with_http(fd, |r| (r.take_rest(), std::mem::take(&mut r.peer)));
    let mut session = Box::new(http2::Session::new(http::SMALL_BODY, peer));
    session.add(&came);
    take_over(fd);
    shared(|| {
        let mut c = grip_line(fd);
        (c.http, c.many) = (None, Some(session));
    });
}

fn with_many<T>(fd: RawFd, f: impl FnOnce(&mut http2::Session) -> T) -> T {
    let c = shared(|| line(fd));
    f(unsafe { (*c).many.as_mut() }.unwrap())
}

fn unsent(fd: RawFd) -> &'static mut Vec<u8> {
    let c = shared(|| line(fd));
    unsafe { &mut (*c).unsent }
}

/// Takes what came in, but only once, so nobody can keep this actor from everything else.
pub fn hear_many(fd: RawFd) {
    // Whoever does not read the answers cannot ask for more of them.
    if is_full(fd) { return }
    match read_piece(fd) {
        Ok(net::Read::Later) => {}
        Ok(net::Read::Some(data)) => with_many(fd, |s| s.add(&data)),
        Ok(net::Read::End) | Err(_) => with_many(fd, |s| s.hang_up()),
    }
}

/// Whether too much waits for the other side, sealed or not.
fn is_full(fd: RawFd) -> bool { unsent(fd).len() + with_many(fd, |s| s.ready_to_go()) > http2::OUT }

/// `Ready` comes when there is more. If it has to wait for room, it comes with that.
pub fn await_many(fd: RawFd) {
    if !is_full(fd) && !with_many(fd, |s| s.is_gone) { await_connection(fd) }
}

/// The next request, and the number of its stream.
pub fn next_of_many(fd: RawFd) -> Option<(i64, http::Request)> {
    for status in with_many(fd, |s| std::mem::take(&mut s.refused)) { answered(None, status) }
    let (stream, request) = with_many(fd, |s| s.next())?;
    me().trace = None;
    let asked = (metrics::method(&request.method), Instant::now(), first_step(&request));
    with_many(fd, |s| s.asks(stream, asked));
    Some((stream as i64, request))
}

/// An actor works on a request. `makes` is said of a stream that hands on a body in pieces.
pub fn works_on(fd: RawFd, stream: i64, actor: i64, makes: bool) {
    if let Who::Id(id) = who(actor) { with_many(fd, |s| s.works_on(stream as u32, id, makes)) }
}

/// And now it is gone. If that was before the answer, there is one now, with this status.
pub fn ended_one(fd: RawFd, actor: i64, status: u16) {
    let Who::Id(id) = who(actor) else { return };
    if let Some(stream) = with_many(fd, |s| s.ended(id)) { write_one(fd, stream.into(), status, &[], http::phrase(status).as_bytes()) }
}

pub fn write_one(fd: RawFd, stream: i64, status: u16, headers: &[(&str, &str)], body: &[u8]) {
    let asked = with_many(fd, |s| {
        s.answer(stream as u32, status, headers, body);
        s.asked(stream as u32)
    });
    answered(asked, status);
}

/// Begins an answer whose body comes in pieces, and says whether it has one.
pub fn begin_one(fd: RawFd, stream: i64, status: u16, headers: &[(&str, &str)], size: Option<u64>) -> bool {
    let (has_body, asked) = with_many(fd, |s| {
        let asked = s.asked(stream as u32);
        (s.begin_pieces(stream as u32, status, headers, size), asked)
    });
    answered(asked, status);
    has_body
}

/// `maker` makes that body, and has to stop when nobody wants it any more.
pub fn has_maker(fd: RawFd, stream: i64, maker: i64) {
    if let Who::Id(id) = who(maker) { with_many(fd, |s| s.has_maker(stream as u32, id)) }
}

pub fn write_part(fd: RawFd, stream: i64, data: &[u8]) {
    with_many(fd, |s| s.piece(stream as u32, data));
}

pub fn end_one(fd: RawFd, stream: i64) {
    with_many(fd, |s| s.end_pieces(stream as u32));
}

/// Whether more of a body can come. None is later, and false is never.
pub fn has_room(fd: RawFd, stream: i64) -> Option<bool> {
    with_many(fd, |s| s.has_room(stream as u32))
}

/// The next piece of the body of a request, if it is here. The end of it is an empty one inside.
pub fn part_of(fd: RawFd, stream: i64) -> Option<Result<Option<Vec<u8>>, String>> {
    match with_many(fd, |s| s.pull(stream as u32)) {
        Ok(http::Pulled::Later) => None,
        Ok(http::Pulled::Some(data)) => Some(Ok(Some(data))),
        Ok(http::Pulled::End) => Some(Ok(None)),
        Err(why) => Some(Err(why.into())),
    }
}

/// Sends as much as the other side takes now.
pub fn flush_many(fd: RawFd) {
    // Whatever comes next has something to add, and ends here too.
    if !grip_me().mailbox.is_empty() || with_many(fd, |s| s.is_gone) { return }
    let was_full = is_full(fd);
    let unsent = unsent(fd);
    loop {
        if unsent.is_empty() {
            *unsent = sealed(fd, with_many(fd, |s| s.take_out()));
            if unsent.is_empty() { break }
        }
        match net::write(fd, unsent) {
            Ok(0) => {}
            Ok(n) => {
                unsent.drain(..n);
                let c = shared(|| line(fd));
                unsafe { (*c).moves = true };
            }
            Err(_) => return with_many(fd, |s| s.hang_up()),
        }
        let waits = !unsent.is_empty() && shared(|| {
            let mut c = grip_line(fd);
            if std::mem::take(&mut c.room) { return false }
            c.sends = true;
            c.watch(fd);
            true
        });
        if waits { return }
    }
    if with_many(fd, |s| s.is_over && !std::mem::replace(&mut s.is_closed, true)) {
        with_tls(fd, |s| s.tls.send_close_notify());
        let _ = write_sealed(fd);
        let _ = net::write(fd, &std::mem::take(unsent));
        net::say_end(fd);
    }
    // Nothing was read, or no request began, while too much was waiting here.
    if was_full { await_many(fd) }
    if with_many(fd, |s| s.has_next()) { put(me().id, News::Ready) }
}

/// What goes over the line for this.
fn sealed(fd: RawFd, data: Vec<u8>) -> Vec<u8> {
    let secret = with_tls(fd, |s| {
        let (mut out, mut rest) = (Vec::with_capacity(data.len() + 512), &data[..]);
        while let Ok(n @ 1..) = s.tls.writer().write(rest) {
            rest = &rest[n..];
            while s.tls.wants_write() && s.tls.write_tls(&mut out).is_ok() {}
        }
        out
    });
    secret.unwrap_or(data)
}

/// The last thing after every message: what nobody wants any more ends, and so does this actor, once the
/// other side is gone and nobody works for it.
pub fn rest_of_many(fd: RawFd) {
    if !may_hold(fd, with_many(fd, |s| s.held())) {
        with_many(fd, |s| s.give_up());
        flush_many(fd);
    }
    for id in with_many(fd, |s| std::mem::take(&mut s.unwanted)) { cut_it(id) }
    if with_many(fd, |s| s.is_gone && !s.is_busy()) { hang_up() }
}

pub fn drain_many(fd: RawFd) {
    let makers = with_many(fd, |s| {
        s.drain();
        s.makers()
    });
    shared(|| makers.iter().for_each(|id| { tell(*id, "Drain/0", NOBODY); }));
}

pub fn look_at_many(fd: RawFd) {
    let c = shared(|| line(fd));
    let moves = unsafe { std::mem::take(&mut (*c).moves) };
    let is_stuck = !moves && !unsent(fd).is_empty();
    with_many(fd, |s| s.look(is_stuck));
}

pub fn is_stale(fd: RawFd) -> bool {
    if is_shaking(fd) { return true }
    with_http(fd, |r| r.is_stale())
}

/// Makes a connection a WebSocket, if the last request asked for that. If not, this is
/// the answer to it. Whoever takes it from here has to `take_over`.
pub fn upgrade(fd: RawFd, headers: &[(&str, &str)]) -> bool {
    let Some((hello, came)) = with_http(fd, |r| r.upgrade(headers)) else {
        let more = [("upgrade", "websocket"), ("sec-websocket-version", "13")];
        if !write_response(fd, 426, &more, b"this address speaks WebSocket") { hang_up() }
        return false;
    };
    answered(with_http(fd, |r| r.asked.take()), 101);
    let reader = Box::new(websocket::Reader::new(came, websocket::MOST, false));
    hold(reader);
    if holding(hello, |hello| write_all(fd, hello)).is_err() { hang_up() }
    let reader = let_loose();
    shared(|| {
        let mut c = grip_line(fd);
        (c.http, c.socket) = (None, Some(reader));
    });
    hand_on(fd);
    true
}

pub fn take_over(fd: RawFd) {
    let mine = me();
    mine.connections.push(fd);
    shared(|| {
        let mut c = grip_line(fd);
        // The one before may not have heard it any more. And what it wanted to hear is not for this one.
        (c.actor, c.was_told, c.reads, c.sends) = (mine.id, false, false, false);
    });
}

fn with_socket<T>(fd: RawFd, f: impl FnOnce(&mut websocket::Reader) -> T) -> T {
    let c = shared(|| line(fd));
    f(unsafe { (*c).socket.as_mut() }.unwrap())
}

/// The next text of a WebSocket. None if it is not there yet, and at the end the actor
/// ends too.
pub fn read_socket(fd: RawFd, owner: i64) -> Option<String> {
    use websocket::News::*;
    let send = |data| if let Err(e) = write_frame(fd, data) { leave(owner, why(e)) };
    let mut has_more = false;
    loop {
        match with_socket(fd, |r| r.next()) {
            Some(Text(text)) => return Some(text),
            Some(Reply(data)) => {
                if let Err(e) = holding(data, |data| write_all(fd, data)) { leave(owner, why(e)) }
                continue;
            }
            Some(Goodbye(data)) => {
                send(data);
                leave(owner, "normal".into())
            }
            // Closed at once, this could be lost with what was not read yet.
            Some(Mistake(data)) => {
                send(data);
                say_end(fd);
            }
            None => {}
        }
        match read_piece(fd) {
            Ok(net::Read::Later) => {
                if may_hold(fd, with_socket(fd, |r| r.held())) { return None }
                send(with_socket(fd, |r| r.give_up()));
                say_end(fd);
            }
            Ok(net::Read::Some(data)) => with_socket(fd, |r| r.add(&data)),
            Ok(net::Read::End) => leave(owner, "normal".into()),
            Err(e) => leave(owner, why(e)),
        }
        // Something small can come in any number, and others have a turn too.
        if std::mem::replace(&mut has_more, true) { turn() }
    }
}

fn write_frame(fd: RawFd, frame: Vec<u8>) -> std::io::Result<()> {
    let frame = if with_socket(fd, |r| r.is_client) { websocket::masked(&frame) } else { frame };
    holding(frame, |frame| write_all(fd, frame))
}

/// Says that nothing more will be sent.
pub fn say_end(fd: RawFd) {
    with_tls(fd, |s| s.tls.send_close_notify());
    let _ = write_sealed(fd);
    net::say_end(fd);
}

/// Sends something over a WebSocket. After the last word nothing goes out any more.
pub fn write_socket(fd: RawFd, data: Vec<u8>, owner: i64, is_last: bool) {
    if with_socket(fd, |r| {
        let was_over = r.is_over;
        r.is_over |= is_last;
        was_over
    }) { return }
    if let Err(e) = write_frame(fd, data) { leave(owner, why(e)) }
    if is_last { say_end(fd) }
}

/// Whether this side is done, and only waits for the other one.
pub fn is_done(fd: RawFd) -> bool {
    with_socket(fd, |r| r.is_over)
}

/// The receiver of the next message says when it is done with it.
pub fn with_receipt() {
    me().receipt = true;
}

/// Makes sure that an actor which was started for a connection hears about its end, if
/// it can.
pub fn tell_end(owner: i64) {
    let now = me().id;
    shared(|| {
        let Some(id) = find(owner) else { return };
        let Some(a) = actor(id).filter(|a| a.starter == now) else { return };
        let Job::Server(spec) = a.mine.job else { return };
        let hears = program().specs[spec].handlers.iter().any(|h| h.name == "Down");
        let mut boss = grip_me();
        if hears && boss.watchers.iter().all(|w| w.0 != id) { add_watcher(&mut boss, id, Who::Id(now)) }
    })
}

/// Ends the actor of a connection. What it started for that ends too, after its last
/// message, unless it watches.
pub fn leave(owner: i64, reason: String) -> ! {
    let now = me().id;
    shared(|| {
        let Some(id) = find(owner) else { return };
        if actor(id).is_none_or(|a| a.starter != now) || grip_me().watchers.iter().any(|(who, _)| *who == id) { return }
        put(id, News::Stop);
    });
    end(reason, false, None)
}

pub fn print(line: &str) {
    if IS_OVER.load(Ordering::SeqCst) { return }
    let mut out = open(&OUT);
    out.extend(line.as_bytes());
    out.push(b'\n');
    HAS_OUT.store(true, Ordering::Relaxed);
    if out.len() > 8192 { flush_all(&mut out) }
}

/// Writes a text without ending the line, so it has to be seen at once.
pub fn write_out(text: &str) {
    if IS_OVER.load(Ordering::SeqCst) { return }
    let mut out = open(&OUT);
    out.extend(text.as_bytes());
    flush_all(&mut out);
}

/// Writes a line for errors, after everything that was printed before it.
pub fn print_error(line: &str) {
    if IS_OVER.load(Ordering::SeqCst) { return }
    let mut out = open(&OUT);
    flush_all(&mut out);
    // As with the output, nobody may be there to read it.
    std::io::stderr().write_all(format!("{line}\n").as_bytes()).ok();
}

/// For whoever has nothing better to do.
pub fn flush() {
    if HAS_OUT.load(Ordering::Relaxed) { flush_all(&mut open(&OUT)) }
}

fn flush_all(out: &mut Vec<u8>) {
    HAS_OUT.store(false, Ordering::Relaxed);
    if out.is_empty() { return }
    std::io::stdout().write_all(out).ok();
    std::io::stdout().flush().ok();
    out.clear();
}

/// Ends the program. The first who does so decides how.
pub fn exit(code: i32) -> ! {
    if shared(|| seen().is_test) { crash("a test cannot end the program") }
    locked(|w| if w.over.is_none() { w.is_over_with(code, String::new()) });
    loop { pause(Pause::Wait) }
}

// ---- when somebody asks the program to end

const SHUTDOWN: &str = "Shutdown/0";

/// So many actors are not done yet with what they do at the end.
static LEFT: Mutex<usize> = Mutex::new(0);
static ONE_LESS: Condvar = Condvar::new();

fn one_less() {
    let mut left = open(&LEFT);
    *left = left.saturating_sub(1);
    ONE_LESS.notify_all();
}

/// All actors that want to hear it, the last that started first, with those of a kind together.
fn who_hears_the_end() -> Vec<Vec<usize>> {
    let mut all: Vec<(usize, usize)> = locked(|w| {
        w.actors.iter().filter(|a| !a.dormant && !a.is_gone).filter_map(|a| match a.mine.job {
            Job::Server(spec) if program().specs[spec].handlers.iter().any(|h| h.name == SHUTDOWN) => Some((a.mine.id, spec)),
            _ => None,
        }).collect()
    });
    all.sort_by_key(|a| Reverse(a.0));
    all.chunk_by(|a, b| a.1 == b.1).map(|some| some.iter().map(|a| a.0).collect()).collect()
}

/// Lets actors finish what they are at, and then the program is over. Runs in a thread of its own.
/// Gives false if there is nobody to wait for, and then nothing has happened.
fn end_well(patience: Duration) -> bool {
    let until = Instant::now() + patience;
    let all = who_hears_the_end();
    if all.is_empty() { return false }
    for some in all {
        let name = locked(|_| actor(some[0]).map_or("", |a| a.name));
        *open(&LEFT) = some.len();
        for id in some {
            if !locked(|_| tell(id, SHUTDOWN, ENDING)) { one_less() }
        }
        ring();
        let time = until.saturating_duration_since(Instant::now());
        let (left, _) = ONE_LESS.wait_timeout_while(open(&LEFT), time, |n| *n > 0).unwrap_or_else(|e| e.into_inner());
        if *left > 0 {
            drop(left);
            log::crash(&format!("[{name} was not done {} ms after the program was asked to end. Stopped]", patience.as_millis()), "", vec![], None);
            over(1);
            return true;
        }
    }
    over(0);
    true
}

fn over(code: i32) {
    let _held = lock();
    if world().over.is_none() { world().is_over_with(code, String::new()) }
    OVER.notify_all();
}

/// What the thread is called that hears signals.
pub const LISTENER: &str = "eciton-signals";

/// Somebody presses Ctrl-C, or the system wants the program to end. If an actor has `on Shutdown`,
/// it hears that first. A second time ends the program at once, and so does the first if nobody
/// cares.
fn heed_signals() {
    static BELL: AtomicI32 = AtomicI32::new(-1);
    static CAME: AtomicI32 = AtomicI32::new(0);
    static ASKED: AtomicBool = AtomicBool::new(false);
    // Only does what is allowed in the middle of anything.
    extern "C" fn came(signal: libc::c_int) {
        unsafe {
            let errno = *libc::__errno_location();
            if signal == libc::SIGUSR1 { ASKED.store(true, Ordering::SeqCst) }
            else if CAME.swap(signal, Ordering::SeqCst) != 0 {
                terminal::give_back();
                libc::signal(signal, libc::SIG_DFL);
                libc::raise(signal);
            }
            let one = 1u64;
            libc::write(BELL.load(Ordering::SeqCst), (&raw const one).cast(), 8);
            *libc::__errno_location() = errno;
        }
    }
    let bell = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC) };
    if bell < 0 { return }
    BELL.store(bell, Ordering::SeqCst);
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGUSR1] {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut action);
            // Whoever started the program may not want it to hear this.
            if action.sa_sigaction == libc::SIG_IGN { continue }
            action.sa_sigaction = came as *const () as usize;
            action.sa_flags = libc::SA_RESTART;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
    // `eciton top` knows by this name that it may ask.
    let _ = std::thread::Builder::new().name(LISTENER.into()).spawn(move || {
        while CAME.load(Ordering::SeqCst) == 0 || CAME.load(Ordering::SeqCst) == libc::SIGINT && interrupt() && { CAME.store(0, Ordering::SeqCst); true } {
            let mut n = 0u64;
            unsafe { libc::read(bell, (&raw mut n).cast(), 8) };
            if ASKED.swap(false, Ordering::SeqCst) { metrics::answer() }
        }
        let patience = system::env("ECITON_SHUTDOWN_TIMEOUT").and_then(|t| t.parse().ok()).unwrap_or(9000);
        if end_well(Duration::from_millis(patience)) { return }
        flush();
        profile::report();
        let signal = CAME.load(Ordering::SeqCst);
        far::leave();
        processes::end_all();
        folders::forget_all();
        terminal::give_back();
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
    });
}

fn globals() -> &'static [AtomicI64] {
    // There are never fewer than before.
    let count = GLOBAL_COUNT.load(Ordering::Acquire);
    if count == 0 { return &[] }
    unsafe { std::slice::from_raw_parts(GLOBALS.load(Ordering::Acquire), count) }
}

fn set_globals(all: impl Iterator<Item = i64>) {
    let all: &'static mut [AtomicI64] = Box::leak(all.map(AtomicI64::new).collect());
    GLOBALS.store(all.as_mut_ptr(), Ordering::Release);
    GLOBAL_COUNT.store(all.len(), Ordering::Release);
}

pub fn global(i: usize) -> i64 {
    globals()[i].load(Ordering::Acquire)
}

/// Keeps a constant. Takes the value.
pub fn set_global(i: usize, v: i64) {
    let t = program().globals[i];
    let kept = locked(|w| with_heap(&mut w.lasting, || values::copy_forever(v, t)));
    globals()[i].store(kept, Ordering::Release);
    if ty(t).counted { release(v) }
}

// ---- what somebody types, line by line

/// It is `eciton repl` that runs. Then main has one life after the other.
static TALKS: AtomicBool = AtomicBool::new(false);

fn talks() -> bool {
    TALKS.load(Ordering::Relaxed)
}

/// One thing to do, and what to show then: a constant, its type, and what stands before and behind it.
pub struct Line {
    pub run: Entry,
    pub shows: Vec<(String, usize, usize, String)>,
}

pub type Give = Box<dyn FnOnce(Option<Line>) + Send>;

/// Hands over the next one, or none at the end. It hears whether the one before went well.
static NEXT: Mutex<Option<Box<dyn Fn(bool, Give) + Send>>> = Mutex::new(None);
const TYPING: &str = "somebody to type a line";

/// Main, for `eciton repl`. It keeps what belongs to an actor, like open files, until something crashes.
pub fn talk(next: Box<dyn Fn(bool, Give) + Send>) -> Entry {
    extern "C" fn lines(c: *mut Ctx, _: *const i64) -> i64 {
        let mut is_done = false;
        loop {
            flush();
            let Some(line) = handed_in(TYPING, |give| open(&NEXT).as_ref().unwrap()(is_done, give)) else { exit(0) };
            (line.run)(c, std::ptr::null());
            for (before, at, t, behind) in line.shows {
                let mut out = before;
                values::inspect(global(at), t, out.chars().count(), 0, &mut out);
                print(&match out.char_indices().nth(MOST_SHOWN) {
                    Some((end, _)) => format!("{}... and {} more characters{behind}", &out[..end], out[end..].chars().count()),
                    None => out + &behind,
                });
            }
            is_done = true;
        }
    }
    TALKS.store(true, Ordering::Relaxed);
    *open(&NEXT) = Some(next);
    lines
}

/// In characters.
const MOST_SHOWN: usize = 2000;

/// Stops what main is at, if it is at something.
fn interrupt() -> bool {
    if !talks() { return false }
    let is_busy = locked(|w| {
        let Some(a) = actor(0).filter(|a| a.waits.is_none_or(|w| w.0 != TYPING)) else { return false };
        w.ends.push_back(End { id: 0, life: a.lives, reason: "interrupted".into(), failed: true, at: Spot::default(), trace: None });
        ENDS.store(true, Ordering::SeqCst);
        true
    });
    ring();
    is_busy
}

// ---- the program as a whole

/// Runs main, or a test, and gives the exit code and what went wrong.
pub fn run(main: Entry, is_test: bool, threads: usize) -> (i32, String) {
    static COUNT: AtomicI64 = AtomicI64::new(0);
    let p = program();
    set_globals(p.globals.iter().map(|_| 0));
    profile::prepare(threads.max(1));
    let mut held = lock();
    unsafe {
        DESKS = (0..threads.max(1)).map(|_| Desk::new()).collect();
        WORLD = Box::into_raw(Box::new(World {
            number: COUNT.fetch_add(1, Ordering::Relaxed) as u64, actors: Table::new(), names: p.registries.iter().map(|_| HashMap::new()).collect(),
            lasting: Heap::new(), fetching: 0, outside: 0, idle_since: None, connections: Lines { all: vec![], room: AtomicUsize::new(0) }, ends: VecDeque::new(), looked: (Instant::now(), 0), given_back: 0, is_test, over: None,
        }))
    }
    *open(&TIMERS) = Timers { all: BTreeMap::new(), count: 0 };
    far::forget_names();
    topics::forget();
    guests::forget();
    processes::forget();
    DUE.store(u64::MAX, Ordering::SeqCst);
    CLOCK.store(0, Ordering::SeqCst);
    open(&SLEEPERS).clear();
    for n in [&NAPPING, &ASLEEP, &CONNECTIONS, &HELD] { n.store(0, Ordering::SeqCst) }
    for b in [&ENDS, &IS_OVER, &WATCHED, &RUNG] { b.store(false, Ordering::SeqCst) }
    let w = world();
    let id = w.insert("main", None, Job::Main(main), Parcel { words: [].into(), _heap: None }, None, Restart::Never);
    w.start(id);
    share_arenas(threads);
    let workers: Vec<_> = (0..threads.max(1)).map(|i| std::thread::Builder::new().stack_size(c::STACK).spawn(move || work(i)).expect("a thread")).collect();
    if !is_test { heed_signals() }
    while w.over.is_none() { held.wait_for(&OVER) }
    // Somebody may be writing the last lines right now, and has to be done first.
    flush_all(&mut open(&OUT));
    let over = w.over.clone().unwrap();
    // After main the whole program ends, whatever the others are at.
    drop(held);
    if is_test {
        for t in workers { t.join().ok(); }
    }
    if !is_test { far::leave() }
    database::close_all();
    processes::end_all();
    folders::forget_all();
    // Why the program ends is written after this, and has to stay on the screen.
    terminal::give_back();
    if !is_test { return over }
    let _held = lock();
    let mut w = unsafe { Box::from_raw(std::mem::replace(&mut *(&raw mut WORLD), std::ptr::null_mut())) };
    for a in w.actors.iter() { cut_off(a) }
    over
}

// ---- turns

/// Whether somebody else should run now.
fn is_wanted() -> bool {
    let d = desk().unwrap();
    if d.queued.load(Ordering::Relaxed) + d.heard.load(Ordering::Relaxed) > 0 || ENDS.load(Ordering::Relaxed) || IS_OVER.load(Ordering::Relaxed) { return true }
    let real = Instant::now();
    let now = time_of(real);
    let has_more = HAS_OUT.load(Ordering::Relaxed) || CONNECTIONS.load(Ordering::Relaxed) > 0 && !WATCHED.load(Ordering::Relaxed);
    DUE.load(Ordering::Relaxed) <= time_of(on_clock(real)) || has_more && now.saturating_sub(d.own.calm.load(Ordering::Relaxed)) > SLICE
}

fn queue_up(id: usize, a: &mut Actor) {
    // Whoever is not at a desk only comes by now and then, and rings.
    if !std::mem::replace(&mut a.is_ready, true) { desk().unwrap_or(&desks()[0]).push(id) }
}

/// Looks at an actor then, and not at another time that it wanted before.
fn look_at(id: usize, a: &mut Actor, at: Instant) {
    let old = a.alarm.replace(at);
    let mut timers = open(&TIMERS);
    if let Some(old) = old { timers.all.remove(&(old, Alarm::Look(id))); }
    timers.all.insert((at, Alarm::Look(id)), None);
    DUE.fetch_min(time_of(at), Ordering::SeqCst);
}

fn forget_alarm(id: usize, a: &mut Actor) {
    if let Some(at) = a.alarm.take() { open(&TIMERS).all.remove(&(at, Alarm::Look(id))); }
}

fn send_at(at: Instant, to: Who, message: Message, life: u64) {
    let mut timers = open(&TIMERS);
    timers.count += 1;
    let number = Alarm::Send(timers.count);
    timers.all.insert((at, number), Some(Box::new((to, message, life))));
    DUE.fetch_min(time_of(at), Ordering::SeqCst);
}

/// Says what the running actor is going to wait for. Whatever wakes it from here on counts,
/// also before it is asleep. So this comes before it looks for the last time.
fn will_wait(until: Option<Instant>, what: Wait) {
    let id = me().id;
    will_wait_it(id, &mut grip_me(), until, what);
}

fn will_wait_it(id: usize, a: &mut Actor, until: Option<Instant>, what: Wait) {
    let until = until.into_iter().chain(me().deadline.map(|d| d.0)).min();
    a.woken = false;
    a.waits = Some(what);
    a.until = until;
    if let Some(at) = until && a.alarm.is_none_or(|old| old > at) { look_at(id, a, at) }
}

/// Gives whether it waited.
fn wake(id: usize) -> bool {
    grip(id).is_some_and(|mut a| wake_it(id, &mut a))
}

fn wake_it(id: usize, a: &mut Actor) -> bool {
    a.woken = true;
    let waited = a.waits.is_some();
    if std::mem::take(&mut a.asleep) {
        a.waits = None;
        queue_up(id, a);
    }
    waited
}

/// For a signal in the middle of anything: the kind of the running actor, and where it called the runtime.
pub fn what_runs() -> Option<(usize, Top, *const Link)> {
    let mine = my_part();
    if mine.is_null() { return None }
    unsafe { Some((sort_of((*mine).job), (*mine).ctx.top, (*mine).ctx.link)) }
}

/// The same as `thread`, for those that have none.
pub fn thread_number() -> usize { NUMBER.get() }

/// How a kind of actors is called.
pub fn kind_named(sort: usize) -> String {
    OTHERS.get(sort).map_or_else(|| program().specs[sort - OTHERS.len()].name.clone(), |n| n.to_string())
}

/// The number of this thread among those that run actors.
pub fn thread() -> usize {
    if desk().is_some() { my_number() } else { 0 }
}

#[inline(never)]
fn my_number() -> usize {
    NUMBER.get()
}

/// Something is in the mailbox. One that waits for an answer is not disturbed.
fn tell_it(id: usize, a: &mut Actor) {
    if !a.asleep || a.waits.is_some_and(|w| w.0 == WORK || w.0 == NEWS) { wake_it(id, a); }
}

/// Whoever is gone does not hear it.
fn put(id: usize, news: News) {
    if far::is_far(id) { return if let News::Down { who, reason, .. } = news { far::down(id, &who, &reason) } }
    let Some(mut a) = grip(id) else { return };
    a.mailbox.push_back(news);
    tell_it(id, &mut a);
}

/// Sends an actor a message without values that it may know, and says whether it does.
fn tell(id: usize, name: &str, call: u64) -> bool {
    let Some(mut a) = grip(id) else { return false };
    let Job::Server(spec) = a.mine.job else { return false };
    let Some(tag) = program().specs[spec].handlers.iter().position(|h| h.name == name) else { return false };
    a.mailbox.push_back(News::Message(Message { spec: spec as u32, tag: tag as u32, args: Parcel { words: [].into(), _heap: None }, caller: Some((usize::MAX, call)), trace: None }));
    tell_it(id, &mut a);
    true
}

/// Gives whether somebody still waited for it.
fn answer((id, call): (usize, u64), reply: Reply) -> bool {
    if call == ENDING { one_less(); return true }
    if far::is_far(id) { return far::answer_far((id, call), reply) }
    let Some(mut a) = grip(id) else { return false };
    if call == RECEIPT {
        a.mailbox.push_back(News::Ready);
        tell_it(id, &mut a);
        return true;
    }
    if a.calls != call { return false }
    a.calls += 1; // only the first answer counts
    a.reply = Some(reply);
    wake_it(id, &mut a);
    true
}

/// What is begun gets done first: news waits until nothing else is ready, and then one after
/// the other gets heard. So an actor with many connections works on few at a time, whose memory
/// is at hand. But nobody who computes for long keeps news away.
fn look_at_news(d: &Desk, now: u64) {
    let is_calm = d.queued.load(Ordering::Relaxed) == 0;
    if !is_calm && now.saturating_sub(d.own.calm.load(Ordering::Relaxed)) <= SLICE { return }
    d.own.calm.store(now, Ordering::Relaxed);
    // What was printed should not wait for long either.
    if !is_calm { flush() }
    if !is_calm { ask_for_news(d) }
    while !is_calm || d.queued.load(Ordering::Relaxed) == 0 {
        let Some(n) = d.next_news() else { return };
        // It may be closed by now.
        let Some(c) = seen().connections.get(n.fd).filter(|c| unsafe { (**c).serial } == n.serial) else { continue };
        let mut c = Grip::new(c, unsafe { &raw const (*c).grip });
        c.came |= n.came;
        c.ended |= n.ended;
        c.room |= n.room;
        let (reads, writes, sends, pulls, id) = (c.reads && c.came, c.writes && c.room, c.sends && c.room, c.pulls && c.came, c.actor);
        c.reads &= !reads;
        c.writes &= !writes;
        c.sends &= !sends;
        c.pulls &= !pulls;
        drop(c);
        if reads || sends { put(id, News::Ready) }
        if writes || pulls { wake(id); }
    }
}

/// Looks whether something happened to connections, if nobody else waits for that.
fn ask_for_news(d: &Desk) {
    if CONNECTIONS.load(Ordering::Relaxed) == 0 || WATCHED.load(Ordering::Relaxed) { return }
    let mut news = vec![];
    net::wait(Some(Duration::ZERO), |n| news.push(n));
    if !news.is_empty() { d.add_news(news) }
}

/// Whoever hands out what is due. Two at once could bring two messages to one actor the wrong way round.
static HANDS_OUT: Mutex<()> = Mutex::new(());

fn look_at_timers(now: Instant) {
    if DUE.load(Ordering::Relaxed) > time_of(now) { return }
    // The other one goes on with it, and nobody sleeps before all is done, see `rest`.
    let Ok(_mine) = HANDS_OUT.try_lock() else { return };
    while DUE.load(Ordering::Relaxed) <= time_of(now) {
        let mut timers = open(&TIMERS);
        let due = timers.all.first_entry().filter(|t| t.key().0 <= now).map(|t| t.remove_entry());
        DUE.store(timers.all.first_key_value().map_or(u64::MAX, |(due, _)| time_of(due.0)), Ordering::SeqCst);
        drop(timers);
        match due {
            None => return,
            Some(((at, Alarm::Look(id)), _)) => {
                let Some(mut a) = grip(id) else { continue };
                // In the meantime it can have asked for another time.
                if a.alarm != Some(at) { continue }
                a.alarm = None;
                if a.waits.is_none() { continue }
                match a.until {
                    Some(at) if at <= now => { wake_it(id, &mut a); }
                    // It waits for something else by now, and longer.
                    Some(at) => look_at(id, &mut a, at),
                    None => {}
                }
            }
            Some((_, message)) => {
                let (to, m, life) = *message.unwrap();
                let Some(id) = find_who(&to) else { continue };
                if far::is_far(id) { far::cast_now(id, &m); continue }
                let Some(mut a) = grip(id) else { continue };
                if !is_one_of(kind_of(a.mine.job), m.spec as usize) { continue }
                if life != 0 && life != a.lives { continue }
                // Also if it is full, as it takes no more memory there than here. Whoever waited would come behind those
                // that were sent later.
                a.mailbox.push_back(if life == 0 { News::Message(m) } else { News::Own(m) });
                tell_it(id, &mut a);
            }
        }
    }
}

/// Somebody without work should look for some.
fn ring() {
    // Whoever is about to sleep looks once more.
    if NAPPING.load(Ordering::SeqCst) > 0 { return }
    if ASLEEP.load(Ordering::SeqCst) > 0 && let Some(i) = open(&SLEEPERS).pop() {
        ASLEEP.fetch_sub(1, Ordering::SeqCst);
        return desks()[i].call();
    }
    if WATCHED.load(Ordering::SeqCst) && !RUNG.swap(true, Ordering::SeqCst) { net::ring() }
}

impl Desk {
    fn call(&self) {
        self.is_called.store(true, Ordering::SeqCst);
        if let Some(t) = &*open(&self.thread) { t.unpark() }
    }

    /// Takes about half of what waits at another desk, if that is worth it.
    fn help(&self, own: usize) -> bool {
        let all = desks();
        let now = time_of(Instant::now());
        for i in 1..all.len() {
            let other = &all[(own + i) % all.len()];
            let (some, heard) = other.too_much(now);
            if some + heard == 0 { continue }
            // What is on its way must not look like nothing to whoever is alone with the world.
            let _share = share();
            if some > 0 {
                let mut from = open(&other.ready);
                let n = some.min(from.len());
                let taken: Vec<usize> = from.drain(..n).collect();
                other.queued.store(from.len(), Ordering::Release);
                drop(from);
                let mut to = open(&self.ready);
                to.extend(&taken);
                self.queued.store(to.len(), Ordering::Release);
                if n > 0 { return true }
            }
            if heard > 0 {
                let mut from = open(&other.news);
                let n = heard.min(from.len());
                let taken: Vec<net::News> = from.drain(..n).collect();
                other.heard.store(from.len(), Ordering::Release);
                drop(from);
                self.add_news(taken);
                if n > 0 { return true }
            }
        }
        false
    }
}

/// What every thread does: it runs an actor that is ready, for one turn, and again.
fn work(number: usize) {
    NUMBER.set(number);
    profile::watch_me();
    let d = &desks()[number];
    *open(&d.thread) = Some(std::thread::current());
    let mut stacks = Stacks::new();
    let mut has_waited = false;
    let mut began: Option<(u64, usize)> = None;
    loop {
        if IS_OVER.load(Ordering::SeqCst) {
            let _held = lock();
            OVER.notify_all();
            desks().iter().for_each(Desk::call);
            if WATCHED.load(Ordering::SeqCst) { net::ring() }
            return;
        }
        if ENDS.load(Ordering::SeqCst) {
            let _held = lock();
            if !desks().iter().any(|d| d.is_running.load(Ordering::SeqCst)) {
                ALONE.set(true);
                world().settle();
                ALONE.set(false);
                ENDS.store(false, Ordering::SeqCst);
                continue;
            }
        }
        if ANY_FORSAKEN.load(Ordering::Relaxed) { shared(tell_the_forsaken) }
        let now = Instant::now();
        let ns = time_of(now);
        sweep(ns);
        if let Some((began, sort)) = began.take() {
            let usual = d.usual.load(Ordering::Relaxed);
            let took = ns.saturating_sub(began + WAITED.replace(0));
            tally(d, sort, |t| &t.busy, took);
            d.usual.store((usual * 7 + took.min(1_000_000)) / 8, Ordering::Relaxed);
        }
        let next = shared(|| {
            // Whoever is alone with the world sees either this or that an actor runs.
            if ENDS.load(Ordering::SeqCst) { return None }
            look_at_timers(on_clock(now));
            look_at_news(d, ns);
            loop {
                let id = d.pop()?;
                let Some(mut a) = grip(id) else { continue };
                (a.is_ready, a.is_drowsy) = (false, false);
                let Some(life) = a.life.take() else { continue };
                d.is_running.store(true, Ordering::Release);
                return Some((id, &raw mut *a.mine, life)); // and it stays there until it ends
            }
        });
        if let Some((id, mine, life)) = next {
            has_waited = false;
            began = Some((ns, sort_of(unsafe { (*mine).job })));
            d.begun.store(ns, Ordering::Relaxed);
            d.own.turns.store(d.own.turns.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
            let is_unwatched = !WATCHED.load(Ordering::Relaxed);
            // One after the other gets up, and only if there is more to do.
            if (is_unwatched || d.too_much(ns) != (0, 0)) && ASLEEP.load(Ordering::Relaxed) + WATCHED.load(Ordering::Relaxed) as usize > 0 { ring() }
            // Somebody has to wait for this turn, which may take longer than it mostly does.
            // So whoever watches must not sleep for ever.
            else if d.queued.load(Ordering::Relaxed) > 0 && !is_unwatched && WATCHED_UNTIL.load(Ordering::Relaxed) > ns + 2 * GLANCE.as_nanos() as u64 && !RUNG.swap(true, Ordering::SeqCst) { net::ring() }
            let (out, life) = resume(mine, life, &mut stacks);
            if let Pause::End { reason, failed, at } = out {
                let life = stacks.keep(life);
                let at = at.map_or(Spot::default(), |at| *at);
                // Whatever it had goes while others work on.
                let mine = unsafe { &mut *mine };
                mine.is_done = true;
                let trace = stop_following(&mut mine.trace, failed.then_some(&reason));
                if failed {
                    tally(d, sort_of(mine.job), |t| &t.crashed, 1);
                    metrics::note_crash(sort_of(mine.job), &reason, &at.place);
                }
                let lines = mine.connections.take();
                if !lines.is_empty() { shared(|| lines.iter().for_each(|fd| seen().connections.remove(*fd))) }
                lines.into_iter().for_each(net::close);
                let_go(mine);
                if !failed && shared(|| {
                    let is_gone = go(id, &reason);
                    if is_gone { d.is_running.store(false, Ordering::Release) }
                    is_gone
                }) {
                    d.tidy(false);
                    continue;
                }
                let _held = lock();
                let w = world();
                d.is_running.store(false, Ordering::Release);
                let a = actor(id).unwrap();
                a.life = Some(life);
                let end = End { id, life: a.lives, reason, failed, at, trace };
                if w.takes_others_along(id, failed) {
                    w.ends.push_back(end);
                    ENDS.store(true, Ordering::SeqCst);
                } else {
                    w.ended(end)
                }
                continue;
            }
            shared(|| {
                d.is_running.store(false, Ordering::Release);
                let whole = unsafe { (*mine).whole };
                let mut a = Grip::new(whole, unsafe { &raw const (*whole).grip });
                a.life = Some(if SCATTERS { life.packed() } else { life });
                if let Pause::Turn = out { return queue_up(id, &mut a) }
                a.asleep = true;
                if a.woken { wake_it(id, &mut a); }
            });
            continue;
        }
        flush();
        let is_alone_here = desks().len() == 1;
        // To sleep and to be woken takes longer than most turns, so it looks around a little first.
        if !is_alone_here && !std::mem::replace(&mut has_waited, true) && !ENDS.load(Ordering::SeqCst) {
            shared(|| ask_for_news(d));
            if d.heard.load(Ordering::Relaxed) > 0 || d.help(number) { has_waited = false; continue }
            if desks().iter().any(|d| d.is_running.load(Ordering::Relaxed)) {
                NAPPING.fetch_add(1, Ordering::SeqCst);
                let start = Instant::now();
                let mut found = false;
                while !found && start.elapsed() < NAP {
                    for _ in 0..60 { std::hint::spin_loop() }
                    found = d.queued.load(Ordering::Relaxed) > 0 || d.help(number);
                }
                NAPPING.fetch_sub(1, Ordering::SeqCst);
                if found { has_waited = false; continue }
            }
        }
        d.tidy(true);
        rest(number, d);
        has_waited = false;
    }
}

/// Nothing to do: it sleeps until somebody rings, or waits for news and for timers.
fn rest(number: usize, d: &'static Desk) {
    let held = lock();
    let w = world();
    w.catch_up();
    let real = Instant::now();
    let (now, clock) = (time_of(real), time_of(on_clock(real)));
    let runs = desks().iter().any(|d| d.is_running.load(Ordering::SeqCst));
    // Something may have come in the meantime.
    if IS_OVER.load(Ordering::SeqCst) || w.ends.iter().next().is_some() && !runs || DUE.load(Ordering::SeqCst) <= clock { return }
    if w.ends.is_empty() && (d.queued.load(Ordering::Acquire) + d.heard.load(Ordering::Acquire) > 0 || desks().iter().any(|o| o.too_much(now) != (0, 0))) {
        drop(held);
        d.help(number);
        return;
    }
    let is_empty = desks().iter().all(|d| d.queued.load(Ordering::Acquire) + d.heard.load(Ordering::Acquire) == 0);
    if !runs && is_empty && (w.is_stuck() || w.jumps(real)) { return }
    let due = match DUE.load(Ordering::SeqCst) {
        u64::MAX => u64::MAX,
        // The clock stands still as long as somebody runs.
        due if clock != now => if runs || !is_empty { u64::MAX } else { now.saturating_add(due - clock) },
        due => due,
    };
    d.is_away.store(true, Ordering::SeqCst);
    if WATCHED.load(Ordering::SeqCst) {
        // Who watches may have begun before there was this timer.
        if due < WATCHED_UNTIL.load(Ordering::SeqCst) && !RUNG.swap(true, Ordering::SeqCst) { net::ring() }
        open(&SLEEPERS).push(number);
        ASLEEP.fetch_add(1, Ordering::SeqCst);
        drop(held);
        while !d.is_called.swap(false, Ordering::SeqCst) { std::thread::park() }
        d.is_away.store(false, Ordering::SeqCst);
        return;
    }
    WATCHED.store(true, Ordering::SeqCst);
    let (is_quiet, look) = w.is_quiet();
    let next = (due != u64::MAX).then(|| Duration::from_nanos(due - now));
    let next = next.into_iter().chain(look).chain(next_sweep(now)).chain((runs || !is_empty).then_some(GLANCE)).min();
    WATCHED_UNTIL.store(next.map_or(u64::MAX, |t| now + t.as_nanos() as u64), Ordering::SeqCst);
    drop(held);
    if is_quiet { give_back() }
    let mut news = vec![];
    net::wait(next, |n| news.push(n));
    let _held = lock();
    world().catch_up();
    for b in [&WATCHED, &RUNG, &d.is_away] { b.store(false, Ordering::SeqCst) }
    d.add_news(news);
}

/// The allocator keeps what was freed for the next time, so after a rush a program would
/// hold on to all of it.
fn give_back() {
    stack::cool();
    #[cfg(target_env = "gnu")]
    unsafe { libc::malloc_trim(0) };
}

/// The allocator gives almost every thread an arena of its own, up to eight for each core, and none of them uses what is free in
/// another one. Threads that help come and go, and each time memory stayed behind in one more arena. So there are only as
/// many as threads that run actors, and one for the beginning of the program. `MALLOC_ARENA_MAX` still says otherwise.
fn share_arenas(threads: usize) {
    #[cfg(target_env = "gnu")]
    if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
        unsafe { libc::mallopt(libc::M_ARENA_MAX, threads.max(1) as i32 + 1) };
    }
}

/// The stacks that one thread keeps at hand, for actors that rest. They are warm, and
/// need no lock.
struct Stacks {
    ready: Vec<Standing>,
    empty: Vec<Own>, // of actors that ended
}

const AT_HAND: usize = 4;

impl Stacks {
    fn new() -> Stacks {
        Stacks { ready: vec![], empty: vec![] }
    }

    fn take(&mut self) -> Standing {
        self.ready.pop().unwrap_or_else(|| {
            let stack = self.empty.pop().unwrap_or_else(|| Own::new(&SMALL));
            let limit = stack.limit();
            let top = stack.top();
            Standing { routine: Coroutine::with_stack(stack, move |yielder: &Yielder<(), Pause>, ()| live(yielder, limit)), top }
        })
    }

    fn give_back(&mut self, mut stack: Standing) {
        if self.ready.len() < AT_HAND { self.ready.push(stack) } else { unsafe { stack.routine.force_reset() } }
    }

    /// Takes the stack of an actor that ended. What stands on it is not needed again.
    fn keep(&mut self, life: Life) -> Life {
        if let Some(mut stack) = life.stack() {
            unsafe { stack.routine.force_reset() }
            if self.empty.len() < AT_HAND { self.empty.push(stack.routine.into_stack()) }
        }
        Life::Rests
    }
}

impl Drop for Stacks {
    fn drop(&mut self) {
        for s in &mut self.ready { unsafe { s.routine.force_reset() } }
    }
}

impl Life {
    /// As it is, so a packed one has nothing on it.
    fn stack(self) -> Option<Standing> {
        match self { Life::Rests => None, Life::Stands(stack) | Life::Packed(stack, _) => Some(stack) }
    }

    /// A stack takes 4 KB at least, and mostly some hundred bytes of it are used. Whoever sleeps for long only
    /// keeps those. They go back to the same place, as they point at each other.
    fn packed(self) -> Life {
        let Life::Stands(stack) = self else { return self };
        let Some(used) = stack::used(&stack.routine, stack.top) else { return Life::Stands(stack) };
        let kept = unsafe { std::slice::from_raw_parts(used.start as *const u8, used.len()) }.into();
        stack::empty(&used);
        Life::Packed(stack, kept)
    }

    fn unpacked(self) -> Life {
        let Life::Packed(stack, kept) = self else { return self };
        let to = stack.top - kept.len();
        unsafe { std::ptr::copy_nonoverlapping(kept.as_ptr(), to as *mut u8, kept.len()) };
        Life::Stands(stack)
    }
}

/// Goes through all actors, some at a time, and packs those that slept since it came by the last time.
struct Sweep {
    next: usize, // the actor it goes on with
    begun: u64,
    turns: u64, // and how many there were by then
    has_found: bool,
    pause: u64, // from one beginning to the next. It gets longer while there is nothing to find
}

static SWEEP: Mutex<Sweep> = Mutex::new(Sweep { next: 0, begun: 0, turns: 0, has_found: false, pause: SOON });
/// When it goes on. Before that nobody needs the lock.
static SWEEPS_AT: AtomicU64 = AtomicU64::new(0);
const SOON: u64 = 1_000_000_000;
const SELDOM: u64 = 32 * SOON;
/// It takes a page of actors in this time, so it needs little of one thread.
const STEP: u64 = 1_000_000;

fn all_turns() -> u64 {
    desks().iter().map(|d| d.own.turns.load(Ordering::Relaxed)).sum()
}

impl Sweep {
    fn go_on(&mut self, now: u64) {
        if self.next == 0 { (self.begun, self.turns, self.has_found) = (now, all_turns(), false) }
        let table = &seen().actors;
        let mut looks = 0;
        // Where many are gone, there is nothing to see for long.
        while looks < 100 {
            looks += 1;
            if self.next >= table.count.load(Ordering::Relaxed) {
                self.next = 0;
                self.pause = if self.has_found { SOON } else { (self.pause * 2).min(SELDOM) };
                return SWEEPS_AT.store((self.begun + self.pause).max(now + STEP), Ordering::Relaxed);
            }
            let Some(block) = table.blocks.get(self.next / PAGE / PAGES).and_then(there) else {
                self.next = (self.next / PAGE / PAGES + 1) * PAGE * PAGES;
                continue;
            };
            let first = self.next / PAGE * PAGE;
            self.next = first + PAGE;
            if there(&block.pages[first / PAGE % PAGES]).is_none() { continue }
            for id in first..first + PAGE {
                let Some(mut a) = grip(id) else { continue };
                if !a.asleep || !matches!(a.life, Some(Life::Stands(_))) { continue }
                if std::mem::replace(&mut a.is_drowsy, true) {
                    a.life = a.life.take().map(Life::packed);
                    // Not if it cannot be packed, or this would never have an end.
                    self.has_found |= matches!(a.life, Some(Life::Packed(..)));
                } else {
                    self.has_found = true;
                }
            }
            break;
        }
        SWEEPS_AT.store(now + STEP, Ordering::Relaxed);
    }
}

/// One step of that, if it is time.
fn sweep(now: u64) {
    if now < SWEEPS_AT.load(Ordering::Relaxed) { return }
    // In this order: whoever is alone with the world may want the lock too.
    shared(|| if let Ok(mut s) = SWEEP.try_lock() { s.go_on(now) });
}

/// When somebody without work has to get up for it. Not at all if nothing happened since it found nothing.
fn next_sweep(now: u64) -> Option<Duration> {
    let mut s = open(&SWEEP);
    if s.next == 0 && s.pause > SOON {
        if all_turns().wrapping_sub(s.turns) < QUIET { return None }
        s.pause = SOON;
        SWEEPS_AT.store(s.begun + SOON, Ordering::Relaxed);
    }
    Some(Duration::from_nanos(SWEEPS_AT.load(Ordering::Relaxed).saturating_sub(now)))
}

/// Lets an actor go on until it pauses.
fn resume(mine: *mut Mine, life: Life, stacks: &mut Stacks) -> (Pause, Life) {
    let is_new = matches!(life, Life::Rests);
    let mut life = match life {
        Life::Rests => stacks.take(),
        life => life.unpacked().stack().unwrap(),
    };
    let heap = unsafe {
        (*mine).ctx.fuel = FUEL;
        // The life before may have ended anywhere.
        if is_new { ((*mine).ctx.top, (*mine).ctx.link) = (NO_TOP, null()) }
        &raw mut (*mine).heap
    };
    let before = (use_heap(heap), become_(mine));
    let out = life.routine.resume(());
    use_heap(before.0);
    become_(before.1);
    match out {
        CoroutineResult::Yield(Pause::Rest) => {
            stacks.give_back(life);
            (Pause::Rest, Life::Rests)
        }
        CoroutineResult::Yield(why) => (why, Life::Stands(life)),
        CoroutineResult::Return(()) => unreachable!(),
    }
}

/// What stands at the bottom of every stack. Whenever an actor rests, the next actor
/// begins here.
fn live(yielder: &Yielder<(), Pause>, limit: usize) {
    loop {
        let mine = me();
        mine.yielder = yielder;
        mine.ctx.stack_limit = limit;
        let c: *mut Ctx = &mut mine.ctx;
        match mine.job {
            Job::Main(main) => {
                // There is only one, so it may have the room at once.
                in_large(|| {
                    if !talks() { (program().constants)(c, std::ptr::null()); }
                    main(c, std::ptr::null())
                });
            }
            Job::Task | Job::Errand => {
                // It never starts again, so it can have the memory that its function came in.
                if let Some(heap) = mine.args._heap.take() { mine.take_heap(*heap) }
                let f = mine.args.words[0];
                (program().invoke)(c, &f);
            }
            Job::Deputy(t) => {
                if let Some(heap) = mine.args._heap.take() { mine.take_heap(*heap) }
                let f = mine.args.words[0];
                let value = (program().invoke)(c, &f);
                if let Some((caller, reply)) = answer_with(t, value) { shared(|| answer(caller, reply)); }
            }
            Job::Server(spec) => {
                serve(spec);
                mine.large = None;
                yielder.suspend(Pause::Rest);
                continue;
            }
            Job::Super(_) => unreachable!(),
        }
        end("normal".into(), false, None)
    }
}

/// Throws away a life, wherever it stands.
fn cut_off(a: &mut Actor) {
    if let Some(mut life) = a.life.take().and_then(Life::stack) { unsafe { life.routine.force_reset() } }
    for fd in a.mine.connections.take() {
        if !unsafe { WORLD }.is_null() { world().connections.remove(fd) }
        net::close(fd);
    }
    let_go(&mut a.mine);
    (a.waits, a.asleep) = (None, false);
    a.calls += 1; // nobody waits for an answer any more
}

/// Everything that an actor had for itself, but for its connections.
fn let_go(mine: &mut Mine) {
    stop_following(&mut mine.trace, Some("stopped before it was done"));
    (mine.large, mine.is_large) = (None, false);
    mine.files.take().into_iter().for_each(world::forget);
    mine.exchanges.take();
    mine.held.take();
    mine.databases.take().into_iter().for_each(database::forget);
    mine.receipt = false;
    if std::mem::take(&mut mine.listens) { topics::leave(mine.id) }
    mine.asked = None;
    mine.later.clear();
    mine.heap = Heap::new();
}

/// The end of an actor that nobody starts again, and that concerns nobody but those who wait for
/// it or watch it. Gives false if it is not like that: then somebody has to be alone for it.
fn go(id: usize, reason: &str) -> bool {
    let mut a = grip(id).unwrap();
    if a.parent.is_some() || a.mine.place.is_some() || !a.links.is_empty() || a.has_tasks() || matches!(a.mine.job, Job::Main(_)) { return false }
    a.is_gone = true;
    forget_alarm(id, &mut a);
    let (name, kind) = (a.name, kind_of(a.mine.job));
    let (caller, mailbox, senders, watchers) = (a.mine.serving.take(), a.unread(), a.senders.take(), a.watchers.take());
    let is_errand = matches!(a.mine.job, Job::Errand);
    drop(a);
    if is_errand { errand_ended(id, Err(STOPPED.into())) }
    // Whoever hears of it does not find it any more.
    seen().actors.remove(id);
    let how = ending_of(name, reason, false);
    if let Some(c) = caller { answer(c, Reply::Failed(how.clone())); }
    refuse(mailbox, senders, &how);
    for (watcher, who) in watchers { put(watcher, News::Down { who, kind, reason: reason.into() }) }
    true
}

const STOPPED: &str = "the task stopped before it was done";

/// What those hear who wait for an answer from it.
fn ending_of(name: &str, reason: &str, failed: bool) -> String {
    match (failed, reason) {
        (true, _) => format!("{name} crashed while answering: {reason}"),
        (_, "shutdown") => format!("{name} was shut down before it answered"),
        _ => format!("{name} stopped before it answered"),
    }
}

/// Tells those whose messages nobody reads any more, and those who wait to send one.
fn refuse(mailbox: VecDeque<News>, senders: VecDeque<usize>, how: &str) {
    for m in mailbox {
        if let News::Message(Message { caller: Some(c), .. }) = m { answer(c, Reply::Failed(how.into())); }
    }
    senders.into_iter().for_each(|s| { wake(s); });
}

/// The kind of an actor, and its name if it is in a registry: `Room rooms("attic")`.
fn called(a: &Actor) -> String {
    let Some(place) = &a.mine.place else { return a.name.into() };
    let mut out = format!("{} ", a.name);
    show_place(place, &mut out);
    log::plain(&out)
}

fn crashed(a: &Actor, reason: &str, at: &Spot) -> String {
    let handler = if at.handler.is_empty() { String::new() } else { format!(" in {}", at.handler) };
    format!("{} crashed{handler}: {}", called(a), log::plain(reason))
}

/// The same in parts, for logs that a program reads.
fn about(a: &Actor, at: &Spot) -> otlp::Fields {
    let mut name = String::new();
    if let Some(place) = &a.mine.place { show_place(place, &mut name) }
    let texts = [("actor", a.name), ("name", &name), ("handler", at.handler), ("place", &at.place)];
    let mut out: otlp::Fields = texts.into_iter().filter(|t| !t.1.is_empty()).map(|(k, v)| (k.into(), otlp::text(v))).collect();
    if !at.chain.is_empty() { out.push(("chain".into(), Data::List(at.chain.iter().map(|c| otlp::text(c)).collect()))) }
    out
}

/// What `about` says of whatever ended the program.
static WHY: Mutex<otlp::Fields> = Mutex::new(Vec::new());

/// Why the program is over, as `run` gives it.
pub fn say_why(problem: &str) {
    let fields = std::mem::take(&mut *open(&WHY));
    // Without them it is not about a crash, and has lines of its own.
    let end = if fields.is_empty() { problem.len() } else { problem.find('\n').unwrap_or(problem.len()) };
    log::crash(&problem[..end], &problem[end..], fields, None)
}

impl World {
    /// Actor `id` crashed or stopped, and `line` says what comes of that.
    fn say(&mut self, id: usize, line: String, at: &Spot, trace: Option<(u128, u64)>) {
        flush_all(&mut open(&OUT));
        log::crash(&line, &at.lines(), about(actor(id).unwrap(), at), trace);
    }

    /// The program is over. Whoever notices tells the others.
    fn is_over_with(&mut self, code: i32, why: String) {
        self.over = Some((code, why));
        IS_OVER.store(true, Ordering::SeqCst);
    }

    fn insert(&mut self, name: &'static str, place: Option<Place>, job: Job, args: Parcel, parent: Option<usize>, restart: Restart) -> usize {
        self.actors.grow();
        let id = self.actors.count.fetch_add(1, Ordering::Relaxed);
        if let Some((reg, name)) = &place {
            far::takes(&mut self.names[*reg], *reg, name, id, kind_of(job));
        }
        let mut a = Actor::new(name, place, job, args, parent, restart);
        a.mine.id = id;
        self.actors.put(id, a);
        id
    }

    fn add(&mut self, plan: Plan, place: Option<Place>, parent: Option<usize>, restart: Restart) -> usize {
        let spec = &program().specs[plan.spec];
        let job = if spec.sup.is_some() { Job::Super(plan.spec) } else { Job::Server(plan.spec) };
        let id = self.insert(&spec.name, place, job, plan.args, parent, restart);
        actor(id).unwrap().starter = me().id;
        let children: Vec<usize> = plan.children.into_iter().map(|(p, at, restart)| self.add(p, at, Some(id), restart)).collect();
        if !children.is_empty() { *actor(id).unwrap().children = children }
        id
    }

    fn start(&mut self, id: usize) {
        let a = actor(id).unwrap();
        (a.waits, a.asleep) = (None, false);
        if std::mem::take(&mut a.dormant) && let Some((reg, name)) = &a.mine.place {
            // Somebody else may have its name by now.
            if self.names[*reg].contains_key(name) { return a.dormant = true }
            far::takes(&mut self.names[*reg], *reg, name, id, kind_of(a.mine.job));
        }
        let job = a.mine.job;
        if let Job::Super(_) = job {
            a.recent.clear();
            // Those who joined its last life do not come back.
            let (joined, own): (Vec<usize>, Vec<usize>) = a.children.iter().partition(|c| actor(**c).is_none_or(|a| a.joined));
            *a.children = own.clone();
            joined.into_iter().filter(|c| awake(*c)).for_each(|c| self.gone(c, "stopped before it answered", false));
            return own.into_iter().for_each(|c| self.start(c));
        }
        // Its next life starts its timers itself.
        a.mailbox.retain(|n| !matches!(n, News::Own(_)));
        if !a.mine.taken.is_empty() {
            a.mine.taken.retain(|n| !matches!(n, News::Own(_)));
            a.mine.unread.store(a.mine.taken.len(), Ordering::Relaxed);
        }
        a.begin();
        queue_up(id, a);
    }

    /// Whether it got quiet after a rush, for whoever has nothing to do. If that is not
    /// clear yet, it also says when to look again.
    fn is_quiet(&mut self) -> (bool, Option<Duration>) {
        const WHILE: Duration = Duration::from_secs(1);
        let all: u64 = desks().iter().map(|d| d.own.turns.load(Ordering::Relaxed)).sum();
        if all - self.given_back < QUIET { return (false, None) }
        let (at, turns) = self.looked;
        let time = at.elapsed();
        if time < WHILE { return (false, Some(WHILE - time)) }
        self.looked = (Instant::now(), all);
        if all - turns >= QUIET { return (false, Some(WHILE)) }
        self.given_back = all;
        (true, None)
    }

    /// This may be before the actor is asleep, or after it started again.
    fn arrived(&mut self, id: usize, call: u64, found: Box<dyn Any + Send>) {
        self.fetching -= 1;
        if let Some(a) = actor(id) && a.calls == call {
            a.fetched = Some(found);
            wake(id);
        }
    }

    /// Nothing runs and nothing is ready. A paused clock goes on to the next timer, and says whether somebody has to look
    /// again. But as long as something from outside can still come, time passes as it does for the others.
    fn jumps(&mut self, now: Instant) -> bool {
        if CLOCK.load(Ordering::Relaxed) == 0 { return false }
        // Somebody is about to hear that no answer comes.
        if ANY_FORSAKEN.load(Ordering::SeqCst) { return true }
        let due = DUE.load(Ordering::SeqCst);
        if due == u64::MAX || self.outside > 0 || CONNECTIONS.load(Ordering::SeqCst) > 0 || far::is_joined() {
            self.idle_since = Some(now);
            return false;
        }
        CLOCK.fetch_max(due, Ordering::Relaxed);
        true
    }

    /// Adds the time to a paused clock in which all waited for something from outside. This comes before anybody goes on.
    fn catch_up(&mut self) {
        if let Some(since) = self.idle_since.take() { CLOCK.fetch_add(since.elapsed().as_nanos() as u64, Ordering::Relaxed); }
    }

    /// Nothing runs and nothing is ready. If nothing can ever come, the program is over.
    fn is_stuck(&mut self) -> bool {
        // A main that sleeps for ever is a service, until somebody stops it.
        if DUE.load(Ordering::SeqCst) != u64::MAX || self.fetching > 0 || far::is_joined() || CONNECTIONS.load(Ordering::SeqCst) > 0 || actor(0).is_some_and(|a| a.waits.is_some_and(|w| w.0 == "the end of time")) { return false }
        if talks() {
            self.ended(End { id: 0, life: 0, reason: "this waits for something, and nothing can ever come".into(), failed: true, at: Spot::default(), trace: None });
            return true;
        }
        let mut report = String::from("deadlock: every task is waiting and nothing can wake them");
        for a in self.actors.iter() {
            if let Some((what, whom)) = a.waits.filter(|w| w.0 != WORK) { write!(report, "\n  {} waits for {what}{whom}", a.name).unwrap() }
        }
        self.is_over_with(1, report);
        true
    }

    // ---- ends, and what follows

    /// Whether this end is also that of others.
    fn takes_others_along(&self, id: usize, failed: bool) -> bool {
        let a = actor(id).unwrap();
        // The program is over. Its tasks are stopped first, and one of them may run on another thread right now.
        if !talks() && (matches!(a.mine.job, Job::Main(_)) || failed && matches!(a.mine.job, Job::Task)) { return a.has_tasks() }
        if !a.links.is_empty() || a.has_tasks() { return true }
        let Some(b) = a.parent.and_then(actor).filter(|_| starts_again(a.restart, failed)) else { return false };
        let sup = supervises(b);
        sup.strategy != "one" || b.recent.iter().filter(|t| t.elapsed() < Duration::from_millis(sup.per)).count() >= sup.count
    }

    /// Looks after those ends, as no actor runs.
    fn settle(&mut self) {
        while let Some(end) = self.ends.pop_front() {
            if end.life == CUT {
                if self.over.is_none() && awake(end.id) {
                    let mut news = vec![];
                    self.shut_down(end.id, &mut news);
                    if !end.reason.is_empty() { news.last_mut().unwrap().1 = end.reason }
                    if matches!(actor(end.id).unwrap().mine.job, Job::Errand) { errand_ended(end.id, Err(STOPPED.into())) }
                    self.finish(news, &[end.id]);
                }
                continue;
            }
            // An end before this one may have been its own already.
            if self.over.is_none() && actor(end.id).is_some_and(|a| a.lives == end.life && a.life.is_some()) { self.ended(end) }
        }
    }

    /// An actor ended by itself or crashed.
    fn ended(&mut self, End { id, reason, failed, at, trace, .. }: End) {
        let a = actor(id).unwrap();
        cut_off(a);
        if a.has_tasks() {
            let mut news = vec![];
            self.stop_children(id, &mut news);
            self.finish(news, &[]);
        }
        let a = actor(id).unwrap();
        a.errands = None;
        match a.mine.job {
            Job::Errand => {
                errand_ended(id, Err(if failed { format!("a task crashed: {reason}") } else { STOPPED.into() }));
            }
            Job::Main(_) if !failed => return self.is_over_with(0, String::new()),
            // Only what somebody typed is over, and the next line needs somebody who runs it.
            Job::Main(_) if talks() => {
                flush_all(&mut open(&OUT));
                log::crash(&format!("crashed: {}", log::plain(&reason)), &at.lines_or_place(), about(a, &at), trace);
                self.finish(vec![(id, reason, true)], &[]);
                return self.start(id);
            }
            Job::Main(_) | Job::Task if failed && !talks() => {
                *open(&WHY) = about(a, &at);
                return self.is_over_with(1, format!("{} crashed: {}{}", a.name, log::plain(&reason), at.lines_or_place()));
            }
            _ => {}
        }
        let mut news = vec![(id, reason, failed)];
        let Some(boss) = a.parent else {
            if failed { self.report(id, &news[0].1, &at, trace) }
            return self.finish(news, &[id]);
        };
        if !starts_again(a.restart, failed) {
            if failed { self.report(id, &news[0].1, &at, trace) }
            if a.joined { actor(boss).unwrap().children.retain(|c| *c != id) }
            return self.finish(news, &[id]);
        }
        let b = actor(boss).unwrap();
        let sup = supervises(b);
        let now = clock();
        b.recent.retain(|t| now.saturating_duration_since(*t) < Duration::from_millis(sup.per));
        let what = if failed { crashed(a, &news[0].1, &at) } else { format!("{} stopped", called(a)) };
        if b.recent.len() >= sup.count {
            self.say(id, format!("[{what}. {} gives up]{}", b.name, at.behind()), &at, trace);
            self.stop_children(boss, &mut news);
            self.finish(news, &[]);
            let reason = format!("its actors ended more than {} times in {} ms", sup.count, sup.per);
            return self.ended(End { id: boss, life: 0, reason, failed: true, at: Spot::default(), trace: None });
        }
        b.recent.push(now);
        let all = b.children.clone();
        let from = all.iter().position(|c| *c == id).unwrap();
        let affected = match sup.strategy.as_str() { "all" => &all[..], "rest" => &all[from..], _ => &all[from..=from] };
        let mut gone = vec![];
        for c in affected.iter().rev().filter(|c| **c != id) {
            if !awake(*c) { continue }
            self.shut_down(*c, &mut news);
            if actor(*c).unwrap().restart == Restart::Never { gone.push(*c) }
        }
        let starting: Vec<usize> = affected.iter().copied().filter(|c| awake(*c) && !gone.contains(c)).collect();
        let names: Vec<&str> = starting.iter().map(|c| actor(*c).unwrap().name).collect();
        let who = if names.len() == 1 { "it".to_string() } else { names.join(", ") };
        self.say(id, format!("[{what}. {} restarted {who}]{}", b.name, at.behind()), &at, trace);
        starting.iter().for_each(|c| self.start(*c));
        self.finish(news, &gone);
    }

    fn report(&mut self, id: usize, reason: &str, at: &Spot, trace: Option<(u128, u64)>) {
        self.say(id, format!("[{}. Stopped]{}", crashed(actor(id).unwrap(), reason, at), at.behind()), at, trace);
    }

    /// Ends an actor from outside. What it put off still runs, unless that takes too long.
    fn shut_down(&mut self, id: usize, news: &mut Vec<(usize, String, bool)>) {
        self.stop_children(id, news);
        let a = actor(id).unwrap();
        if a.mine.later.is_empty() || a.life.is_none() { cut_off(a) } else { self.last_words(id, "shutdown".into(), false) }
        news.push((id, "shutdown".into(), false));
    }

    fn last_words(&mut self, id: usize, reason: String, failed: bool) {
        let a = actor(id).unwrap();
        if a.mine.is_done { return cut_off(a) }
        a.mine.ending = Some(Box::new((reason, failed)));
        let Some(mut life) = a.life.take().and_then(|l| l.unpacked().stack()) else { return cut_off(a) };
        let mine: *mut Mine = &mut *a.mine;
        // Whoever waits for something here is not waited for.
        for _ in 0..1000 {
            match resume(mine, Life::Stands(life), &mut Stacks::new()) {
                (Pause::Turn, Life::Stands(l)) => life = l,
                (_, l) => {
                    actor(id).unwrap().life = Some(l);
                    return cut_off(actor(id).unwrap());
                }
            }
        }
        let a = actor(id).unwrap();
        a.life = Some(Life::Stands(life));
        cut_off(a);
    }

    fn stop_children(&mut self, id: usize, news: &mut Vec<(usize, String, bool)>) {
        let a = actor(id).unwrap();
        let tasks = a.errands.take().into_iter().flat_map(|all| *all).filter(|t| t.1.is_none()).map(|t| t.0);
        let all: Vec<usize> = a.children.iter().copied().chain(tasks).collect();
        for c in all.into_iter().rev() {
            if awake(c) { self.shut_down(c, news) }
        }
    }

    /// Tells everybody how lives ended, after it is clear what follows, so whoever
    /// hears it can already reach the next life.
    fn finish(&mut self, news: Vec<(usize, String, bool)>, gone: &[usize]) {
        let mut linked = vec![];
        for (id, reason, failed) in &news {
            let a = actor(*id).unwrap();
            let (name, kind) = (a.name, kind_of(a.mine.job));
            let how = ending_of(name, reason, *failed);
            let (caller, watchers, links) = (a.mine.serving.take(), a.watchers.take(), a.links.take());
            if let Some(c) = caller { answer(c, Reply::Failed(how.clone())); }
            if gone.contains(id) || matches!(a.mine.job, Job::Errand) { self.gone(*id, &how, true) }
            for (watcher, who) in watchers {
                put(watcher, News::Down { who, kind, reason: reason.clone() })
            }
            for l in links {
                if let Some(l) = actor(l).filter(|l| !l.links.is_empty()) { l.links.retain(|x| x != id) }
                if *failed || reason == "shutdown" || reason == far::NO_NAME {
                    let why = if *failed { format!("crashed: {reason}") } else { "was shut down".into() };
                    linked.push((l, format!("its link {name} {why}")));
                }
            }
        }
        for (id, reason) in linked {
            if self.over.is_some() || actor(id).is_none_or(|a| a.dormant || a.life.is_none() && !matches!(a.mine.job, Job::Super(_))) { continue }
            let mut news = vec![];
            self.stop_children(id, &mut news);
            self.finish(news, &[]);
            if actor(id).unwrap().life.is_some() { self.last_words(id, reason.clone(), true) }
            self.ended(End { id, life: 0, reason, failed: true, at: Spot::default(), trace: None });
        }
    }

    /// Nobody will start it again.
    fn gone(&mut self, id: usize, how: &str, may_return: bool) {
        for c in actor(id).unwrap().children.clone() {
            if actor(c).is_some() { self.gone(c, how, false) }
        }
        let a = actor(id).unwrap();
        // What follows could come back to it.
        a.is_gone = true;
        if let Some((reg, name)) = &a.mine.place && !a.dormant {
            far::gives_back(&mut self.names[*reg], *reg, name, id);
        }
        refuse(a.unread(), a.senders.take(), how);
        if may_return && a.parent.is_some() && !a.joined {
            (a.is_gone, a.dormant) = (false, true);
        } else {
            forget_alarm(id, a);
            self.actors.remove(id);
        }
    }
}

impl Mine {
    fn take_heap(&mut self, heap: Heap) {
        let most = self.heap.most;
        self.heap = heap;
        self.heap.most = most;
    }
}

impl Actor {
    /// What nobody has read yet.
    fn unread(&mut self) -> VecDeque<News> {
        self.mine.unread.store(0, Ordering::Relaxed);
        let mut all = self.mine.taken.take();
        all.append(&mut self.mailbox);
        all
    }

    /// It has no number yet, and does nothing before it begins.
    fn new(name: &'static str, place: Option<Place>, job: Job, args: Parcel, parent: Option<usize>, restart: Restart) -> Box<Actor> {
        let mine = Box::new(Mine {
            id: 0, whole: null_mut(), job, place, args, taken: Rare::default(), unread: AtomicUsize::new(0), given: [].into(), ctx: Ctx { stack_limit: 0, fuel: 0, state: null_mut(), place: 0, top: NO_TOP, link: null() }, heap: Heap::new(), state: [].into(),
            next: vec![], yielder: std::ptr::null(), later: vec![], files: Rare::default(), databases: Rare::default(), connections: Rare::default(), exchanges: Rare::default(), held: Rare::default(), answers: None, receipt: false, listens: false, serving: None, asked: None, ending: None, crash: None, works_on: "", large: None, is_large: false, has_begun: false, is_done: false, trace: None, deadline: None,
        });
        let mut a = Box::new(Actor {
            name, parent, restart, joined: false, starter: 0, grip: AtomicBool::new(false), is_gone: false, mine, life: None, lives: 0, is_ready: false, is_drowsy: false, dormant: false, waits: None, asleep: false,
            woken: false, until: None, alarm: None, mailbox: VecDeque::new(), senders: Rare::default(), calls: 0, reply: None, errands: None, fetched: None,
            watchers: Rare::default(), links: Rare::default(), children: Rare::default(), recent: Rare::default(),
        });
        a.mine.whole = &raw mut *a;
        a
    }

    /// A new life, which only has to be put into a queue.
    fn begin(&mut self) {
        let mine = &mut *self.mine;
        if let Job::Server(spec) = mine.job {
            let spec = &program().specs[spec];
            mine.state = vec![0; spec.params.len() + spec.state.len()].into();
            mine.next.clear();
        }
        mine.ctx.state = mine.state.as_mut_ptr();
        // What main does may be the whole program, and nobody else suffers if it crashes.
        if !matches!(mine.job, Job::Main(_)) || talks() { mine.heap.most = usual_memory() }
        mine.deadline = None;
        (mine.ending, mine.crash, mine.has_begun, mine.is_done) = (None, None, false, false);
        self.lives += 1;
        self.calls += 1;
        tally(desk().unwrap_or(&desks()[0]), sort_of(self.mine.job), |t| &t.started, 1);
        self.life = Some(Life::Rests);
    }

    /// Whether it started tasks that still run. They end with it.
    fn has_tasks(&self) -> bool {
        self.errands.as_ref().is_some_and(|all| all.values().any(Option::is_none))
    }
}

fn starts_again(restart: Restart, failed: bool) -> bool {
    restart == Restart::Always || restart == Restart::OnCrash && failed
}

fn supervises(a: &Actor) -> &'static Super {
    let Job::Super(spec) = a.mine.job else { unreachable!() };
    program().specs[spec].sup.as_ref().unwrap()
}
