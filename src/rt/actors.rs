//! Actors on one thread. Each has a stack and a heap of its own, so it can be
//! interrupted, thrown away where it stands, or run out of stack without anybody
//! else noticing.

use crate::rt::heap::*;
use crate::rt::stack::Own;
use crate::rt::values::{self, copy, release, ty};
use crate::rt::{text, world};
use corosensei::{Coroutine, CoroutineResult, Yielder};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::fmt::Write as _;
use std::io::Write;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How many calls and loop turns an actor gets before the next one runs.
const FUEL: i64 = 20_000;
const MAILBOX: usize = 16;
/// How long a call waits, unless it says otherwise.
const PATIENCE: i64 = 5000;
/// For functions of the runtime itself, and what was put off after an overflow.
const RESERVE: usize = 512 << 10;
pub const FOR_EVER: i64 = i64::MAX;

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
    pub down: bool,
    pub params: Vec<usize>,
    pub ret: usize,
    pub run: Entry,
}

pub struct Super {
    pub strategy: String,
    pub count: usize,
    pub per: u64,
}

pub struct Spec {
    pub name: String,
    pub params: Vec<usize>,
    pub state: Vec<usize>,
    pub init: Entry, // not for supervisors
    pub handlers: Vec<Handler>,
    pub sup: Option<Super>,
}

/// What a compiled program is made of.
pub struct Program {
    pub specs: Vec<Spec>,
    pub registries: Vec<String>,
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
    End { reason: String, failed: bool, place: String },
}

type Life = Coroutine<(), Pause, (), Own>;

#[derive(Clone, Copy, PartialEq)]
pub enum Restart {
    Always,
    OnCrash,
    Never,
}

/// An actor that is about to start, with its arguments in the heap for messages.
pub struct Plan {
    pub spec: usize,
    pub args: Vec<i64>,
    pub children: Vec<(Plan, Option<Place>, Restart)>,
}

/// A name in a registry.
pub type Place = (usize, String);

#[derive(Clone, Copy)]
enum Job {
    Main(Entry),
    Task(i64), // a function in the heap for messages
    Server(usize),
    Super(usize),
}

struct Message {
    spec: usize, // whom it is for
    tag: usize,
    args: Vec<i64>, // in the heap for messages
    caller: Option<(usize, u64)>,
}

enum News {
    Message(Message),
    Down { who: Who, reason: String },
}

/// An address outside of any heap.
#[derive(Clone, PartialEq)]
pub enum Who {
    Name(Place),
    Id(usize),
}

enum Reply {
    Value(i64), // in the heap of the one that asked
    Failed(String),
}

struct Actor {
    name: String,
    place: Option<Place>,
    job: Job,
    args: Vec<i64>,
    // Whoever decides about it, and how.
    parent: Option<usize>,
    restart: Restart,
    joined: bool, // later on, with `under`
    // Its life.
    life: Option<Life>,
    ctx: Box<Ctx>,
    heap: Box<Heap>,
    state: Vec<i64>,
    next: Vec<Option<i64>>,
    yielder: *const Yielder<(), Pause>,
    later: Vec<i64>, // functions that were put off
    files: Vec<i64>,
    ending: Option<(String, bool)>,
    crash: Option<(String, String)>,
    dormant: bool, // it only starts again along with its supervisor
    // What it waits for.
    waits: Option<String>,
    until: Option<Instant>,
    alarm: Option<Instant>, // when a timer looks at it
    // Messages.
    mailbox: VecDeque<News>,
    senders: VecDeque<usize>, // they wait for room
    serving: Option<(usize, u64)>,
    calls: u64,
    reply: Option<Reply>,
    fetched: Option<Result<(i64, String), String>>,
    // Who else cares.
    watchers: Vec<(usize, Who)>,
    links: Vec<usize>,
    // Only for supervisors.
    children: Vec<usize>,
    recent: Vec<Instant>,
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

type Fetched = (usize, Result<(i64, String), String>);

pub struct World {
    actors: Vec<Option<Box<Actor>>>,
    now: usize, // who runs
    names: Vec<HashMap<String, usize>>,
    ready: VecDeque<usize>,
    timers: BinaryHeap<Reverse<Timer>>,
    timer_count: u64,
    pub globals: Vec<i64>,
    lasting: Heap,
    messages: Heap,
    fetching: usize,
    fetches: (mpsc::Sender<Fetched>, mpsc::Receiver<Fetched>),
    out: Vec<u8>,
    is_test: bool,
    over: Option<(i32, String)>,
}

static mut WORLD: *mut World = std::ptr::null_mut();

/// There is one thread, and nothing is kept from here while another actor runs.
pub fn world() -> &'static mut World {
    unsafe { &mut *WORLD }
}

