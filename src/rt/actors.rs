//! Actors, and the threads that run them. Each actor has a stack and a heap of its
//! own, so it can be interrupted, go on in another thread, be thrown away where it
//! stands, or run out of stack without anybody else noticing.
//!
//! What an actor has for itself is in `Mine`: whichever thread runs it uses that
//! without asking. Everything that others see is in `World`, behind one lock. What is
//! sent is copied before and after, and not while somebody holds the lock.
//!
//! An end that takes others along waits until no actor runs. Then one thread sorts it
//! out alone, so nobody is ever stopped in the middle of something.

use crate::rt::heap::*;
use crate::rt::stack::{self, Own, LARGE, SMALL};
use crate::rt::values::{self, copy, release, ty};
use crate::rt::{client, database, http, log, net, text, websocket, world};
use std::any::Any;
use std::os::fd::{IntoRawFd, OwnedFd, RawFd};
use corosensei::{on_stack, Coroutine, CoroutineResult, Yielder};
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};
use std::fmt::Write as _;
use std::io::Write;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How many calls and loop turns an actor gets before the next one runs.
const FUEL: i64 = 20_000;
const MAILBOX: usize = 16;
/// How long a call waits, unless it says otherwise.
pub const PATIENCE: i64 = 5000;
pub const FOR_EVER: i64 = i64::MAX;
/// How often a thread without work looks for some, while others are busy.
const GLANCE: Duration = Duration::from_millis(1);
/// How long news about connections and printed lines can wait, while there is something
/// else to do.
const SLICE: Duration = Duration::from_micros(200);
/// What it costs to take the lock while others want it too. Actors that do nothing but send
/// messages have it most of the time, and then more threads only get in each other's way. So
/// everybody has a load, which is the share of its turns that goes into this, and only as many
/// run at once as make up `MOST` together.
const LOCKING: Duration = Duration::from_nanos(100);
const MOST: f32 = 1.1;
/// Below this it does not count: many who hardly need the lock are no trouble.
const LIGHT: f32 = 0.4;
/// How long a thread that finds nothing waits before it goes to sleep.
const NAP: Duration = Duration::from_micros(25);
/// If nobody began a turn for this long, those that run do something else.
const LONG: Duration = Duration::from_micros(50);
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
}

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

/// A server, a supervisor or a protocol.
pub struct Spec {
    pub name: String,
    pub params: Vec<usize>,
    pub state: Vec<usize>,
    pub init: Entry, // not for supervisors
    pub handlers: Vec<Handler>,
    pub sup: Option<Super>,
    pub keeps: Vec<usize>, // these protocols
}

/// What a compiled program is made of.
pub struct Program {
    pub specs: Vec<Spec>,
    pub registries: Vec<(String, Option<usize>)>, // with what they hold
    pub files: Vec<String>,
    pub globals: Vec<usize>,
    pub constants: Entry,
    pub invoke: Entry, // runs a function without arguments, which stands where they would
    pub address: usize, // types
    pub down: usize,
}

static mut PROGRAM: *const Program = std::ptr::null();

pub fn program() -> &'static Program {
    unsafe { &*PROGRAM }
}

pub fn set_program(p: Program) {
    unsafe { PROGRAM = Box::leak(Box::new(p)) }
}

enum Pause {
    Turn,
    Wait,
    /// As before, but nothing on the stack is needed again.
    Rest,
    End { reason: String, failed: bool, place: String },
}

type Standing = Coroutine<(), Pause, (), Own>;

enum Life {
    /// Nothing is on its stack, so it has none: it did not start yet, or it is a server
    /// without a message.
    Rests,
    Stands(Standing),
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
    Deputy(usize), // the same, for whoever a server would have answered, with a value of this type
    Server(usize),
    Super(usize),
}

struct Message {
    spec: u32, // what the sender knew the receiver as: itself, or a protocol it keeps
    tag: u32, // which handler of that
    args: Parcel,
    caller: Option<(usize, u64)>,
}

enum News {
    Message(Message),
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

/// An address outside of any heap.
#[derive(Clone, PartialEq)]
pub enum Who {
    Name(Place),
    Id(usize),
}

enum Reply {
    Value(Parcel),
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
    job: Job,
    place: Option<Place>,
    args: Parcel,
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
    receipt: bool, // for the next message it sends
    serving: Option<(usize, u64)>,
    ending: Option<Box<(String, bool)>>,
    crash: Option<Box<(String, String)>>,
    large: Option<Box<Own>>, // where it goes on when its own stack is full
    is_large: bool,          // it is there
    has_begun: bool,
    is_done: bool, // it said its last word
}

struct Actor {
    name: &'static str,
    // Whoever decides about it, and how.
    parent: Option<usize>,
    restart: Restart,
    joined: bool, // later on, with `under`
    starter: u32,
    effort: (f32, f32), // seconds with the lock, and altogether, of late: see `LOCKING`
    // Its life.
    mine: Box<Mine>,
    life: Option<Life>, // not while it runs
    lives: u64,
    is_ready: bool, // it is in the queue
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

/// An actor that said its last word.
struct End {
    id: usize,
    life: u64,
    reason: String,
    failed: bool,
    place: String,
}

enum Alarm {
    Look(usize),
    Send(Who, Message),
}

struct Timer(Instant, u64, Alarm);

impl PartialEq for Timer { fn eq(&self, o: &Self) -> bool { self.1 == o.1 } }
impl Eq for Timer {}
impl PartialOrd for Timer { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
impl Ord for Timer { fn cmp(&self, o: &Self) -> std::cmp::Ordering { (self.0, self.1).cmp(&(o.0, o.1)) } }

/// An open connection, what its actor wants to hear, and what is known. The system only
/// tells what changes, so this is forgotten before somebody tries, and never after.
struct Connection {
    actor: usize,
    serial: u32,
    is_watched: bool, // the system tells what happens to it
    reads: bool,      // `Ready`, when something comes in
    writes: bool,     // to be woken, when there is room to write
    came: bool,       // there may be something to read
    ended: bool,      // and nothing more after that
    room: bool,       // there may be room to write
    http: Option<Box<http::Reader>>,
    socket: Option<Box<websocket::Reader>>,
    tls: Option<Box<rustls::ClientConnection>>, // what goes over it is secret
}

/// The actors by their numbers, which are never used twice. A page goes away with the last
/// actor in it, so those that are gone take no memory.
#[derive(Default)]
struct Table {
    pages: Vec<Option<Box<Page>>>,
    count: usize, // of all actors there ever were
}

const PAGE: usize = 256;

struct Page {
    actors: [Option<Box<Actor>>; PAGE],
    left: usize, // they are there, or still to come
}

impl Table {
    fn push(&mut self, a: Box<Actor>) {
        let place = self.count % PAGE;
        if place == 0 { self.pages.push(Some(Box::new(Page { actors: [const { None }; PAGE], left: PAGE }))) }
        self.pages.last_mut().unwrap().as_mut().unwrap().actors[place] = Some(a);
        self.count += 1;
    }

    fn get(&mut self, id: usize) -> Option<&mut Actor> {
        self.pages[id / PAGE].as_mut()?.actors[id % PAGE].as_deref_mut()
    }

    /// The place of one that is there, or was there until now.
    fn place(&mut self, id: usize) -> &mut Option<Box<Actor>> {
        &mut self.pages[id / PAGE].as_mut().unwrap().actors[id % PAGE]
    }

    /// Nobody will be at this place any more.
    fn close(&mut self, id: usize) {
        let page = self.pages[id / PAGE].as_mut().unwrap();
        page.left -= 1;
        if page.left == 0 { self.pages[id / PAGE] = None }
    }

