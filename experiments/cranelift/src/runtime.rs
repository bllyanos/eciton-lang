//! Actors on one thread. Each has a stack of its own, so it can be interrupted,
//! left where it stands, or run out of stack without anybody else noticing.

use corosensei::stack::{DefaultStack, Stack};
use corosensei::{Coroutine, CoroutineResult, Yielder};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::time::{Duration, Instant};

/// How many calls and loop turns an actor gets before the next one runs.
const FUEL: i64 = 20_000;
const MAILBOX: usize = 16;
const STACK: usize = 16 << 20; // only what is used takes memory
const RESERVE: usize = 128 << 10; // for functions of the runtime itself

/// What compiled code reads directly. The offsets are in codegen.rs.
#[repr(C)]
pub struct Ctx {
    pub stack_limit: usize,
    pub fuel: i64,
    pub state: *mut i64,
    pub next: *mut i64,
    id: usize,
}

pub type Entry = extern "C" fn(*mut Ctx, *const i64) -> i64;

pub struct Server {
    pub name: String,
    pub slots: usize,
    pub init: Entry,
    pub handlers: Vec<Entry>,
}

enum Pause {
    Turn,
    Wait(&'static str),
    Crash(String),
}

enum Message {
    Handle { tag: usize, args: Vec<i64>, caller: Option<usize> },
    Down { who: usize, reason: String },
}

enum Reply {
    Value(i64),
    Failed(String),
}

type Life = Coroutine<(), Pause, (), DefaultStack>;

struct Actor {
    name: String,
    server: Option<usize>, // None for main
    args: Vec<i64>,
    parent: Option<usize>, // the supervisor
    restart: i64,          // 0 always, 1 on_crash, 2 never
    life: Option<Life>,
    ctx: Box<Ctx>,
    state: Vec<i64>,
    next: Vec<i64>,
    yielder: *const Yielder<(), Pause>,
    mailbox: VecDeque<Message>,
    caller: Option<usize>, // whom the running handler answers
    reply: Option<Reply>,
    senders: Vec<usize>,
    watchers: Vec<(usize, usize)>, // who watches, and by which address
    waits: Option<&'static str>,
    alive: bool,
}

struct Supervisor {
    name: String,
    children: Vec<usize>,
    recent: Vec<Instant>,
}

#[derive(Default)]
pub struct World {
    pub servers: Vec<Server>,
    pub registries: Vec<String>,
    pub supervisors: Vec<String>,
    actors: Vec<Actor>,
    running: Vec<Supervisor>,
    ready: VecDeque<usize>,
    /// An address is an index here, so two are equal if registry and name are.
    addresses: Vec<(usize, String)>,
    known: HashMap<(usize, String), usize>,
    holders: HashMap<usize, usize>,
    planned: Vec<usize>, // children of the supervisor that is being started
    out: Vec<u8>,
}

static mut WORLD: *mut World = std::ptr::null_mut();

/// There is one thread, and no reference is kept while another actor runs.
#[allow(static_mut_refs)]
fn world() -> &'static mut World {
    unsafe { &mut *WORLD }
}

fn pause(ctx: *mut Ctx, why: Pause) {
    let id = unsafe { (*ctx).id };
    let yielder = world().actors[id].yielder;
    unsafe { (*yielder).suspend(why) };
}

fn wait(ctx: *mut Ctx, what: &'static str) {
    pause(ctx, Pause::Wait(what));
}

fn crash(ctx: *mut Ctx, message: String) -> ! {
    pause(ctx, Pause::Crash(message));
    unreachable!("a crashed actor never runs again")
}

pub fn string(s: String) -> i64 {
    // Nothing frees memory in this experiment.
    Box::into_raw(Box::new(s)) as i64
}

fn text(p: i64) -> &'static str {
    unsafe { &*(p as *const String) }
}

impl World {
    pub fn run(self, main: Entry) -> i32 {
        // Never dropped: actors that still run are cut off with the process.
        unsafe { WORLD = Box::leak(Box::new(self)) };
        let w = world();
        let id = w.add("main".into(), None, vec![], None, 0);
        w.start(id, Some(main));
        let code = w.schedule();
        w.flush();
        code
    }

    fn flush(&mut self) {
        std::io::stdout().write_all(&self.out).ok();
        self.out.clear();
    }

    fn say(&mut self, line: String) {
        self.flush();
        eprintln!("{line}");
    }