fn me() -> &'static mut Actor {
    let w = world();
    w.actors[w.now].as_mut().unwrap()
}

/// Whether it is there, and not only waits for its supervisor to start again.
fn awake(id: usize) -> bool {
    actor(id).is_some_and(|a| !a.dormant)
}

fn actor(id: usize) -> Option<&'static mut Actor> {
    world().actors[id].as_deref_mut()
}

pub fn ctx() -> &'static mut Ctx {
    &mut me().ctx
}

// ---- what a running actor does

fn pause(why: Pause) {
    let yielder = me().yielder;
    unsafe { (*yielder).suspend(why) };
    if me().ending.is_some() { give_up() }
}

/// It was told to end: what it put off still runs, and then it is gone.
fn give_up() -> ! {
    let (reason, failed) = me().ending.take().unwrap();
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
        me().crash = Some((message.into(), place));
        ctx().stack_limit -= RESERVE / 2; // there has to be room again for what was put off
    }
    run_later(0);
    let (reason, place) = me().crash.take().unwrap(); // the first one counts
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

/// For functions of the runtime that go deep into a value.
pub fn check_stack() {
    let here = 0u8;
    if !unsafe { WORLD }.is_null() && (&raw const here as usize) < ctx().stack_limit - RESERVE / 4 { crash("stack overflow") }
}

pub extern "C" fn turn() {
    me().ctx.fuel = FUEL;
    if world().ready.is_empty() && world().timers.is_empty() && world().fetching == 0 { return }
    pause(Pause::Turn);
}

fn wait(until: Option<Instant>, what: String) {
    let a = me();
    a.waits = Some(what);
    a.until = until;
    if let Some(at) = until && a.alarm.is_none_or(|old| old > at) {
        a.alarm = Some(at);
        let id = world().now;
        world().set_alarm(at, Alarm::Look(id));
    }
    pause(Pause::Wait);
}

fn moment(ms: i64) -> Option<Instant> {
    Instant::now().checked_add(Duration::from_millis(ms.max(0) as u64)).filter(|_| ms < FOR_EVER / 1_000_000)
}

fn is_over(until: Option<Instant>) -> bool {
    until.is_some_and(|t| Instant::now() >= t)
}

pub fn sleep(ms: i64) {
    let until = moment(ms);
    if until.is_none() && world().is_test && world().now == 0 { crash("this test would sleep forever") }
    while !is_over(until) { wait(until, "the end of time".into()) }
}

// ---- addresses

/// An address: the registry and the name, or -1 and a number.
pub fn address(who: &Who) -> i64 {
    let w = new(Kind::Address, program().address, 0, 24);
    let (reg, id, name) = match who {
        Who::Name((reg, name)) => (*reg as i64, 0, text::make(name)),
        Who::Id(id) => (-1, *id as i64, text::make("")),
    };
    set(w, 0, reg);
    set(w, 1, id);
    set(w, 2, name);
    w
}

/// Takes the name.
pub fn address_at(reg: i64, name: i64) -> i64 {
    if text::str(name).is_empty() { crash(format!("a name in `{}` cannot be empty", program().registries[reg as usize])) }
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
    show_who(&who(w), out);
}

fn show_who(who: &Who, out: &mut String) {
    match who {
        Who::Name((reg, name)) => {
            write!(out, "{}(", program().registries[*reg]).unwrap();
            values::quote(name, out);
            out.push(')');
        }
        Who::Id(id) => write!(out, "{}#{id}", world().actors[*id].as_ref().map_or("an actor", |a| &a.name)).unwrap(),
    }
}