    fn iter(&mut self) -> impl Iterator<Item = &mut Actor> {
        self.pages.iter_mut().flatten().flat_map(|p| &mut p.actors).flatten().map(|a| &mut **a)
    }
}

struct World {
    number: u64, // every test has a world of its own
    actors: Table,
    names: Vec<HashMap<String, usize>>,
    ready: VecDeque<usize>,
    timers: BinaryHeap<Reverse<Timer>>,
    timer_count: u64,
    lasting: Heap,
    fetching: usize,
    connections: HashMap<RawFd, Connection>,
    news: VecDeque<net::News>, // about connections, and nobody heard it yet
    calm: Instant,             // when there was nothing else to do, or somebody looked for news
    ends: VecDeque<End>, // they wait until no actor runs
    turns: u64,             // of all actors so far
    looked: (Instant, u64), // when somebody last looked whether it is quiet, and the turns by then
    given_back: u64,        // the turns by the time that memory went back to the system
    running: usize,
    load: f32,      // of all that run
    begun: Instant, // when somebody last began a turn
    napping: usize, // threads that look out for `CALLS`
    idle: usize,   // threads that sleep
    watched: bool, // one of those waits for news and for timers
    rung: bool,    // and it was told to stop waiting
    watched_until: Option<Instant>, // when it stops by itself
    out: Vec<u8>,
    is_test: bool,
    over: Option<(i32, String)>,
}

static LOCK: Mutex<()> = Mutex::new(());
/// There may be something to do. Whoever waits for news does not hear it: see `ring`.
static BELL: Condvar = Condvar::new();
/// How many of those that nap should get up. Only whoever has the lock adds to it.
static CALLS: AtomicUsize = AtomicUsize::new(0);
/// The program is over.
static OVER: Condvar = Condvar::new();
static mut WORLD: *mut World = std::ptr::null_mut();
static mut GLOBALS: Vec<AtomicI64> = Vec::new();

/// Not inlined, for the reason that stands at `heap::heap`.
#[inline(never)]
fn lock() -> MutexGuard<'static, ()> {
    LOCKED.set(LOCKED.get() + 1);
    if let Ok(held) = LOCK.try_lock() { return held }
    let start = Instant::now();
    // Nobody has it for long, and to sleep and be woken takes much longer.
    let mut pauses = 8;
    let held = loop {
        for _ in 0..pauses { std::hint::spin_loop() }
        if let Ok(held) = LOCK.try_lock() { break held }
        if pauses >= 256 { break LOCK.lock().unwrap_or_else(|e| e.into_inner()) }
        pauses *= 2;
    };
    WAITED.set(WAITED.get() + start.elapsed());
    held
}

/// Only for whoever holds the lock.
fn world() -> &'static mut World {
    unsafe { &mut *WORLD }
}

/// Does something with what all share. An actor must neither pause nor crash in here,
/// as it would keep the lock.
fn locked<T>(f: impl FnOnce(&'static mut World) -> T) -> T {
    let _lock = if is_alone() { None } else { Some(lock()) };
    f(world())
}

thread_local! {
    static ME: Cell<*mut Mine> = const { Cell::new(std::ptr::null_mut()) };
    static ALONE: Cell<bool> = const { Cell::new(false) };
    /// How often this thread took the lock in this turn, and how long it waited for that.
    static LOCKED: Cell<u32> = const { Cell::new(0) };
    static WAITED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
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

fn actor(id: usize) -> Option<&'static mut Actor> {
    world().actors.get(id)
}

/// Whether it is there, and not only waits for its supervisor to start again.
fn awake(id: usize) -> bool {
    actor(id).is_some_and(|a| !a.dormant)
}

pub fn ctx() -> &'static mut Ctx {
    &mut me().ctx
}

// ---- what a running actor does

fn pause(why: Pause) {
    let mine = me();
    // Whoever waits may do so for long.
    if !mine.is_large && matches!(why, Pause::Wait) { mine.large = None }
    unsafe { (*mine.yielder).suspend(why) };
    if me().ending.is_some() { give_up() }
}

/// It was told to end: what it put off still runs, and then it is gone.
fn give_up() -> ! {
    let (reason, failed) = *me().ending.take().unwrap();
    run_later(0);
    end(reason, failed, String::new())
}

fn end(reason: String, failed: bool, place: String) -> ! {
    let yielder = me().yielder;
    unsafe { (*yielder).suspend(Pause::End { reason, failed, place }) };
    unreachable!("whoever ended never runs again")
}

pub fn crash(message: impl Into<String>) -> ! {
    let at = ctx().place;
    let file = &program().files[(at >> 32) as usize];
    let place = if file.is_empty() { String::new() } else { format!("{file}:{}", at as u32) };
    if me().crash.is_none() {
        me().crash = Some(Box::new((message.into(), place)));
        if me().is_large { ctx().stack_limit -= LARGE.reserve / 2 } // there has to be room again for what was put off
    }
    run_later(0);
    let (reason, place) = *me().crash.take().unwrap(); // the first one counts
    end(reason, true, place)
}

pub fn stop() -> ! {
    run_later(0);
    end("normal".into(), false, String::new())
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
    let out = on_stack(large.lend(), f);
    mine.ctx.stack_limit = small;
    mine.is_large = false;
    out
}

/// For functions of the runtime that go deep into a value.
pub fn with_room<T>(f: impl FnOnce() -> T) -> T {
    let here = 0u8;
    if my_part().is_null() { return f() }
    let mine = me();
    let below = if mine.is_large { LARGE.reserve / 4 } else { SMALL.reserve / 2 };
    if (&raw const here as usize) < mine.ctx.stack_limit - below { in_large(f) } else { f() }
}

pub fn turn() {
    ctx().fuel = FUEL;
    // Whoever says its last words does not get to talk for ever.
    if is_alone() || locked(|w| w.is_wanted()) { pause(Pause::Turn) }
}

fn moment(ms: i64) -> Option<Instant> {
    Instant::now().checked_add(Duration::from_millis(ms.max(0) as u64)).filter(|_| ms < FOR_EVER / 1_000_000)
}

fn is_over(until: Option<Instant>) -> bool {
    until.is_some_and(|t| Instant::now() >= t)
}

pub fn sleep(ms: i64) {
    let until = moment(ms);
    if until.is_none() && me().id == 0 && locked(|w| w.is_test) { crash("this test would sleep forever") }
    while !is_over(until) {
        locked(|w| w.will_wait(until, ("the end of time", "")));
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
    let kind = locked(|_| match (word(w, 0), word(w, 1)) {
        (reg, _) if reg < 0 => Some((-1 - reg) as u32),
        (_, 1..) => Some(word(w, 1) as u32 - 1),
        // Without anybody there, it is what its registry holds.
        (reg, _) => find(w).map(|id| kind_of(actor(id).unwrap().mine.job)).or(program().registries[reg as usize].1.map(|k| k as u32)),
    });
    kind.is_some_and(|k| is_one_of(k, spec))
}

fn is_one_of(kind: u32, spec: usize) -> bool {
    kind as usize == spec || program().specs.get(kind as usize).is_some_and(|s| s.keeps.contains(&spec))
}

/// Takes the name.
pub fn address_at(reg: i64, name: i64) -> i64 {
    if text::str(name).is_empty() { crash(format!("a name in `{}` cannot be empty", program().registries[reg as usize].0)) }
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
        Who::Id(id) => out.push_str(&locked(|_| shown(&Who::Id(id)))),
    }
}

fn show_place((reg, name): &Place, out: &mut String) {
    write!(out, "{}(", program().registries[*reg].0).unwrap();
    values::quote(name, out);
    out.push(')');
}

// From here on, functions that look at other actors need the lock.

fn shown(who: &Who) -> String {
    match who {
        Who::Name(place) => {
            let mut out = String::new();
            show_place(place, &mut out);
            out
        }
        Who::Id(id) => format!("{}#{id}", actor(*id).map_or("an actor", |a| a.name)),
    }
}

fn find(w: i64) -> Option<usize> {
    if word(w, 0) < 0 {
        let id = word(w, 1) as usize;
        return awake(id).then_some(id);
    }
    world().names[word(w, 0) as usize].get(text::str(word(w, 2))).copied()
}

fn find_who(who: &Who) -> Option<usize> {
    match who {
        Who::Name((reg, name)) => world().names[*reg].get(name).copied(),
        Who::Id(id) => awake(*id).then_some(*id),
    }
}

fn must_find(w: i64) -> Result<usize, String> {
    find(w).ok_or_else(|| format!("nobody is registered as {}", shown(&who(w))))
}

fn or_crash<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|why| crash(why))
}

pub fn own_address() -> i64 {
    address_of(&me().place.clone().map_or(Who::Id(me().id), Who::Name), if me().place.is_some() { NO_KIND } else { kind_of(me().job) })
}

pub fn alive(w: i64) -> bool {
    locked(|_| find(w).is_some())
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
    Message { spec: spec as u32, tag: tag as u32, args: pack(&handler(spec, tag).params, args), caller }
}