    fn add(&mut self, name: String, server: Option<usize>, args: Vec<i64>, parent: Option<usize>, restart: i64) -> usize {
        let id = self.actors.len();
        let ctx = Box::new(Ctx { stack_limit: 0, fuel: 0, state: std::ptr::null_mut(), next: std::ptr::null_mut(), id });
        self.actors.push(Actor {
            name, server, args, parent, restart, ctx, life: None, state: vec![], next: vec![], yielder: std::ptr::null(),
            mailbox: VecDeque::new(), caller: None, reply: None, senders: vec![], watchers: vec![], waits: None, alive: true,
        });
        id
    }

    fn start(&mut self, id: usize, main: Option<Entry>) {
        let stack = DefaultStack::new(STACK).expect("no memory for a stack");
        let slots = self.actors[id].server.map_or(0, |s| self.servers[s].slots);
        let a = &mut self.actors[id];
        a.state = vec![0; slots];
        a.next = vec![0; slots];
        a.ctx.stack_limit = stack.limit().get() + RESERVE;
        a.ctx.state = a.state.as_mut_ptr();
        a.ctx.next = a.next.as_mut_ptr();
        let ctx: *mut Ctx = &mut *a.ctx;
        a.life = Some(Coroutine::with_stack(stack, move |yielder: &Yielder<(), Pause>, ()| {
            world().actors[id].yielder = yielder;
            match main {
                Some(main) => {
                    main(ctx, std::ptr::null());
                }
                None => serve(ctx, id),
            }
        }));
        self.ready.push_back(id);
    }

    fn wake(&mut self, id: usize) {
        if self.actors[id].waits.take().is_some() {
            self.ready.push_back(id);
        }
    }

    fn schedule(&mut self) -> i32 {
        while let Some(id) = self.ready.pop_front() {
            let Some(mut life) = self.actors[id].life.take() else { continue };
            self.actors[id].ctx.fuel = FUEL;
            let result = life.resume(());
            match result {
                CoroutineResult::Yield(Pause::Turn) => {
                    self.actors[id].life = Some(life);
                    self.ready.push_back(id);
                }
                CoroutineResult::Yield(Pause::Wait(what)) => {
                    self.actors[id].life = Some(life);
                    self.actors[id].waits = Some(what);
                }
                CoroutineResult::Yield(Pause::Crash(message)) => {
                    // The stack is thrown away as it is. Compiled code has nothing to clean up.
                    unsafe { life.force_reset() };
                    if id == 0 {
                        self.say(format!("main crashed: {message}"));
                        return 1;
                    }
                    self.ended(id, message);
                }
                CoroutineResult::Return(()) => return 0, // only main returns
            }
        }
        let waiting: Vec<String> = self.actors.iter().filter(|a| a.alive)
            .filter_map(|a| a.waits.filter(|w| *w != "work").map(|w| format!("\n  {} waits for {w}", a.name))).collect();
        self.say(format!("deadlock: every task is waiting and nothing can wake them{}", waiting.concat()));
        1
    }

    fn ended(&mut self, id: usize, reason: String) {
        let caller = self.actors[id].caller.take();
        let watchers = std::mem::take(&mut self.actors[id].watchers);
        let name = self.actors[id].name.clone();
        let again = self.actors[id].restart != 2;
        match self.actors[id].parent {
            Some(sup) if again => {
                let s = &mut self.running[sup];
                let boss = s.name.clone();
                s.recent.retain(|at| at.elapsed() < Duration::from_secs(5));
                if s.recent.len() < 3 {
                    s.recent.push(Instant::now());
                    self.say(format!("[{name} crashed: {reason}. {boss} restarted it]"));
                    self.start(id, None);
                } else {
                    let children = s.children.clone();
                    self.say(format!("[{name} crashed: {reason}. {boss} gives up]"));
                    children.into_iter().for_each(|c| self.gone(c));
                }
            }
            _ => {
                self.say(format!("[{name} crashed: {reason}. Stopped]"));
                self.gone(id);
            }
        }
        if let Some(c) = caller {
            self.answer(c, Reply::Failed(format!("{name} crashed while answering: {reason}")));
        }
        for (watcher, who) in watchers {
            self.actors[watcher].mailbox.push_back(Message::Down { who, reason: reason.clone() });
            self.wake(watcher);
        }
    }