fn shown(who: &Who) -> String {
    let mut out = String::new();
    show_who(who, &mut out);
    out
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

fn must_find(w: i64) -> usize {
    find(w).unwrap_or_else(|| crash(format!("nobody is registered as {}", shown(&who(w)))))
}

pub fn own_address() -> i64 {
    address(&me().place.clone().map_or(Who::Id(world().now), Who::Name))
}

pub fn alive(w: i64) -> bool {
    find(w).is_some()
}

pub fn registered(reg: usize) -> Vec<i64> {
    let mut all: Vec<(usize, String)> = world().names[reg].iter().map(|(name, id)| (*id, name.clone())).collect();
    all.sort();
    all.into_iter().map(|(_, name)| address(&Who::Name((reg, name)))).collect()
}

// ---- messages

fn pack(params: &[usize], args: &[i64]) -> Vec<i64> {
    with_heap(&mut world().messages, || args.iter().zip(params).map(|(v, t)| copy(*v, *t)).collect())
}

fn throw_away(params: &[usize], args: &[i64]) {
    with_heap(&mut world().messages, || args.iter().zip(params).for_each(|(v, t)| if ty(*t).counted { release(*v) }))
}

fn handler(spec: usize, tag: usize) -> &'static Handler {
    &program().specs[spec].handlers[tag]
}

impl Message {
    fn drop_parts(&self) {
        throw_away(&handler(self.spec, self.tag).params, &self.args);
    }
}

enum Sent {
    Yes,
    Nobody,
    TooLate,
}

/// Puts a message into a mailbox, and waits while that is full. The arguments stay with the sender.
fn deliver(to: i64, spec: usize, tag: usize, args: &[i64], caller: Option<(usize, u64)>, until: Option<Instant>) -> Sent {
    loop {
        let Some(id) = find(to) else { return Sent::Nobody };
        let a = actor(id).unwrap();
        if a.mailbox.len() < MAILBOX {
            let args = pack(&handler(spec, tag).params, args);
            a.mailbox.push_back(News::Message(Message { spec, tag, args, caller }));
            world().tell(id);
            return Sent::Yes;
        }
        if is_over(until) { return Sent::TooLate }
        a.senders.push_back(world().now);
        let name = a.name.clone();
        wait(until, format!("room in the mailbox of {name}"));
    }
}

/// Everything here is borrowed.
pub fn send(to: i64, spec: usize, tag: usize, args: &[i64], delay: i64) {
    if delay <= 0 {
        deliver(to, spec, tag, args, None, None);
    } else if let Some(at) = moment(delay) {
        let args = pack(&handler(spec, tag).params, args);
        world().set_alarm(at, Alarm::Send(who(to), Message { spec, tag, args, caller: None }));
    }
}

pub fn ask(to: i64, spec: usize, tag: usize, args: &[i64], limit: Option<i64>) -> i64 {
    let id = must_find(to);
    let now = world().now;
    if id == now { crash("an actor that waits for its own reply would wait forever") }
    let limit = limit.unwrap_or(PATIENCE);
    let until = moment(limit);
    let name = actor(id).unwrap().name.clone();
    me().calls += 1;
    me().reply = None;
    match deliver(to, spec, tag, args, Some((now, me().calls)), until) {
        Sent::Yes => {}
        Sent::Nobody => crash(format!("{name} has stopped")),
        Sent::TooLate => crash(format!("{name} did not answer within {limit} ms")),
    }
    loop {
        match me().reply.take() {
            Some(Reply::Value(v)) => return v,
            Some(Reply::Failed(why)) => crash(why),
            None if is_over(until) => {
                me().calls += 1; // an answer that still comes is for nobody
                crash(format!("{name} did not answer within {limit} ms"))
            }
            None => wait(until, format!("an answer from {name}")),
        }
    }
}