fn handler(spec: usize, tag: usize) -> &'static Handler {
    &program().specs[spec].handlers[tag]
}

enum Sent {
    Yes,
    Nobody,
    TooLate,
}

/// Puts a message into a mailbox, and waits while that is full.
fn deliver(to: i64, message: Message, until: Option<Instant>) -> Sent {
    let (me, mut message, mut waited) = (me().id, Some(message), false);
    loop {
        let sent = locked(|w| {
            let Some(id) = find(to) else { return Some(Sent::Nobody) };
            let a = actor(id).unwrap();
            // The registry of a protocol can hold another kind of server by now.
            if !is_one_of(kind_of(a.mine.job), message.as_ref().unwrap().spec as usize) { return Some(Sent::Nobody) }
            if waited { a.senders.retain(|s| *s != me) }
            // There is only one with a receipt at a time. Its sender has to stay free, as
            // the receiver may be waiting for it.
            if a.mailbox.len() < MAILBOX || message.as_ref().is_some_and(|m| m.caller.is_some_and(|c| c.1 == RECEIPT)) {
                a.mailbox.push_back(News::Message(message.take().unwrap()));
                w.tell(id);
                return Some(Sent::Yes);
            }
            if is_over(until) { return Some(Sent::TooLate) }
            a.senders.push_back(me);
            w.will_wait(until, ("room in the mailbox of ", a.name));
            None
        });
        if let Some(sent) = sent { return sent }
        pause(Pause::Wait);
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
        None => { deliver(to, message, None); }
        Some(at) => {
            let to = who(to);
            locked(|w| w.set_alarm(at, Alarm::Send(to, message)));
        }
    }
}

pub fn ask(to: i64, spec: usize, tag: usize, args: &[i64], limit: Option<i64>) -> i64 {
    let now = me().id;
    let limit = limit.unwrap_or(PATIENCE);
    let until = moment(limit);
    let h = handler(spec, tag);
    let mut message = Some(message(spec, tag, args, None));
    let (id, name) = or_crash(locked(|w| {
        let id = must_find(to)?;
        let a = actor(now).unwrap();
        a.calls += 1;
        a.until = until;
        a.reply = None;
        message.as_mut().unwrap().caller = Some((now, a.calls));
        let to = actor(id).unwrap();
        // Mostly it can go there at once, without looking again.
        if id != now && limit > 0 && to.mailbox.len() < MAILBOX && is_one_of(kind_of(to.mine.job), spec) {
            to.mailbox.push_back(News::Message(message.take().unwrap()));
            w.tell(id);
            w.will_wait(until, ("an answer from ", to.name));
        }
        Ok((id, to.name))
    }));
    if id == now { crash("an actor that waits for its own reply would wait forever") }
    match message {
        None => pause(Pause::Wait),
        Some(message) => match deliver(to, message, until) {
            Sent::Yes => {}
            Sent::Nobody => crash(format!("{name} has stopped")),
            Sent::TooLate => crash(format!("{name} did not answer within {limit} ms")),
        },
    }
    loop {
        let reply = locked(|w| {
            let a = actor(now).unwrap();
            if let Some(r) = a.reply.take() { return Some(r) }
            if is_over(until) {
                a.calls += 1; // an answer that still comes is for nobody
                return Some(Reply::Failed(format!("{name} did not answer within {limit} ms")));
            }
            w.will_wait(until, ("an answer from ", name));
            None
        });
        match reply {
            Some(Reply::Value(v)) => return v.open(&[h.ret])[0],
            Some(Reply::Failed(why)) => crash(why),
            None => pause(Pause::Wait),
        }
    }
}

/// The next one in the mailbox. If there is none, it has to pause now, or stop before
/// `until`. The reply to the last one goes out first.
fn next_news(until: Option<Instant>, what: &'static str, answer: Option<Answer>) -> Option<News> {
    let id = me().id;
    locked(|w| {
        if let Some((caller, reply)) = answer { w.answer(caller, reply) }
        let a = actor(id).unwrap();
        if let Some(m) = a.mailbox.pop_front() {
            while !a.senders.is_empty() {
                if a.senders.pop_front().is_some_and(|s| w.wake(s)) { break }
            }
            return Some(m);
        }
        w.will_wait(until, (what, ""));
        None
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
            Some(_) => unreachable!("only servers accept them"),
            None if is_over(until) => return 0,
            None => pause(Pause::Wait),
        }
    }
}

const WORK: &str = "work";
const NEWS: &str = "a message";

/// Works until the mailbox is empty.
fn serve(own: usize) {
    let spec = &program().specs[own];
    let a = me();
    let c: *mut Ctx = &mut a.ctx;
    if !std::mem::replace(&mut a.has_begun, true) {
        a.state[..spec.params.len()].copy_from_slice(&a.args.open(&spec.params));
        (spec.init)(c, std::ptr::null());
    }
    let mut answer = None;
    while let Some(news) = next_news(None, WORK, answer.take()) {
        let (h, args, caller) = match news {
            News::Message(m) => {
                let mut h = handler(m.spec as usize, m.tag as usize);
                if m.spec as usize != own { h = spec.handlers.iter().find(|o| o.name == h.name).unwrap() }
                (h, m.args.open(&h.params), m.caller)
            }
            News::Down { who, kind, reason } => {
                let Some(h) = spec.handlers.iter().find(|h| h.name == "Down") else { continue };
                (h, [address_of(&who, kind), text::make(&reason)].into(), None)
            }
            News::Ready => (spec.handlers.iter().find(|h| h.name == "Ready").unwrap(), [].into(), None),
            News::Stop => stop(),
        };
        me().serving = caller;
        me().given = args;
        let value = (h.run)(c, me().given.as_ptr());
        let a = me();
        a.given = [].into();
        let params = spec.params.len();
        for (i, v) in a.next.drain(..) {
            if ty(spec.state[i - params]).counted { release(a.state[i]) }
            a.state[i] = v;
        }
        answer = answer_with(h.ret, value);
    }
}

/// Who waits, and for what.
type Answer = ((usize, u64), Reply);

/// What goes to whoever waits, if somebody does. Takes the value.
fn answer_with(t: usize, value: i64) -> Option<Answer> {
    let answer = me().serving.take().filter(|c| c.1 != NOBODY).map(|caller| {
        (caller, if caller.1 == RECEIPT { Reply::Failed(String::new()) } else { Reply::Value(pack(&[t], &[value])) })
    });
    if ty(t).counted { release(value) }
    answer
}