    /// Ends an actor wherever it stands, also in the middle of a loop.
    fn gone(&mut self, id: usize) {
        let a = &mut self.actors[id];
        a.alive = false;
        if let Some(mut life) = a.life.take() {
            unsafe { life.force_reset() };
        }
        let name = a.name.clone();
        let senders = std::mem::take(&mut a.senders);
        let callers: Vec<usize> = a.mailbox.drain(..).filter_map(|m| if let Message::Handle { caller, .. } = m { caller } else { None }).chain(a.caller.take()).collect();
        self.holders.retain(|_, holder| *holder != id);
        senders.into_iter().for_each(|s| self.wake(s));
        for c in callers {
            self.answer(c, Reply::Failed(format!("{name} stopped before it answered")));
        }
    }

    fn answer(&mut self, caller: usize, reply: Reply) {
        self.actors[caller].reply = Some(reply);
        self.wake(caller);
    }

    fn show(&self, address: usize) -> String {
        let (reg, name) = &self.addresses[address];
        format!("{}({name:?})", self.registries[*reg])
    }

    fn format(&self, kind: i64, v: i64) -> String {
        match kind {
            0 => v.to_string(),
            1 => (v != 0).to_string(),
            2 => text(v).to_string(),
            _ => self.show(v as usize),
        }
    }
}

fn next_message(ctx: *mut Ctx, id: usize, what: &'static str) -> Message {
    loop {
        if let Some(m) = world().actors[id].mailbox.pop_front() {
            if let Some(sender) = world().actors[id].senders.pop() {
                world().wake(sender);
            }
            return m;
        }
        wait(ctx, what);
    }
}

fn serve(ctx: *mut Ctx, id: usize) {
    let server = world().actors[id].server.unwrap();
    let init = world().servers[server].init;
    let args = world().actors[id].args.as_ptr();
    init(ctx, args);
    loop {
        // News for a server needs a `cast Down`, which this experiment does not have.
        let Message::Handle { tag, args, caller } = next_message(ctx, id, "work") else { continue };
        let a = &mut world().actors[id];
        a.caller = caller;
        a.next.copy_from_slice(&a.state);
        let handler = world().servers[server].handlers[tag];
        let value = handler(ctx, args.as_ptr());
        let a = &mut world().actors[id];
        a.state.copy_from_slice(&a.next);
        if let Some(c) = a.caller.take() {
            world().answer(c, Reply::Value(value));
        }
    }
}

// ---- called by compiled code

extern "C" fn turn(ctx: *mut Ctx) {
    pause(ctx, Pause::Turn);
}

extern "C" fn overflow(ctx: *mut Ctx) {
    crash(ctx, "stack overflow".into());
}

extern "C" fn fail(ctx: *mut Ctx, code: i64) {
    crash(ctx, ["a number got too big for Int", "division by zero", "no version or branch fits"][code as usize].into());
}

extern "C" fn panic_with(ctx: *mut Ctx, message: i64) {
    crash(ctx, text(message).into());
}

extern "C" fn print(_: *mut Ctx, kind: i64, v: i64, last: i64) {
    let w = world();
    let s = w.format(kind, v);
    w.out.extend(s.as_bytes());
    w.out.push(if last != 0 { b'\n' } else { b' ' });
    if last != 0 && w.out.len() > 8192 {
        w.flush();
    }
}

extern "C" fn to_text(_: *mut Ctx, kind: i64, v: i64) -> i64 {
    string(world().format(kind, v))
}

extern "C" fn concat(_: *mut Ctx, a: i64, b: i64) -> i64 {
    string([text(a), text(b)].concat())
}

extern "C" fn same_text(_: *mut Ctx, a: i64, b: i64) -> i64 {
    (text(a) == text(b)) as i64
}

extern "C" fn address(ctx: *mut Ctx, reg: i64, name: i64) -> i64 {
    let w = world();
    let name = text(name);
    if name.is_empty() {
        crash(ctx, format!("a name in `{}` cannot be empty", w.registries[reg as usize]));
    }
    let key = (reg as usize, name.to_string());
    if let Some(&at) = w.known.get(&key) {
        return at as i64;
    }
    w.addresses.push(key.clone());
    w.known.insert(key, w.addresses.len() - 1);
    w.addresses.len() as i64 - 1
}