fn next_news(until: Option<Instant>, what: &str) -> Option<News> {
    loop {
        let a = me();
        if let Some(m) = a.mailbox.pop_front() {
            if let Some(sender) = a.senders.pop_front() { world().wake(sender) }
            return Some(m);
        }
        if is_over(until) { return None }
        wait(until, what.into());
    }
}

/// Waits for the end of an actor that is watched. 0 if none came in time.
pub fn receive(limit: i64) -> i64 {
    match next_news(moment(limit), "a message") {
        Some(News::Down { who, reason }) => {
            let w = new(Kind::Parts, program().down, 0, 16);
            set(w, 0, address(&who));
            set(w, 1, text::make(&reason));
            w
        }
        _ => 0,
    }
}

const WORK: &str = "work";

fn serve(spec: usize) {
    let spec = &program().specs[spec];
    let a = me();
    let c: *mut Ctx = &mut *a.ctx;
    for (i, t) in spec.params.iter().enumerate() { a.state[i] = copy(a.args[i], *t) }
    (spec.init)(c, std::ptr::null());
    loop {
        let (h, args, caller) = match next_news(None, WORK).unwrap() {
            News::Message(m) => {
                let h = &spec.handlers[m.tag];
                let args: Vec<i64> = m.args.iter().zip(&h.params).map(|(v, t)| copy(*v, *t)).collect();
                m.drop_parts();
                (h, args, m.caller)
            }
            News::Down { who, reason } => {
                let Some(h) = spec.handlers.iter().find(|h| h.down) else { continue };
                (h, vec![address(&who), text::make(&reason)], None)
            }
        };
        me().serving = caller;
        let value = (h.run)(c, args.as_ptr());
        let a = me();
        let params = spec.params.len();
        for (i, next) in a.next.iter_mut().enumerate() {
            if let Some(v) = next.take() {
                if ty(spec.state[i - params]).counted { release(a.state[i]) }
                a.state[i] = v;
            }
        }
        if let Some((id, call)) = a.serving.take() { world().answer(id, call, value, h.ret) }
        if ty(h.ret).counted { release(value) }
    }
}

/// The state after this message. Takes the value.
pub extern "C" fn next_state(i: i64, v: i64) {
    let a = me();
    if let Some(old) = a.next[i as usize].replace(v) {
        let Job::Server(spec) = a.job else { unreachable!() };
        let spec = &program().specs[spec];
        if ty(spec.state[i as usize - spec.params.len()]).counted { release(old) }
    }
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
    let w = world();
    let boss = under.map(must_find);
    if let Some(b) = boss && !matches!(actor(b).unwrap().job, Job::Super(_)) {
        crash(format!("{} is not a supervisor", actor(b).unwrap().name));
    }
    // Either all names are free, or nobody starts.
    let mut wanted = vec![];
    collect(&plan, &at, &mut wanted);
    for (i, (reg, name)) in wanted.iter().enumerate() {
        let taken = w.names[*reg].get(name).map(|id| actor(*id).unwrap().name.clone())
            .or_else(|| wanted[..i].contains(&(*reg, name.clone())).then(|| "another actor".into()));
        if let Some(holder) = taken { crash(format!("{holder} is already registered as {}", shown(&Who::Name((*reg, name.clone()))))) }
    }
    let id = w.add(plan, at.clone(), boss, Restart::OnCrash);
    if let Some(b) = boss {
        actor(id).unwrap().joined = true;
        actor(b).unwrap().children.push(id);
    }
    w.start(id);
    address(&at.map_or(Who::Id(id), Who::Name))
}

fn collect(plan: &Plan, at: &Option<Place>, out: &mut Vec<Place>) {
    out.extend(at.clone());
    plan.children.iter().for_each(|(p, at, _)| collect(p, at, out));
}

/// Runs a function on its own. Takes it.
pub fn spawn_function(f: i64, name: &str) -> i64 {
    let w = world();
    let theirs = with_heap(&mut w.messages, || copy(f, head(f).ty as usize));
    release(f);
    let id = w.insert(name.into(), None, Job::Task(theirs), vec![], None, Restart::Never);
    w.start(id);
    address(&Who::Id(id))
}