/// Lets a new actor work out the reply to the message that this server has now. Whoever
/// waits for it hears how that one ends. Takes the function.
pub fn delegate(f: i64, name: &'static str, t: usize) {
    let caller = me().serving.take();
    let theirs = pack(&[head(f).ty as usize], &[f]);
    release(f);
    locked(|w| {
        let id = w.insert(name, None, Job::Deputy(t), theirs, None, Restart::Never);
        actor(id).unwrap().mine.serving = caller;
        w.start(id);
    });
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

pub fn spawn(plan: Plan, at: Option<Place>, under: Option<i64>) -> i64 {
    let kind = plan.spec as u32;
    let id = or_crash(locked(|w| {
        let boss = under.map(must_find).transpose()?;
        if let Some(b) = boss && !matches!(actor(b).unwrap().mine.job, Job::Super(_)) {
            return Err(format!("{} is not a supervisor", actor(b).unwrap().name));
        }
        // Either all names are free, or nobody starts.
        let mut wanted = vec![];
        collect(&plan, &at, &mut wanted);
        for (i, (reg, name)) in wanted.iter().enumerate() {
            let taken = w.names[*reg].get(name).map(|id| actor(*id).unwrap().name)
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

fn collect(plan: &Plan, at: &Option<Place>, out: &mut Vec<Place>) {
    out.extend(at.clone());
    plan.children.iter().for_each(|(p, at, _)| collect(p, at, out));
}

/// Runs a function on its own. Takes it.
pub fn spawn_function(f: i64, name: &'static str) -> i64 {
    let theirs = pack(&[head(f).ty as usize], &[f]);
    release(f);
    let id = locked(|w| {
        let id = w.insert(name, None, Job::Task, theirs, None, Restart::Never);
        w.start(id);
        id
    });
    address_of(&Who::Id(id), NO_KIND)
}

/// Runs a function for the running actor, which can wait for what comes out. Gives its
/// number, and does not keep the function.
pub fn start_errand(f: i64) -> usize {
    let now = me().id;
    let theirs = pack(&[head(f).ty as usize], &[f]);
    locked(|w| {
        let id = w.insert("a task", None, Job::Errand, theirs, None, Restart::Never);
        actor(id).unwrap().starter = now as u32;
        let a = actor(now).unwrap();
        a.errands.get_or_insert_default().insert(id, None);
        w.start(id);
        id
    })
}

/// The last thing that a task does.
pub fn errand_is_done(v: i64, t: usize) {
    let (id, found) = (me().id, pack(&[t], &[v]));
    locked(|w| w.errand_ended(id, Ok(found)))
}

const TASK: &str = "a task";

/// Waits for what comes out of a task. Afterwards nobody can ask again, unless it is not
/// done yet.
pub fn outcome(id: usize, limit: i64, t: usize) -> Result<i64, String> {
    let now = me().id;
    let until = moment(limit);
    loop {
        let found = locked(|w| {
            let a = actor(now).unwrap();
            let all = a.errands.get_or_insert_default();
            match all.get(&id) {
                None => return Some(Err("only the actor that started a task can wait for it, and once".to_string())),
                Some(Some(_)) => return all.remove(&id).unwrap(),
                Some(None) => {}
            }
            if is_over(until) { return Some(Err(format!("the task is not done after {limit} ms"))) }
            w.will_wait(until, (TASK, ""));
            None
        });
        match found {
            Some(found) => return found.map(|v| v.open(&[t])[0]),
            None => pause(Pause::Wait),
        }
    }
}

pub fn watch(at: i64, link: bool) {
    let now = me().id;
    or_crash(locked(|_| {
        let id = must_find(at)?;
        if id == now { return Err(format!("`{}` needs another actor, not the one that runs it", if link { "link" } else { "monitor" })) }
        let a = actor(id).unwrap();
        if !link {
            a.watchers.push((now, who(at)));
        } else if !a.links.contains(&now) {
            a.links.push(now);
            actor(now).unwrap().links.push(id);
        }
        Ok(())
    }))
}


pub fn own_database(i: i64) {
    me().databases.push(i);
}

/// Who sent the message that this server has now, whether they wait for a reply, and until when.
pub fn who_asks() -> (usize, bool, Option<Instant>) {
    let Some((id, call)) = me().serving else { return (me().id, false, None) };
    if call >= NOBODY { return (id, false, None) }
    (id, true, locked(|_| actor(id).and_then(|a| a.until)))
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

/// Does something that takes long in a thread of its own, so the other actors go on.
pub fn elsewhere<T: Send + 'static>(what: &'static str, f: impl FnOnce() -> T + Send + 'static) -> T {
    handed_in(what, |give| {
        std::thread::spawn(move || give(f()));
    })
}

/// Waits for something that another thread makes. `begin` starts that, and gets what hands it in.
pub fn handed_in<T: Send + 'static>(what: &'static str, begin: impl FnOnce(Box<dyn FnOnce(T) + Send>)) -> T {
    handed_in_until(what, None, begin, || false).unwrap()
}

/// The same, but not for ever. When the time is over, `withdraw` says whether nothing will come
/// any more, and then this gives nothing.
pub fn handed_in_until<T: Send + 'static>(what: &'static str, until: Option<Instant>, begin: impl FnOnce(Box<dyn FnOnce(T) + Send>), withdraw: impl FnOnce() -> bool) -> Option<T> {
    let id = me().id;
    let (number, call) = locked(|w| {
        w.fetching += 1;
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
            world().arrived(id, call, found);
            world().ring();
        }
    }));
    let (mut until, mut withdraw) = (until, Some(withdraw));
    loop {
        let found = locked(|w| {
            let found = actor(id).unwrap().fetched.take();
            if found.is_none() { w.will_wait(until, (what, "")) }
            found
        });
        if let Some(found) = found { return Some(*found.downcast().unwrap()) }
        if is_over(until) {
            until = None;
            if withdraw.take().is_some_and(|w| w()) {
                locked(|w| w.fetching -= 1);
                return None;
            }
            continue;
        }
        pause(Pause::Wait);
    }
}

pub fn fetch(asked: client::Asked) -> Result<client::Page, String> {
    elsewhere("an answer from another server", move || client::send(asked))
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
    locked(|w| {
        let c = w.connections.get_mut(&fd).unwrap();
        (c.socket, c.tls) = (Some(reader), tls);
    });
    me().connections.retain(|c| *c != fd);
    Ok(fd)
}

/// From here on it is closed when the running actor ends.
pub fn own_connection(fd: RawFd) {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let mine = me();
    mine.connections.push(fd);
    let serial = COUNT.fetch_add(1, Ordering::Relaxed);
    // Often something is there already, so the first one just tries.
    let c = Connection { actor: mine.id, serial, is_watched: false, reads: false, writes: false, came: true, ended: false, room: false, http: None, socket: None, tls: None };
    locked(|w| w.connections.insert(fd, c));
}

/// `Ready` comes when there is something to read or to accept.
pub fn await_connection(fd: RawFd) {
    locked(|w| {
        let c = w.connections.get_mut(&fd).unwrap();
        if c.came {
            let id = c.actor;
            actor(id).unwrap().mailbox.push_back(News::Ready);
            return w.tell(id);
        }
        c.reads = true;
        c.watch(fd);
    })
}

impl Connection {
    fn watch(&mut self, fd: RawFd) {
        if !std::mem::replace(&mut self.is_watched, true) { net::watch(fd, self.serial) }
    }
}

/// Whether it is worth to try. What comes from here on is news.
fn may_come(fd: RawFd) -> bool {
    locked(|w| {
        let c = w.connections.get_mut(&fd).unwrap();
        std::mem::replace(&mut c.came, c.ended)
    })
}

fn may_be_more(fd: RawFd) {
    locked(|w| w.connections.get_mut(&fd).unwrap().came = true)
}

/// The next connection. If there can be no more now, that may pass.
pub fn accept(fd: RawFd) -> Option<RawFd> {
    if !may_come(fd) { return None }
    let next = net::accept(fd);
    if !matches!(next, Ok(None)) { may_be_more(fd) }
    next.unwrap_or_else(|_| {
        sleep(100);
        None
    })
}

fn read_piece(fd: RawFd) -> std::io::Result<net::Read> {
    if !may_come(fd) { return Ok(net::Read::Later) }
    let piece = net::read(fd);
    match &piece {
        Ok(net::Read::Later) => {}
        Ok(net::Read::Some(data)) if data.len() < net::PIECE => {}
        _ => may_be_more(fd),
    }
    if let Ok(net::Read::Some(data)) = &piece && let Some(plain) = with_tls(fd, |tls| opened(tls, data)) {
        // It may have something to say about that too.
        write_sealed(fd)?;
        return plain.map(net::Read::Some);
    }
    piece
}

/// Works with the secrets of a connection, if it has some. Only its own actor does.
fn with_tls<T>(fd: RawFd, f: impl FnOnce(&mut rustls::ClientConnection) -> T) -> Option<T> {
    let mut tls = locked(|w| w.connections.get_mut(&fd).unwrap().tls.take())?;
    let out = f(&mut tls);
    locked(|w| w.connections.get_mut(&fd).unwrap().tls = Some(tls));
    Some(out)
}

/// What came in, as the other side wrote it. That can be nothing yet.
fn opened(tls: &mut rustls::ClientConnection, mut data: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::{Error, ErrorKind, Read};
    let mut plain = vec![];
    while !data.is_empty() {
        if tls.read_tls(&mut data)? == 0 { break }
        tls.process_new_packets().map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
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
    with_tls(fd, |tls| while tls.wants_write() && tls.write_tls(&mut out).is_ok() {});
    if out.is_empty() { Ok(()) } else { write_plain(fd, &out) }
}

/// What came in. None if there is nothing yet, and at the end the actor ends too.
pub fn read(fd: RawFd, owner: i64) -> Option<Vec<u8>> {
    match read_piece(fd) {
        Ok(net::Read::Later) => None,
        Ok(net::Read::Some(data)) => Some(data),
        Ok(net::Read::End) => leave(owner, "normal".into()),
        Err(e) => leave(owner, net::reason(&e)),
    }
}

/// Waits until all of it is on its way.
pub fn write(fd: RawFd, data: &[u8], owner: i64) {
    if let Err(e) = write_all(fd, data) { leave(owner, net::reason(&e)) }
}

fn write_all(fd: RawFd, mut data: &[u8]) -> std::io::Result<()> {
    while let Some(n) = with_tls(fd, |tls| std::io::Write::write(&mut tls.writer(), data)) {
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
        let waits = locked(|w| {
            let c = w.connections.get_mut(&fd).unwrap();
            if std::mem::take(&mut c.room) { return false }
            c.writes = true;
            c.watch(fd);
            w.will_wait(None, ("the other side of a connection to read", ""));
            true
        });
        if waits { pause(Pause::Wait) }
    }
}

/// From here on a connection speaks HTTP.
pub fn begin_http(fd: RawFd) {
    net::give_up_on_silence(fd);
    let reader = Box::new(http::Reader::new(http::MOST_BODY));
    locked(|w| w.connections.get_mut(&fd).unwrap().http = Some(reader));
}

/// Works with what is known about the requests of a connection. Only its own actor does,
/// so nobody misses it in the meantime.
fn with_http<T>(fd: RawFd, f: impl FnOnce(&mut http::Reader) -> T) -> T {
    let mut reader = locked(|w| w.connections.get_mut(&fd).unwrap().http.take().unwrap());
    let out = f(&mut reader);
    locked(|w| w.connections.get_mut(&fd).unwrap().http = Some(reader));
    out
}

/// Ends the actor of a connection. Whoever goes away does not have to say why.
pub fn hang_up() -> ! {
    end("normal".into(), false, String::new())
}

/// The next request. None if it is not there yet, and at the end the actor ends too.
pub fn read_request(fd: RawFd) -> Option<http::Request> {
    loop {
        match with_http(fd, |r| r.next()) {
            Ok(Some(request)) => return Some(request),
            Ok(None) => {}
            Err(http::Refusal(status, why)) => if !write_response(fd, status, &[], why.as_bytes()) { hang_up() },
        }
        if with_http(fd, |r| r.take_greeting()) && write_all(fd, b"HTTP/1.1 100 Continue\r\n\r\n").is_err() { hang_up() }
        match read_piece(fd) {
            Ok(net::Read::Later) => return None,
            Ok(net::Read::Some(data)) => with_http(fd, |r| r.add(&data)),
            Ok(net::Read::End) | Err(_) => hang_up(),
        }
    }
}

/// False if the other side is gone.
pub fn write_response(fd: RawFd, status: u16, headers: &[(&str, &str)], body: &[u8]) -> bool {
    let (bytes, is_over) = with_http(fd, |r| (r.answer(status, headers, body), r.is_over));
    if write_all(fd, &bytes).is_err() { return false }
    // Closed at once, the answer could be lost with what was not read yet. So the other
    // side hears the end, and closes.
    if is_over { net::say_end(fd) }
    true
}

pub fn is_stale(fd: RawFd) -> bool {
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
    if write_all(fd, &hello).is_err() { hang_up() }
    let reader = Box::new(websocket::Reader::new(came, websocket::MOST, false));
    locked(|w| {
        let c = w.connections.get_mut(&fd).unwrap();
        (c.http, c.socket) = (None, Some(reader));
    });
    me().connections.retain(|c| *c != fd);
    true
}

pub fn take_over(fd: RawFd) {
    let mine = me();
    mine.connections.push(fd);
    locked(|w| w.connections.get_mut(&fd).unwrap().actor = mine.id);
}

fn with_socket<T>(fd: RawFd, f: impl FnOnce(&mut websocket::Reader) -> T) -> T {
    let mut reader = locked(|w| w.connections.get_mut(&fd).unwrap().socket.take().unwrap());
    let out = f(&mut reader);
    locked(|w| w.connections.get_mut(&fd).unwrap().socket = Some(reader));
    out
}

/// The next text of a WebSocket. None if it is not there yet, and at the end the actor
/// ends too.
pub fn read_socket(fd: RawFd, owner: i64) -> Option<String> {
    use websocket::News::*;
    let send = |data: &[u8]| if let Err(e) = write_frame(fd, data) { leave(owner, net::reason(&e)) };
    loop {
        match with_socket(fd, |r| r.next()) {
            Some(Text(text)) => return Some(text),
            Some(Reply(data)) => {
                send(&data);
                continue;
            }
            Some(Goodbye(data)) => {
                send(&data);
                leave(owner, "normal".into())
            }
            // Closed at once, this could be lost with what was not read yet.
            Some(Mistake(data)) => {
                send(&data);
                say_end(fd);
            }
            None => {}
        }
        match read_piece(fd) {
            Ok(net::Read::Later) => return None,
            Ok(net::Read::Some(data)) => with_socket(fd, |r| r.add(&data)),
            Ok(net::Read::End) => leave(owner, "normal".into()),
            Err(e) => leave(owner, net::reason(&e)),
        }
    }
}

fn write_frame(fd: RawFd, frame: &[u8]) -> std::io::Result<()> {
    if with_socket(fd, |r| r.is_client) { write_all(fd, &websocket::masked(frame)) } else { write_all(fd, frame) }
}

/// Says that nothing more will be sent.
fn say_end(fd: RawFd) {
    with_tls(fd, |tls| tls.send_close_notify());
    let _ = write_sealed(fd);
    net::say_end(fd);
}

/// Sends something over a WebSocket. After the last word nothing goes out any more.
pub fn write_socket(fd: RawFd, data: &[u8], owner: i64, is_last: bool) {
    if with_socket(fd, |r| {
        let was_over = r.is_over;
        r.is_over |= is_last;
        was_over
    }) { return }
    if let Err(e) = write_frame(fd, data) { leave(owner, net::reason(&e)) }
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
    locked(|_| {
        let Some(a) = find(owner).and_then(actor).filter(|a| a.starter as usize == now) else { return };
        let Job::Server(spec) = a.mine.job else { return };
        let boss = actor(now).unwrap();
        let hears = program().specs[spec].handlers.iter().any(|h| h.name == "Down");
        if hears && boss.watchers.iter().all(|w| w.0 != a.mine.id) { boss.watchers.push((a.mine.id, Who::Id(now))) }
    })
}

/// Ends the actor of a connection. What it started for that ends too, after its last
/// message, unless it watches.
pub fn leave(owner: i64, reason: String) -> ! {
    let now = me().id;
    locked(|w| {
        let Some(id) = find(owner) else { return };
        if actor(id).unwrap().starter as usize != now || actor(now).unwrap().watchers.iter().any(|(who, _)| *who == id) { return }
        actor(id).unwrap().mailbox.push_back(News::Stop);
        w.tell(id);
    });
    end(reason, false, String::new())
}

pub fn print(line: &str) {
    locked(|w| {
        if w.over.is_some() { return }
        w.out.extend(line.as_bytes());
        w.out.push(b'\n');
        if w.out.len() > 8192 { w.flush() }
    })
}

/// Writes a text without ending the line, so it has to be seen at once.
pub fn write_out(text: &str) {
    locked(|w| {
        if w.over.is_some() { return }
        w.out.extend(text.as_bytes());
        w.flush();
    })
}

/// Ends the program. The first who does so decides how.
pub fn exit(code: i32) -> ! {
    if locked(|w| w.is_test) { crash("a test cannot end the program") }
    locked(|w| { w.over.get_or_insert((code, String::new())); });
    loop { pause(Pause::Wait) }
}

fn globals() -> &'static mut Vec<AtomicI64> {
    unsafe { &mut *(&raw mut GLOBALS) }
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

// ---- the program as a whole

/// Runs main, or a test, and gives the exit code and what went wrong.
pub fn run(main: Entry, is_test: bool, threads: usize) -> (i32, String) {
    static COUNT: AtomicI64 = AtomicI64::new(0);
    let p = program();
    *globals() = p.globals.iter().map(|_| AtomicI64::new(0)).collect();
    let mut held = lock();
    unsafe {
        WORLD = Box::into_raw(Box::new(World {
            number: COUNT.fetch_add(1, Ordering::Relaxed) as u64, actors: Table::default(), names: p.registries.iter().map(|_| HashMap::new()).collect(),
            ready: VecDeque::new(), timers: BinaryHeap::new(), timer_count: 0, lasting: Heap::new(), fetching: 0, connections: HashMap::new(), news: VecDeque::new(), calm: Instant::now(), ends: VecDeque::new(), turns: 0, looked: (Instant::now(), 0), given_back: 0,
            running: 0, load: 0.0, begun: Instant::now(), napping: 0, idle: 0, watched: false, rung: false, watched_until: None, out: vec![], is_test, over: None,
        }))
    }
    let w = world();
    let id = w.insert("main", None, Job::Main(main), Parcel { words: [].into(), _heap: None }, None, Restart::Never);
    w.start(id);
    let workers: Vec<_> = (0..threads.max(1)).map(|_| std::thread::spawn(work)).collect();
    while w.over.is_none() { held = OVER.wait(held).unwrap_or_else(|e| e.into_inner()) }
    w.flush();
    let over = w.over.clone().unwrap();
    // After main the whole program ends, whatever the others are at.
    drop(held);
    if is_test {
        for t in workers { t.join().ok(); }
    }
    database::close_all();
    if !is_test { return over }
    let _held = lock();
    let mut w = unsafe { Box::from_raw(std::mem::replace(&mut *(&raw mut WORLD), std::ptr::null_mut())) };
    for a in w.actors.iter() { cut_off(a) }
    over
}

/// What every thread does: it runs an actor that is ready, for one turn, and again.
fn work() {
    let mut stacks = Stacks::new();
    let mut held = lock();
    let w = world();
    let mut has_waited = false;
    loop {
        if w.over.is_some() {
            OVER.notify_all();
            BELL.notify_all();
            if w.watched { net::ring() }
            return;
        }
        if !w.ends.is_empty() && w.running == 0 {
            ALONE.set(true);
            w.settle();
            ALONE.set(false);
            continue;
        }
        if w.ends.is_empty() {
            let now = Instant::now();
            w.look_at_timers(now);
            w.look_at_news(now);
            if let Some(id) = w.next(now).and_then(|i| w.ready.remove(i)) {
                let Some(a) = actor(id) else { continue };
                a.is_ready = false;
                let Some(life) = a.life.take() else { continue };
                let weight = a.weight();
                has_waited = false;
                w.running += 1;
                w.load += weight;
                w.begun = now;
                w.turns += 1;
                // The clock takes time too. Those who take turns with each other all get measured,
                // and with a single thread it does not matter.
                let is_measured = w.turns % 7 == 0 && w.running + w.napping + w.idle > 1;
                // One after the other gets up, and only if there is more to do.
                if w.idle + w.napping > 0 && (w.next(now).is_some() || !w.news.is_empty() || !w.watched) { w.ring() }
                // Somebody has to wait for this turn, which may take longer than it mostly does.
                // So whoever watches must not sleep for ever.
                if !w.ready.is_empty() && w.watched && !w.rung && w.watched_until.is_none_or(|t| t > now + 2 * GLANCE) {
                    w.rung = true;
                    net::ring();
                }
                let mine: *mut Mine = &mut *a.mine;
                drop(held);
                LOCKED.set(1); // with the one below
                WAITED.set(Duration::ZERO);
                let (out, life) = resume(mine, life, &mut stacks);
                let measured = is_measured.then(|| (now.elapsed(), LOCKING * LOCKED.get() + WAITED.get()));
                held = lock();
                w.running -= 1;
                w.load = if w.running == 0 { 0.0 } else { w.load - weight };
                let a = actor(id).unwrap();
                if let Some((took, locking)) = measured { a.effort = (a.effort.0 * 0.75 + locking.as_secs_f32(), a.effort.1 * 0.75 + took.as_secs_f32()) }
                a.life = Some(life);
                match out {
                    Pause::Turn => w.is_now_ready(id),
                    Pause::Wait | Pause::Rest => {
                        a.asleep = true;
                        if a.woken { w.wake(id); }
                    }
                    Pause::End { reason, failed, place } => {
                        a.mine.is_done = true;
                        a.life = Some(stacks.keep(a.life.take().unwrap()));
                        let end = End { id, life: a.lives, reason, failed, place };
                        if w.takes_others_along(id, failed) { w.ends.push_back(end) } else { w.ended(end) }
                    }
                }
                continue;
            }
        }
        w.flush();
        if w.running == 0 && w.is_stuck() { continue }
        // To sleep and to be woken takes longer than most turns, so it waits a little first.
        if w.running > 0 && !std::mem::replace(&mut has_waited, true) {
            w.napping += 1;
            drop(held);
            let start = Instant::now();
            let is_called = || CALLS.load(Ordering::Relaxed) > 0 && CALLS.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1)).is_ok();
            while !is_called() && start.elapsed() < NAP { std::hint::spin_loop() }
            held = lock();
            w.napping -= 1;
            // One of those that were called may have got up by itself.
            if CALLS.load(Ordering::Relaxed) > w.napping { CALLS.store(w.napping, Ordering::Relaxed) }
            continue;
        }
        let next = w.timers.peek().map(|t| t.0.0.saturating_duration_since(Instant::now()));
        let next = if w.running > 0 { Some(next.map_or(GLANCE, |t| t.min(GLANCE))) } else { next };
        w.idle += 1;
        if w.watched {
            // Who watches may have begun before there was this timer.
            if let Some(t) = w.timers.peek() && w.watched_until.is_none_or(|until| t.0.0 < until) && !std::mem::replace(&mut w.rung, true) { net::ring() }
            held = BELL.wait(held).unwrap_or_else(|e| e.into_inner());
        } else {
            w.watched = true;
            let (is_quiet, look) = w.is_quiet();
            let next = next.into_iter().chain(look).min();
            w.watched_until = next.map(|t| Instant::now() + t);
            drop(held);
            if is_quiet { give_back() }
            let mut news = vec![];
            net::wait(next, |n| news.push(n));
            held = lock();
            (w.watched, w.rung) = (false, false);
            w.news.extend(news);
        }
        w.idle -= 1;
    }
}

/// The allocator keeps what was freed for the next time, so after a rush a program would
/// hold on to all of it.
fn give_back() {
    stack::cool();
    #[cfg(target_env = "gnu")]
    unsafe { libc::malloc_trim(0) };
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
            Coroutine::with_stack(stack, move |yielder: &Yielder<(), Pause>, ()| live(yielder, limit))
        })
    }

    fn give_back(&mut self, mut stack: Standing) {
        if self.ready.len() < AT_HAND { self.ready.push(stack) } else { unsafe { stack.force_reset() } }
    }

    /// Takes the stack of an actor that ended. What stands on it is not needed again.
    fn keep(&mut self, life: Life) -> Life {
        if let Life::Stands(mut stack) = life {
            unsafe { stack.force_reset() }
            if self.empty.len() < AT_HAND { self.empty.push(stack.into_stack()) }
        }
        Life::Rests
    }
}