/// Registers an actor for the supervisor that is started next, or starts it if restart is -1.
extern "C" fn actor(ctx: *mut Ctx, server: i64, at: i64, args: *const i64, n: i64, restart: i64) -> i64 {
    let w = world();
    let args = unsafe { std::slice::from_raw_parts(args, n as usize) }.to_vec();
    let name = w.servers[server as usize].name.clone();
    if let Some(&holder) = w.holders.get(&(at as usize)) {
        let message = format!("{} is already registered as {}", w.actors[holder].name, w.show(at as usize));
        crash(ctx, message);
    }
    let id = w.add(name, Some(server as usize), args, None, restart);
    w.holders.insert(at as usize, id);
    if restart < 0 { w.start(id, None) } else { w.planned.push(id) }
    at
}

extern "C" fn supervisor(_: *mut Ctx, sup: i64) -> i64 {
    let w = world();
    let children = std::mem::take(&mut w.planned);
    let at = w.running.len();
    w.running.push(Supervisor { name: w.supervisors[sup as usize].clone(), children: children.clone(), recent: vec![] });
    for id in children {
        w.actors[id].parent = Some(at);
        w.start(id, None);
    }
    0
}

/// Puts a message in a mailbox and waits while it is full. False if nobody is there.
fn deliver(ctx: *mut Ctx, at: i64, tag: i64, args: *const i64, n: i64, caller: Option<usize>) -> bool {
    let args = unsafe { std::slice::from_raw_parts(args, n as usize) }.to_vec();
    loop {
        let w = world();
        let Some(&id) = w.holders.get(&(at as usize)) else { return false };
        if w.actors[id].mailbox.len() < MAILBOX {
            w.actors[id].mailbox.push_back(Message::Handle { tag: tag as usize, args, caller });
            // One that waits for an answer is not disturbed by other messages.
            if w.actors[id].waits == Some("work") {
                w.wake(id);
            }
            return true;
        }
        w.actors[id].senders.push(unsafe { (*ctx).id });
        wait(ctx, "room in a mailbox");
    }
}

extern "C" fn send(ctx: *mut Ctx, at: i64, tag: i64, args: *const i64, n: i64) {
    deliver(ctx, at, tag, args, n, None);
}

extern "C" fn ask(ctx: *mut Ctx, at: i64, tag: i64, args: *const i64, n: i64) -> i64 {
    let me = unsafe { (*ctx).id };
    if world().holders.get(&(at as usize)) == Some(&me) {
        crash(ctx, "an actor that waits for its own reply would wait forever".into());
    }
    if !deliver(ctx, at, tag, args, n, Some(me)) {
        crash(ctx, format!("nobody is registered as {}", world().show(at as usize)));
    }
    loop {
        match world().actors[me].reply.take() {
            Some(Reply::Value(v)) => return v,
            Some(Reply::Failed(why)) => crash(ctx, why),
            None => wait(ctx, "an answer"),
        }
    }
}

extern "C" fn monitor(ctx: *mut Ctx, at: i64) {
    let me = unsafe { (*ctx).id };
    match world().holders.get(&(at as usize)) {
        Some(&id) => world().actors[id].watchers.push((me, at as usize)),
        None => crash(ctx, format!("nobody is registered as {}", world().show(at as usize))),
    }
}

/// Waits for a Down and writes who and why.
extern "C" fn receive(ctx: *mut Ctx, out: *mut i64) {
    let me = unsafe { (*ctx).id };
    loop {
        if let Message::Down { who, reason } = next_message(ctx, me, "a message") {
            unsafe {
                *out = who as i64;
                *out.add(1) = string(reason);
            }
            return;
        }
    }
}

/// Name, address, number of arguments after the context, and whether there is a result.
pub fn functions() -> Vec<(&'static str, *const u8, usize, bool)> {
    vec![
        ("turn", turn as *const u8, 0, false),
        ("overflow", overflow as *const u8, 0, false),
        ("fail", fail as *const u8, 1, false),
        ("panic", panic_with as *const u8, 1, false),
        ("print", print as *const u8, 3, false),
        ("to_text", to_text as *const u8, 2, true),
        ("concat", concat as *const u8, 2, true),
        ("same_text", same_text as *const u8, 2, true),
        ("address", address as *const u8, 2, true),
        ("actor", actor as *const u8, 5, true),
        ("supervisor", supervisor as *const u8, 1, true),
        ("send", send as *const u8, 4, false),
        ("ask", ask as *const u8, 4, true),
        ("monitor", monitor as *const u8, 1, false),
        ("receive", receive as *const u8, 1, false),
    ]
}