pub fn watch(at: i64, link: bool) {
    let id = must_find(at);
    let now = world().now;
    if id == now { crash(format!("`{}` needs another actor, not the one that runs it", if link { "link" } else { "monitor" })) }
    let a = actor(id).unwrap();
    if !link { return a.watchers.push((now, who(at))) }
    if !a.links.contains(&now) {
        a.links.push(now);
        me().links.push(id);
    }
}

pub fn owns_file(i: i64) {
    me().files.push(i);
}

pub fn fetch(url: &str) -> Result<(i64, String), String> {
    let w = world();
    let (id, url, sender) = (w.now, url.to_string(), w.fetches.0.clone());
    w.fetching += 1;
    std::thread::spawn(move || sender.send((id, world::fetch(&url))));
    loop {
        if let Some(r) = me().fetched.take() { return r }
        wait(None, "a page".into());
    }
}

pub fn print(line: &str) {
    let w = world();
    w.out.extend(line.as_bytes());
    w.out.push(b'\n');
    if w.out.len() > 8192 { w.flush() }
}

/// Keeps a constant. Takes the value.
pub fn set_global(i: usize, v: i64) {
    let w = world();
    let t = program().globals[i];
    w.globals[i] = with_heap(&mut w.lasting, || values::copy_forever(v, t));
    if ty(t).counted { release(v) }
}

// ---- the program as a whole

/// Runs main, or a test, and gives the exit code and what went wrong.
pub fn run(main: Entry, is_test: bool) -> (i32, String) {
    let p = program();
    let mut own = World {
        actors: vec![], now: 0, names: p.registries.iter().map(|_| HashMap::new()).collect(), ready: VecDeque::new(),
        timers: BinaryHeap::new(), timer_count: 0, globals: vec![0; p.globals.len()], lasting: Heap::new(), messages: Heap::new(),
        fetching: 0, fetches: mpsc::channel(), out: vec![], is_test, over: None,
    };
    unsafe { WORLD = &mut own }
    let w = world();
    let id = w.insert("main".into(), None, Job::Main(main), vec![], None, Restart::Never);
    w.start(id);
    let over = loop {
        if let Some(over) = w.over.take() { break over }
        w.step();
    };
    w.flush();
    for a in w.actors.iter_mut().flatten() { cut_off(a) }
    unsafe { WORLD = std::ptr::null_mut() }
    over
}

/// Throws away a life, wherever it stands.
fn cut_off(a: &mut Actor) {
    if let Some(mut life) = a.life.take() { unsafe { life.force_reset() } }
    a.files.drain(..).for_each(world::forget);
    a.later.clear();
    *a.heap = Heap::new();
}

impl World {
    pub fn flush(&mut self) {
        std::io::stdout().write_all(&self.out).ok();
        std::io::stdout().flush().ok();
        self.out.clear();
    }

    fn say(&mut self, line: String) {
        self.flush();
        eprintln!("{line}");
    }

    fn set_alarm(&mut self, at: Instant, what: Alarm) {
        self.timer_count += 1;
        self.timers.push(Reverse(Timer(at, self.timer_count, what)));
    }

    fn insert(&mut self, name: String, place: Option<Place>, job: Job, args: Vec<i64>, parent: Option<usize>, restart: Restart) -> usize {
        let id = self.actors.len();
        if let Some((reg, name)) = &place { self.names[*reg].insert(name.clone(), id); }
        self.actors.push(Some(Box::new(Actor {
            name, place, job, args, parent, restart, joined: false, life: None,
            ctx: Box::new(Ctx { stack_limit: 0, fuel: 0, state: std::ptr::null_mut(), place: 0 }),
            heap: Box::new(Heap::new()), state: vec![], next: vec![], yielder: std::ptr::null(), later: vec![], files: vec![], ending: None, crash: None, dormant: false,
            waits: None, until: None, alarm: None, mailbox: VecDeque::new(), senders: VecDeque::new(), serving: None, calls: 0,
            reply: None, fetched: None, watchers: vec![], links: vec![], children: vec![], recent: vec![],
        })));
        id
    }