impl Drop for Stacks {
    fn drop(&mut self) {
        for s in &mut self.ready { unsafe { s.force_reset() } }
    }
}

/// Lets an actor go on until it pauses.
fn resume(mine: *mut Mine, life: Life, stacks: &mut Stacks) -> (Pause, Life) {
    let mut life = match life {
        Life::Stands(life) => life,
        Life::Rests => stacks.take(),
    };
    let heap = unsafe {
        (*mine).ctx.fuel = FUEL;
        &raw mut (*mine).heap
    };
    let before = (use_heap(heap), become_(mine));
    let out = life.resume(());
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

/// What stands at the bottom of every stack. Whenever a server rests, the next actor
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
                    (program().constants)(c, std::ptr::null());
                    main(c, std::ptr::null())
                });
            }
            Job::Task | Job::Errand => {
                // It never starts again, so it can have the memory that its function came in.
                if let Some(heap) = mine.args._heap.take() { mine.heap = *heap }
                let f = mine.args.words[0];
                (program().invoke)(c, &f);
            }
            Job::Deputy(t) => {
                if let Some(heap) = mine.args._heap.take() { mine.heap = *heap }
                let f = mine.args.words[0];
                let value = (program().invoke)(c, &f);
                if let Some((caller, reply)) = answer_with(t, value) { locked(|w| w.answer(caller, reply)) }
            }
            Job::Server(spec) => {
                serve(spec);
                mine.large = None;
                yielder.suspend(Pause::Rest);
                continue;
            }
            Job::Super(_) => unreachable!(),
        }
        end("normal".into(), false, String::new())
    }
}