    fn add(&mut self, plan: Plan, place: Option<Place>, parent: Option<usize>, restart: Restart) -> usize {
        let spec = &program().specs[plan.spec];
        let job = if spec.sup.is_some() { Job::Super(plan.spec) } else { Job::Server(plan.spec) };
        let id = self.insert(spec.name.clone(), place, job, plan.args, parent, restart);
        let children = plan.children.into_iter().map(|(p, at, restart)| self.add(p, at, Some(id), restart)).collect();
        actor(id).unwrap().children = children;
        id
    }

    fn start(&mut self, id: usize) {
        let a = actor(id).unwrap();
        a.waits = None;
        if std::mem::take(&mut a.dormant) && let Some((reg, name)) = &a.place {
            // Somebody else may have its name by now.
            if self.names[*reg].contains_key(name) { return a.dormant = true }
            self.names[*reg].insert(name.clone(), id);
        }
        let job = a.job;
        if let Job::Super(_) = job {
            a.recent.clear();
            // Those who joined its last life do not come back.
            let (joined, own): (Vec<usize>, Vec<usize>) = a.children.iter().partition(|c| actor(**c).is_none_or(|a| a.joined));
            a.children = own.clone();
            joined.into_iter().filter(|c| awake(*c)).for_each(|c| self.gone(c, "stopped before it answered", false));
            return own.into_iter().for_each(|c| self.start(c));
        }
        if let Job::Server(spec) = job {
            let spec = &program().specs[spec];
            let slots = spec.params.len() + spec.state.len();
            a.state = vec![0; slots];
            a.next = vec![None; slots];
        }
        let stack = Own::new();
        a.ctx.stack_limit = corosensei::stack::Stack::limit(&stack).get() + RESERVE;
        a.ctx.state = a.state.as_mut_ptr();
        a.ending = None;
        a.crash = None;
        a.life = Some(Coroutine::with_stack(stack, move |yielder: &Yielder<(), Pause>, ()| {
            me().yielder = yielder;
            let c: *mut Ctx = ctx();
            match job {
                Job::Main(main) => {
                    (program().constants)(c, std::ptr::null());
                    main(c, std::ptr::null());
                }
                Job::Task(f) => {
                    let f = copy(f, head(f).ty as usize);
                    (program().invoke)(c, &f);
                }
                Job::Server(spec) => serve(spec),
                Job::Super(_) => unreachable!(),
            }
            end("normal".into(), false, String::new())
        }));
        self.ready.push_back(id);
    }

    fn wake(&mut self, id: usize) {
        if let Some(a) = actor(id) && a.waits.take().is_some() { self.ready.push_back(id) }
    }

    /// Something is in the mailbox. One that waits for an answer is not disturbed.
    fn tell(&mut self, id: usize) {
        if actor(id).is_some_and(|a| a.waits.as_deref().is_some_and(|w| w == WORK || w == "a message")) { self.wake(id) }
    }

    fn answer(&mut self, id: usize, call: u64, value: i64, t: usize) {
        let Some(a) = actor(id) else { return };
        if a.calls != call { return }
        a.reply = Some(Reply::Value(with_heap(&mut *a.heap, || copy(value, t))));
        self.wake(id);
    }

    fn refuse(&mut self, (id, call): (usize, u64), why: String) {
        let Some(a) = actor(id) else { return };
        if a.calls != call { return }
        a.reply = Some(Reply::Failed(why));
        self.wake(id);
    }

    /// Runs the next actor, or waits until there is one.
    fn step(&mut self) {
        if !self.timers.is_empty() { self.look_at_timers() }
        while let Ok(page) = self.fetches.1.try_recv() { self.arrived(page) }
        let Some(id) = self.ready.pop_front() else { return self.idle() };
        if actor(id).is_none_or(|a| a.life.is_none()) { return }
        self.resume(id);
    }