/// Throws away a life, wherever it stands.
fn cut_off(a: &mut Actor) {
    if let Some(Life::Stands(mut life)) = a.life.take() { unsafe { life.force_reset() } }
    (a.mine.large, a.mine.is_large) = (None, false);
    a.mine.files.take().into_iter().for_each(world::forget);
    a.mine.databases.take().into_iter().for_each(database::forget);
    a.mine.receipt = false;
    for fd in a.mine.connections.take() {
        if !unsafe { WORLD }.is_null() { world().connections.remove(&fd); }
        net::close(fd);
    }
    a.mine.later.clear();
    a.mine.heap = Heap::new();
    (a.waits, a.asleep) = (None, false);
}

impl World {
    fn flush(&mut self) {
        if self.out.is_empty() { return }
        std::io::stdout().write_all(&self.out).ok();
        std::io::stdout().flush().ok();
        self.out.clear();
    }

    fn say(&mut self, line: String) {
        self.flush();
        log::crash(&line);
    }

    fn set_alarm(&mut self, at: Instant, what: Alarm) {
        self.timer_count += 1;
        self.timers.push(Reverse(Timer(at, self.timer_count, what)));
    }

    fn insert(&mut self, name: &'static str, place: Option<Place>, job: Job, args: Parcel, parent: Option<usize>, restart: Restart) -> usize {
        let id = self.actors.count;
        if let Some((reg, name)) = &place { self.names[*reg].insert(name.clone(), id); }
        let mine = Box::new(Mine {
            id, job, place, args, given: [].into(), ctx: Ctx { stack_limit: 0, fuel: 0, state: std::ptr::null_mut(), place: 0 }, heap: Heap::new(), state: [].into(),
            next: vec![], yielder: std::ptr::null(), later: vec![], files: Rare::default(), databases: Rare::default(), connections: Rare::default(), receipt: false, serving: None, ending: None, crash: None, large: None, is_large: false, has_begun: false, is_done: false,
        });
        self.actors.push(Box::new(Actor {
            name, parent, restart, joined: false, starter: 0, effort: (0.0, 0.0), mine, life: None, lives: 0, is_ready: false, dormant: false, waits: None, asleep: false,
            woken: false, until: None, alarm: None, mailbox: VecDeque::new(), senders: Rare::default(), calls: 0, reply: None, errands: None, fetched: None,
            watchers: Rare::default(), links: Rare::default(), children: Rare::default(), recent: Rare::default(),
        }));
        id
    }