    fn resume(&mut self, id: usize) {
        self.now = id;
        let a = actor(id).unwrap();
        a.ctx.fuel = FUEL;
        let mut life = a.life.take().unwrap();
        let before = use_heap(&mut *a.heap);
        let out = life.resume(());
        use_heap(before);
        actor(id).unwrap().life = Some(life);
        match out {
            CoroutineResult::Yield(Pause::Turn) => self.ready.push_back(id),
            CoroutineResult::Yield(Pause::Wait) => {}
            CoroutineResult::Yield(Pause::End { reason, failed, place }) => self.ended(id, reason, failed, place),
            CoroutineResult::Return(()) => unreachable!(),
        }
    }

    fn look_at_timers(&mut self) {
        let now = Instant::now();
        while self.timers.peek().is_some_and(|t| t.0.0 <= now) {
            let Reverse(Timer(_, _, what)) = self.timers.pop().unwrap();
            match what {
                Alarm::Look(id) => {
                    let Some(a) = actor(id) else { continue };
                    a.alarm = None;
                    if a.waits.is_none() { continue }
                    match a.until {
                        Some(at) if at <= now => self.wake(id),
                        // It waits for something else by now, and longer.
                        Some(at) => {
                            a.alarm = Some(at);
                            self.set_alarm(at, Alarm::Look(id));
                        }
                        None => {}
                    }
                }
                Alarm::Send(to, m) => {
                    let Some(id) = find_who(&to) else {
                        m.drop_parts();
                        continue;
                    };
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

    fn arrived(&mut self, (id, page): Fetched) {
        self.fetching -= 1;
        if let Some(a) = actor(id) && a.waits.as_deref() == Some("a page") {
            a.fetched = Some(page);
            self.wake(id);
        }
    }

    fn idle(&mut self) {
        self.flush();
        let next = self.timers.peek().map(|t| t.0.0.saturating_duration_since(Instant::now()));
        if self.fetching > 0 {
            let page = match next {
                Some(time) => self.fetches.1.recv_timeout(time).ok(),
                None => self.fetches.1.recv().ok(),
            };
            page.into_iter().for_each(|p| self.arrived(p));
        } else if let Some(time) = next {
            std::thread::sleep(time);
        } else if actor(0).is_some_and(|a| a.waits.as_deref() == Some("the end of time")) {
            std::thread::park(); // a service, until somebody stops it
        } else {
            let mut report = String::from("deadlock: every task is waiting and nothing can wake them");
            for a in self.actors.iter().flatten() {
                if let Some(what) = a.waits.as_ref().filter(|w| *w != WORK) { write!(report, "\n  {} waits for {what}", a.name).unwrap() }
            }
            self.over = Some((1, report));
        }
    }

    // ---- ends, and what follows

    /// An actor ended by itself or crashed.
    fn ended(&mut self, id: usize, reason: String, failed: bool, place: String) {
        let a = actor(id).unwrap();
        cut_off(a);
        a.waits = None;
        match a.job {
            Job::Main(_) if !failed => return self.over = Some((0, String::new())),
            Job::Main(_) | Job::Task(_) if failed => {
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
        let again = |r: Restart, failed: bool| r == Restart::Always || r == Restart::OnCrash && failed;
        if !again(a.restart, failed) {
            if failed { self.report(id, &news[0].1, &place) }
            if a.joined { actor(boss).unwrap().children.retain(|c| *c != id) }
            return self.finish(news, &[id]);
        }
        let b = actor(boss).unwrap();
        let Job::Super(spec) = b.job else { unreachable!() };
        let sup = program().specs[spec].sup.as_ref().unwrap();
        b.recent.retain(|t| t.elapsed() < Duration::from_millis(sup.per));
        let verb = if failed { "crashed: " } else { "stopped" };
        let what = format!("{verb}{}", if failed { &news[0].1 } else { "" });
        if b.recent.len() >= sup.count {
            let line = format!("[{} {what}. {} gives up]{place}", a.name, b.name);
            self.say(line);
            self.stop_children(boss, &mut news);
            self.finish(news, &[]);
            return self.ended(boss, format!("its actors ended more than {} times in {} ms", sup.count, sup.per), true, String::new());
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
        let names: Vec<&str> = starting.iter().map(|c| &*actor(*c).unwrap().name).collect();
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
        if a.later.is_empty() || a.life.is_none() { cut_off(a) } else { self.last_words(id, "shutdown".into(), false) }
        actor(id).unwrap().waits = None;
        news.push((id, "shutdown".into(), false));
    }

    fn last_words(&mut self, id: usize, reason: String, failed: bool) {
        let a = actor(id).unwrap();
        a.ending = Some((reason, failed));
        let mut life = a.life.take().unwrap();
        let before = (use_heap(&mut *a.heap), std::mem::replace(&mut self.now, id));
        for _ in 0..1000 {
            actor(id).unwrap().ctx.fuel = FUEL;
            // Whoever waits for something here is not waited for.
            if !matches!(life.resume(()), CoroutineResult::Yield(Pause::Turn)) { break }
        }
        use_heap(before.0);
        self.now = before.1;
        let a = actor(id).unwrap();
        a.life = Some(life);
        cut_off(a);
    }

    fn stop_children(&mut self, id: usize, news: &mut Vec<(usize, String, bool)>) {
        for c in actor(id).unwrap().children.clone().into_iter().rev() {
            if awake(c) { self.shut_down(c, news) }
        }
    }

    /// Tells everybody how lives ended, after it is clear what follows, so whoever
    /// hears it can already reach the next life.
    fn finish(&mut self, news: Vec<(usize, String, bool)>, gone: &[usize]) {
        let mut linked = vec![];
        for (id, reason, failed) in &news {
            let a = actor(*id).unwrap();
            let name = a.name.clone();
            let how = match (failed, reason.as_str()) {
                (true, _) => format!("crashed while answering: {reason}"),
                (_, "shutdown") => "was shut down before it answered".into(),
                _ => "stopped before it answered".into(),
            };
            let (caller, watchers, links) = (a.serving.take(), std::mem::take(&mut a.watchers), std::mem::take(&mut a.links));
            if let Some(c) = caller { self.refuse(c, format!("{name} {how}")) }
            if gone.contains(id) { self.gone(*id, &format!("{name} {how}"), true) }
            for (watcher, who) in watchers {
                if let Some(w) = actor(watcher) {
                    w.mailbox.push_back(News::Down { who, reason: reason.clone() });
                    self.tell(watcher);
                }
            }
            for l in links {
                if let Some(l) = actor(l) { l.links.retain(|x| x != id) }
                if *failed || reason == "shutdown" {
                    let why = if *failed { format!("crashed: {reason}") } else { "was shut down".into() };
                    linked.push((l, format!("its link {name} {why}")));
                }
            }
        }
        for (id, reason) in linked {
            if self.over.is_some() || actor(id).is_none_or(|a| a.dormant || a.life.is_none() && !matches!(a.job, Job::Super(_))) { continue }
            let mut news = vec![];
            self.stop_children(id, &mut news);
            self.finish(news, &[]);
            if actor(id).unwrap().life.is_some() { self.last_words(id, reason.clone(), true) }
            self.ended(id, reason, true, String::new());
        }
    }

    /// Nobody will start it again.
    fn gone(&mut self, id: usize, how: &str, may_return: bool) {
        for c in actor(id).unwrap().children.clone() {
            if actor(c).is_some() { self.gone(c, how, false) }
        }
        let mut a = self.actors[id].take().unwrap();
        if let Some((reg, name)) = &a.place && !a.dormant { self.names[*reg].remove(name); }
        let stays = may_return && a.parent.is_some() && !a.joined;
        match a.job {
            Job::Server(spec) | Job::Super(spec) => {
                let spec = &program().specs[spec];
                if !stays { throw_away(&spec.params, &a.args) }
                for m in a.mailbox.drain(..) {
                    if let News::Message(m) = &m {
                        m.drop_parts();
                        if let Some(c) = m.caller { self.refuse(c, how.into()) }
                    }
                }
            }
            Job::Task(f) => with_heap(&mut self.messages, || release(f)),
            Job::Main(_) => {}
        }
        a.senders.drain(..).for_each(|s| self.wake(s));
        if stays {
            a.dormant = true;
            self.actors[id] = Some(a);
        }
    }
}