    fn add(&mut self, plan: Plan, place: Option<Place>, parent: Option<usize>, restart: Restart) -> usize {
        let spec = &program().specs[plan.spec];
        let job = if spec.sup.is_some() { Job::Super(plan.spec) } else { Job::Server(plan.spec) };
        let id = self.insert(&spec.name, place, job, plan.args, parent, restart);
        actor(id).unwrap().starter = me().id as u32;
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
            self.names[*reg].insert(name.clone(), id);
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
        if let Job::Server(spec) = job {
            let spec = &program().specs[spec];
            let slots = spec.params.len() + spec.state.len();
            a.mine.state = vec![0; slots].into();
            a.mine.next.clear();
        }
        let mine = &mut *a.mine;
        mine.ctx.state = mine.state.as_mut_ptr();
        (mine.ending, mine.crash, mine.has_begun, mine.is_done) = (None, None, false, false);
        a.lives += 1;
        a.life = Some(Life::Rests);
        self.is_now_ready(id);
    }

    fn is_now_ready(&mut self, id: usize) {
        let a = actor(id).unwrap();
        if !std::mem::replace(&mut a.is_ready, true) { self.ready.push_back(id) }
    }

    /// Where in the queue the next one is that may run now: mostly the first. While the lock
    /// can take no more of its kind, one close behind it that hardly needs it goes first.
    fn next(&self, now: Instant) -> Option<usize> {
        const CLOSE: usize = 8;
        if self.running == 0 || now.saturating_duration_since(self.begun) > LONG { return (!self.ready.is_empty()).then_some(0) }
        self.ready.iter().take(CLOSE).position(|id| self.load + actor(*id).map_or(0.0, |a| a.weight()) <= MOST)
    }

    /// Whether somebody else should run now.
    fn is_wanted(&self) -> bool {
        !self.ready.is_empty() || !self.news.is_empty() || (!self.out.is_empty() || !self.connections.is_empty() && !self.watched) && self.calm.elapsed() > SLICE || !self.ends.is_empty() || self.over.is_some() || self.timers.peek().is_some_and(|t| t.0.0 <= Instant::now())
    }

    /// Says what the running actor is going to wait for. Whatever wakes it from here on
    /// counts, also before it is asleep.
    fn will_wait(&mut self, until: Option<Instant>, what: Wait) {
        let id = me().id;
        let a = actor(id).unwrap();
        a.woken = false;
        a.waits = Some(what);
        a.until = until;
        if let Some(at) = until && a.alarm.is_none_or(|old| old > at) {
            a.alarm = Some(at);
            self.set_alarm(at, Alarm::Look(id));
        }
    }

    /// Gives whether it waited.
    fn wake(&mut self, id: usize) -> bool {
        let Some(a) = actor(id) else { return false };
        a.woken = true;
        let waited = a.waits.is_some();
        if std::mem::take(&mut a.asleep) {
            a.waits = None;
            self.is_now_ready(id);
        }
        waited
    }

    /// Something is in the mailbox. One that waits for an answer is not disturbed.
    fn tell(&mut self, id: usize) {
        if actor(id).is_some_and(|a| !a.asleep || a.waits.is_some_and(|w| w.0 == WORK || w.0 == NEWS)) { self.wake(id); }
    }

    fn answer(&mut self, (id, call): (usize, u64), reply: Reply) {
        let Some(a) = actor(id) else { return };
        if call == RECEIPT {
            a.mailbox.push_back(News::Ready);
            return self.tell(id);
        }
        if a.calls != call { return }
        a.reply = Some(reply);
        self.wake(id);
    }

    /// Keeps what came out of a task for whoever started it.
    fn errand_ended(&mut self, id: usize, found: Result<Parcel, String>) {
        let starter = actor(id).unwrap().starter as usize;
        let Some(a) = actor(starter) else { return };
        let Some(e) = a.errands.as_mut().and_then(|all| all.get_mut(&id)).filter(|e| e.is_none()) else { return };
        *e = Some(found);
        if !a.asleep || a.waits.is_some_and(|w| w.0 == TASK) { self.wake(starter); }
    }

    /// Whether it got quiet after a rush, for whoever has nothing to do. If that is not
    /// clear yet, it also says when to look again.
    fn is_quiet(&mut self) -> (bool, Option<Duration>) {
        const WHILE: Duration = Duration::from_secs(1);
        if self.turns - self.given_back < QUIET { return (false, None) }
        let (at, turns) = self.looked;
        let time = at.elapsed();
        if time < WHILE { return (false, Some(WHILE - time)) }
        self.looked = (Instant::now(), self.turns);
        if self.turns - turns >= QUIET { return (false, Some(WHILE)) }
        self.given_back = self.turns;
        (true, None)
    }

    /// Somebody without work should look for some.
    fn ring(&mut self) {
        if CALLS.load(Ordering::Relaxed) < self.napping {
            CALLS.fetch_add(1, Ordering::Relaxed);
        } else if self.idle > self.watched as usize {
            BELL.notify_one();
        } else if self.watched && !std::mem::replace(&mut self.rung, true) {
            net::ring();
        }
    }

    /// What is begun gets done first: news waits until nothing else is ready, and then one
    /// after the other gets heard. So a server with many connections works on few at a
    /// time, whose memory is at hand. But nobody who computes for long keeps news away.
    fn look_at_news(&mut self, now: Instant) {
        let is_calm = self.ready.is_empty();
        if !is_calm && now.saturating_duration_since(self.calm) <= SLICE { return }
        self.calm = now;
        // What was printed should not wait for long either.
        if !is_calm { self.flush() }
        if !is_calm && !self.watched && !self.connections.is_empty() {
            let news = &mut self.news;
            net::wait(Some(Duration::ZERO), |n| news.push_back(n));
        }
        while !is_calm || self.ready.is_empty() {
            let Some(n) = self.news.pop_front() else { return };
            // It may be closed by now.
            let Some(c) = self.connections.get_mut(&n.fd).filter(|c| c.serial == n.serial) else { continue };
            c.came |= n.came;
            c.ended |= n.ended;
            c.room |= n.room;
            let (reads, writes, id) = (c.reads && c.came, c.writes && c.room, c.actor);
            c.reads &= !reads;
            c.writes &= !writes;
            if reads {
                actor(id).unwrap().mailbox.push_back(News::Ready);
                self.tell(id);
            }
            if writes { self.wake(id); }
        }
    }

    fn look_at_timers(&mut self, now: Instant) {
        while self.timers.peek().is_some_and(|t| t.0.0 <= now) {
            let Reverse(Timer(_, _, what)) = self.timers.pop().unwrap();
            match what {
                Alarm::Look(id) => {
                    let Some(a) = actor(id) else { continue };
                    a.alarm = None;
                    if a.waits.is_none() { continue }
                    match a.until {
                        Some(at) if at <= now => { self.wake(id); }
                        // It waits for something else by now, and longer.
                        Some(at) => {
                            a.alarm = Some(at);
                            self.set_alarm(at, Alarm::Look(id));
                        }
                        None => {}
                    }
                }
                Alarm::Send(to, m) => {
                    let Some(id) = find_who(&to) else { continue };
                    if !is_one_of(kind_of(actor(id).unwrap().mine.job), m.spec as usize) { continue }
                    let a = actor(id).unwrap();
                    if a.mailbox.len() < MAILBOX {
                        a.mailbox.push_back(News::Message(m));
                        self.tell(id);
                    } else {
                        self.set_alarm(now + Duration::from_millis(1), Alarm::Send(to, m));
                    }
                }
            }
        }
    }

    /// This may be before the actor is asleep, or after it started again.
    fn arrived(&mut self, id: usize, call: u64, found: Box<dyn Any + Send>) {
        self.fetching -= 1;
        if let Some(a) = actor(id) && a.calls == call {
            a.fetched = Some(found);
            self.wake(id);
        }
    }

    /// Nothing runs and nothing is ready. If nothing can ever come, the program is over.
    fn is_stuck(&mut self) -> bool {
        // A main that sleeps for ever is a service, until somebody stops it.
        if !self.timers.is_empty() || self.fetching > 0 || !self.connections.is_empty() || actor(0).is_some_and(|a| a.waits.is_some_and(|w| w.0 == "the end of time")) { return false }
        let mut report = String::from("deadlock: every task is waiting and nothing can wake them");
        for a in self.actors.iter() {
            if let Some((what, whom)) = a.waits.filter(|w| w.0 != WORK) { write!(report, "\n  {} waits for {what}{whom}", a.name).unwrap() }
        }
        self.over = Some((1, report));
        true
    }

    // ---- ends, and what follows

    /// Whether this end is also that of others.
    fn takes_others_along(&self, id: usize, failed: bool) -> bool {
        let a = actor(id).unwrap();
        if matches!(a.mine.job, Job::Main(_)) || failed && matches!(a.mine.job, Job::Task) { return false } // the program is over
        if !a.links.is_empty() || a.has_tasks() { return true }
        let Some(b) = a.parent.and_then(actor).filter(|_| starts_again(a.restart, failed)) else { return false };
        let sup = supervises(b);
        sup.strategy != "one" || b.recent.iter().filter(|t| t.elapsed() < Duration::from_millis(sup.per)).count() >= sup.count
    }

    /// Looks after those ends, as no actor runs.
    fn settle(&mut self) {
        while let Some(end) = self.ends.pop_front() {
            // An end before this one may have been its own already.
            if self.over.is_none() && actor(end.id).is_some_and(|a| a.lives == end.life && a.life.is_some()) { self.ended(end) }
        }
    }

    /// An actor ended by itself or crashed.
    fn ended(&mut self, End { id, reason, failed, place, .. }: End) {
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
                self.errand_ended(id, Err(if failed { format!("a task crashed: {reason}") } else { "the task stopped before it was done".into() }));
            }
            Job::Main(_) if !failed => return self.over = Some((0, String::new())),
            Job::Main(_) | Job::Task if failed => {
                let place = if place.is_empty() { place } else { format!("\n  at {place}") };
                return self.over = Some((1, format!("{} crashed: {reason}{place}", a.name)));
            }
            _ => {}
        }
        let place = if place.is_empty() { place } else { format!(" {place}") };
        let mut news = vec![(id, reason, failed)];
        let Some(boss) = a.parent else {
            if failed { self.report(id, &news[0].1, &place) }
            return self.finish(news, &[id]);
        };
        if !starts_again(a.restart, failed) {
            if failed { self.report(id, &news[0].1, &place) }
            if a.joined { actor(boss).unwrap().children.retain(|c| *c != id) }
            return self.finish(news, &[id]);
        }
        let b = actor(boss).unwrap();
        let sup = supervises(b);
        b.recent.retain(|t| t.elapsed() < Duration::from_millis(sup.per));
        let verb = if failed { "crashed: " } else { "stopped" };
        let what = format!("{verb}{}", if failed { &news[0].1 } else { "" });
        if b.recent.len() >= sup.count {
            let line = format!("[{} {what}. {} gives up]{place}", a.name, b.name);
            self.say(line);
            self.stop_children(boss, &mut news);
            self.finish(news, &[]);
            let reason = format!("its actors ended more than {} times in {} ms", sup.count, sup.per);
            return self.ended(End { id: boss, life: 0, reason, failed: true, place: String::new() });
        }
        b.recent.push(Instant::now());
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
        self.say(format!("[{} {what}. {} restarted {who}]{place}", a.name, b.name));
        starting.iter().for_each(|c| self.start(*c));
        self.finish(news, &gone);
    }

    fn report(&mut self, id: usize, reason: &str, place: &str) {
        self.say(format!("[{} crashed: {reason}. Stopped]{place}", actor(id).unwrap().name));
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
        let Some(Life::Stands(mut life)) = a.life.take() else { return cut_off(a) };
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
            let how = match (failed, reason.as_str()) {
                (true, _) => format!("crashed while answering: {reason}"),
                (_, "shutdown") => "was shut down before it answered".into(),
                _ => "stopped before it answered".into(),
            };
            let (caller, watchers, links) = (a.mine.serving.take(), a.watchers.take(), a.links.take());
            if let Some(c) = caller { self.answer(c, Reply::Failed(format!("{name} {how}"))) }
            if gone.contains(id) || matches!(a.mine.job, Job::Errand) { self.gone(*id, &format!("{name} {how}"), true) }
            for (watcher, who) in watchers {
                if let Some(w) = actor(watcher) {
                    w.mailbox.push_back(News::Down { who, kind, reason: reason.clone() });
                    self.tell(watcher);
                }
            }
            for l in links {
                if let Some(l) = actor(l).filter(|l| !l.links.is_empty()) { l.links.retain(|x| x != id) }
                if *failed || reason == "shutdown" {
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
            self.ended(End { id, life: 0, reason, failed: true, place: String::new() });
        }
    }

    /// Nobody will start it again.
    fn gone(&mut self, id: usize, how: &str, may_return: bool) {
        for c in actor(id).unwrap().children.clone() {
            if actor(c).is_some() { self.gone(c, how, false) }
        }
        let mut a = self.actors.place(id).take().unwrap();
        if let Some((reg, name)) = &a.mine.place && !a.dormant { self.names[*reg].remove(name); }
        let stays = may_return && a.parent.is_some() && !a.joined;
        for m in a.mailbox.drain(..) {
            if let News::Message(Message { caller: Some(c), .. }) = m { self.answer(c, Reply::Failed(how.into())) }
        }
        a.senders.take().into_iter().for_each(|s| { self.wake(s); });
        if stays {
            a.dormant = true;
            *self.actors.place(id) = Some(a);
        } else {
            self.actors.close(id);
        }
    }
}

impl Actor {
    /// What it counts for among those that run.
    fn weight(&self) -> f32 {
        let load = if self.effort.1 > 0.0 { (self.effort.0 / self.effort.1).min(1.0) } else { 0.0 };
        if load < LIGHT { 0.0 } else { load }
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
