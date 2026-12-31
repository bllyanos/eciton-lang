//! Actors on other nodes, after the clusters of Erlang. An actor there has a number here too: the place of its
//! node in `NODES` stands in the upper bits. So an address works the same wherever it leads, and whoever only
//! looks among the actors of this node does not find it.
//!
//! Two nodes have one connection (`Link`), with a thread that writes and one that reads. What is sent arrives
//! once or not at all, and in order. If the connection ends, everybody who waits for the other side hears it:
//! calls fail, whoever monitors gets `Down`, and the names over there are free.
//!
//! All nodes know all names (`NAMES`). Whoever wants a new one asks one node, which is the same for all that see
//! the same nodes, so two never get it. While the net is torn apart they can, and then the older one stays.
//!
//! Locks are taken in this order: the world (`shared` or `locked`), `NAMES`, those of a link. Whoever holds one of
//! them does not ask for the world any more, and nobody waits for the net with any of them.

use super::*;
use crate::rt::dial;
use crate::rt::nodes::{Key, Meeting, Problem};
use crate::rt::wire::{self, put_bytes, put_number, Bad, Reader, Res};
use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::{OnceLock, RwLock};

const SHIFT: u32 = 44;
/// An actor that nobody ever was.
const NOBODY_THERE: usize = (1 << SHIFT) - 2;
/// Changes whenever nodes would not understand each other any more.
const VERSION: u64 = 2;
/// A node says something at least this often, and is lost if nothing comes for so long.
const BEAT: Duration = Duration::from_secs(5);
const LOST: Duration = Duration::from_secs(15);
/// So many messages may be on their way to one actor, or in front of it. Then whoever sends more waits.
const WINDOW: u32 = 256;
/// The same for all that goes to a node, in bytes.
const MOST_UNSENT: usize = 16 << 20;
/// Nobody holds a name that they asked for and then did not take.
const RESERVED_FOR: Duration = Duration::from_secs(2);
/// Whoever wants a name of which only others know that it is taken waits so long for the news.
const NEWS_OF_NAMES: Duration = Duration::from_secs(20);

pub const NO_NAME: &str = "another node has its name for longer";

// What a frame begins with.
const PING: u8 = 0;
const CAST: u8 = 1;
const CALL: u8 = 2;
const REPLY: u8 = 3;
const ROOM: u8 = 4;
const RECEIPT_FOR: u8 = 5;
const WATCH: u8 = 6;
const DOWN: u8 = 7;
const NAMED: u8 = 8;
const UNNAMED: u8 = 9;
const CLAIM: u8 = 10;
const KIND: u8 = 11;
const READY: u8 = 12;
const BYE: u8 = 13;
const PONG: u8 = 14;
const LISTENS: u8 = 15;
const LEAVES: u8 = 16;
const TOPIC: u8 = 17;

// What a reply is.
const FAILED: u8 = 0;
const VALUE: u8 = 1;
const PLAIN: u8 = 2;

// What becomes of a name that somebody wants.
const GRANTED: i64 = 0;
const TAKEN: i64 = 1;
const LATER: i64 = 2;

/// Another node, or one that somebody spoke of. Stays, as there are addresses that lead there.
struct Node {
    slot: usize,
    uid: u128, // anew each time that it starts
    name: String,
    link: Mutex<Option<Arc<Link>>>,
}

/// In the order of their places, which begin at 1.
static NODES: RwLock<Vec<&'static Node>> = RwLock::new(vec![]);

struct Here {
    name: String,
    port: u16,
    strict: bool,
    observes: bool, // it only looks, so nobody counts it
    key: Key,
    shapes: Vec<Shapes>, // by spec
}

static HERE: OnceLock<Here> = OnceLock::new();
static JOINED: AtomicBool = AtomicBool::new(false);
/// The actor of the library that hears when nodes come and go.
static HUB: AtomicUsize = AtomicUsize::new(NOBODY_THERE);

fn uid() -> u128 {
    static UID: LazyLock<u128> = LazyLock::new(|| u128::from_le_bytes(system::random_bytes(16).try_into().unwrap()));
    *UID
}

pub fn is_joined() -> bool { JOINED.load(Ordering::Acquire) }

pub fn is_far(id: usize) -> bool { id >> SHIFT != 0 }

fn node_of(id: usize) -> Option<&'static Node> {
    NODES.read().unwrap_or_else(|e| e.into_inner()).get((id >> SHIFT).checked_sub(1)?).copied()
}

pub(super) fn link_of(id: usize) -> Option<Arc<Link>> { open(&node_of(id)?.link).clone() }

/// The number that an actor over there has here.
fn far(node: &Node, id: u64) -> usize { node.slot << SHIFT | id as usize & ((1 << SHIFT) - 1) }

/// The number that it has there.
pub fn there_of(id: usize) -> u64 { (id & ((1 << SHIFT) - 1)) as u64 }

fn node_called(uid: u128, name: &str) -> &'static Node {
    let mut all = NODES.write().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = all.iter().find(|n| n.uid == uid) { return n }
    let node: &'static Node = Box::leak(Box::new(Node { slot: all.len() + 1, uid, name: name.into(), link: Mutex::new(None) }));
    all.push(node);
    node
}

fn links() -> Vec<Arc<Link>> {
    NODES.read().unwrap_or_else(|e| e.into_inner()).iter().filter_map(|n| open(&n.link).clone()).collect()
}

fn say(level: log::Level, message: &str, fields: Vec<(&str, &str)>) {
    log::write(level, message, fields.into_iter().map(|(k, v)| (k.into(), Data::Text(v.to_string().into()))).collect(), "cluster", None);
}

// ---- what the messages of a program look like

/// What another node has to know of a message to send it, or to see that it cannot.
struct Shape {
    name: String,
    form: String,
    shown: String,
    stays: Option<String>, // what is in there that cannot leave its node
}

struct Shapes {
    home: String, // the module and the name
    of: Vec<Option<Shape>>, // by handler
}

fn own_shapes() -> Vec<Shapes> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    program().specs.iter().map(|s| Shapes {
        // Two packages can use the same names.
        home: { let n = seen.entry(&s.home).or_default(); *n += 1; if *n == 1 { s.home.clone() } else { format!("{} ({n})", s.home) } },
        of: s.handlers.iter().map(|h| {
            // Those without a number of parameters are for the runtime, or only hold a place.
            let (name, _) = h.name.split('[').next().unwrap().split_once('/')?;
            let mut form = String::new();
            let mut seen = vec![];
            let mut stays = None;
            for t in h.params.iter().chain([&h.ret]) {
                let s = wire::describe(*t, &mut seen, &mut form);
                stays = stays.or(s);
                form.push(';');
            }
            let params: Vec<String> = h.params.iter().map(|t| wire::named(*t)).collect();
            let gives = if matches!(ty(h.ret).form, values::Form::Unit) { String::new() } else { format!(" {}", wire::named(h.ret)) };
            Some(Shape { name: name.into(), form, shown: format!("{name}({}){gives}", params.join(", ")), stays })
        }).collect(),
    }).collect()
}

/// What a node says first.
fn hello(here: &Here) -> Vec<u8> {
    let mut out = vec![];
    put_number(VERSION, &mut out);
    out.extend(uid().to_le_bytes());
    put_bytes(here.name.as_bytes(), &mut out);
    out.push(here.strict as u8 | (here.observes as u8) << 1);
    put_number(here.shapes.len() as u64, &mut out);
    for s in &here.shapes {
        put_bytes(s.home.as_bytes(), &mut out);
        put_number(s.of.len() as u64, &mut out);
        for h in &s.of {
            let Some(h) = h.as_ref().filter(|h| h.stays.is_none()) else { put_bytes(b"", &mut out); continue };
            for part in [&h.name, &h.form, &h.shown] { put_bytes(part.as_bytes(), &mut out) }
        }
    }
    out
}

struct Hello {
    uid: u128,
    name: String,
    strict: bool,
    observes: bool,
    shapes: Vec<Shapes>,
}

fn heard(data: &[u8]) -> Result<Hello, String> {
    let read = || -> Res<Result<Hello, u64>> {
        let mut r = Reader(data);
        let version = r.number()?;
        if version != VERSION { return Ok(Err(version)) }
        let (uid, name, how) = (r.id()?, r.text()?.to_string(), r.byte()?);
        let shapes = (0..r.count()?).map(|_| {
            Ok(Shapes { home: r.text()?.into(), of: (0..r.count()?).map(|_| {
                let name = r.text()?.to_string();
                Ok(if name.is_empty() { None } else { Some(Shape { name, form: r.text()?.into(), shown: r.text()?.into(), stays: None }) })
            }).collect::<Res<_>>()? })
        }).collect::<Res<_>>()?;
        Ok(Ok(Hello { uid, name, strict: how & 1 != 0, observes: how & 2 != 0, shapes }))
    };
    match read() {
        Ok(Ok(h)) => Ok(h),
        Ok(Err(v)) => Err(format!("its version of Eciton speaks another language with other nodes ({v}, and this one {VERSION})")),
        Err(Bad(why)) => Err(why.into()),
    }
}

/// How the messages of two programs fit together.
#[derive(Default)]
struct Fits {
    kinds: Vec<u32>,                    // what each of their specs is here
    tags: Vec<Vec<Option<(u32, u32)>>>, // which message each of theirs is
    problems: HashMap<(u32, u32), String>, // why one of ours cannot go there
    differs: Vec<(String, String, String)>, // messages of registries that all nodes know: which, and how they are here and there
}

fn fit(here: &[Shapes], theirs: &[Shapes]) -> Fits {
    let own: HashMap<&str, usize> = here.iter().enumerate().map(|(i, s)| (&*s.home, i)).collect();
    let at: HashMap<&str, usize> = theirs.iter().enumerate().map(|(i, s)| (&*s.home, i)).collect();
    let is_same = |a: &Option<Shape>, b: &Option<Shape>| matches!((a, b), (Some(a), Some(b)) if a.name == b.name && a.form == b.form && a.stays.is_none());
    let mut out = Fits::default();
    for s in theirs {
        let mine = own.get(&*s.home);
        out.kinds.push(mine.map_or(NO_KIND, |i| *i as u32));
        out.tags.push(s.of.iter().map(|h| {
            let i = *mine?;
            here[i].of.iter().position(|o| is_same(o, h)).map(|tag| (i as u32, tag as u32))
        }).collect());
    }
    let specs = &program().specs;
    let across: Vec<usize> = program().registries.iter().filter(|r| r.across.is_some()).filter_map(|r| r.holds).collect();
    for (i, s) in here.iter().enumerate() {
        let counts = across.iter().any(|a| *a == i || specs[*a].keeps.contains(&i));
        let other = at.get(&*s.home).map(|i| &theirs[*i]);
        for (tag, h) in s.of.iter().enumerate() {
            let Some(shape) = h else { continue };
            let key = (i as u32, tag as u32);
            if let Some(what) = &shape.stays { out.problems.insert(key, format!("{what} cannot leave its node")); continue }
            let Some(other) = other else { out.problems.insert(key, format!("there is no {} on that node", s.home)); continue };
            if other.of.iter().any(|o| is_same(h, o)) { continue }
            match other.of.iter().flatten().find(|o| o.name == shape.name) {
                None => { out.problems.insert(key, "that node does not know this message".into()); }
                Some(o) => {
                    let there = if o.shown == shape.shown { format!("{} with other types inside: {}", o.shown, o.form) } else { o.shown.clone() };
                    out.problems.insert(key, format!("it is {} here and {there} there", shape.shown));
                    if counts { out.differs.push((name_of(i, handler(i, tag)), shape.shown.clone(), there)) }
                }
            }
        }
    }
    out
}

// ---- a connection

/// How much of the room for one actor is used, and who waits for some.
#[derive(Default)]
struct Window {
    used: u32,
    waiting: VecDeque<usize>,
}

#[derive(Default)]
struct Outgoing {
    data: Vec<u8>,
    credits: HashMap<u64, u32>,
    waiting: Vec<usize>, // actors, for room
    is_over: bool,
    is_last: bool, // nothing comes after this
}

/// Which actors here watch which there, and under which addresses they know them.
#[derive(Default)]
struct Watched {
    all: HashMap<(usize, usize), Vec<(Who, u32)>>,
    most: usize, // with more of them somebody looks who is gone
}

impl Watched {
    fn add(&mut self, watcher: usize, id: usize, who: Who, kind: u32) {
        if self.all.len() > self.most.max(256) {
            self.all.retain(|k, _| actor(k.0).is_some());
            self.most = self.all.len() * 2;
        }
        self.all.entry((watcher, id)).or_default().push((who, kind));
    }

    fn take(&mut self, watcher: usize, id: usize) -> Option<(Who, u32)> {
        let all = self.all.get_mut(&(watcher, id))?;
        let one = all.pop();
        if all.is_empty() { self.all.remove(&(watcher, id)); }
        one
    }
}

pub(super) struct Link {
    node: &'static Node,
    socket: TcpStream,
    fits: Fits,
    tls: Mutex<rustls::Connection>,
    sent: AtomicU64,
    received: AtomicU64,
    latency: AtomicU64, // how long the last PING took there and back in ns, and 0 before the first
    out: Mutex<Outgoing>,
    bell: Condvar,
    windows: Mutex<HashMap<u64, Window>>,
    pending: Mutex<HashMap<(usize, u64), usize>>, // who waits for which answer, and its type
    watched: Mutex<Watched>,
    wanted: Mutex<topics::Wanted>,
    told: Mutex<HashSet<(u32, u32)>>, // messages that did not fit, and somebody said so
    is_ready: AtomicBool, // its names are all here
    observes: bool,
}

impl Link {
    /// Whether it counts among the nodes of the cluster by now.
    fn is_member(&self) -> bool { !self.observes && self.is_ready.load(Ordering::SeqCst) }

    /// Puts something behind what goes out. Gives false if nothing does any more.
    fn push(&self, kind: u8, body: &[u8]) -> bool { self.push_to(&mut open(&self.out), kind, body) }

    fn push_to(&self, out: &mut Outgoing, kind: u8, body: &[u8]) -> bool {
        if out.is_over || out.is_last { return false }
        let was_empty = out.data.is_empty() && out.credits.is_empty();
        frame(&mut out.data, kind, body);
        if was_empty { self.bell.notify_one() }
        true
    }

    fn credit(&self, target: u64) {
        let mut out = open(&self.out);
        let was_empty = out.data.is_empty() && out.credits.is_empty();
        *out.credits.entry(target).or_default() += 1;
        if was_empty { self.bell.notify_one() }
    }

    fn end(&self) {
        open(&self.out).is_over = true;
        self.bell.notify_one();
        let _ = self.socket.shutdown(Shutdown::Both);
    }

    /// What one of ours that does not fit has against it.
    fn problem(&self, spec: usize, tag: usize) -> Option<&str> { self.fits.problems.get(&(spec as u32, tag as u32)).map(|s| &**s) }
}

fn frame(data: &mut Vec<u8>, kind: u8, body: &[u8]) {
    data.extend_from_slice(&(body.len() as u32 + 1).to_le_bytes());
    data.push(kind);
    data.extend_from_slice(body);
}

/// What stands in a PING. The other side sends it back, so only this clock counts.
fn clock() -> u64 {
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
    BEGAN.elapsed().as_nanos() as u64
}

/// Sends what there is, and a PING now and then. It says that this node lives, and finds out how far the other one is.
fn write_all(link: Arc<Link>) {
    use std::io::Write;
    let mut sealed = vec![];
    let mut data = vec![];
    let mut next = Instant::now();
    loop {
        let mut out = open(&link.out);
        while !out.is_over && !out.is_last {
            let left = next.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let mut now = vec![];
                put_number(clock(), &mut now);
                frame(&mut out.data, PING, &now);
                next = Instant::now() + BEAT;
            }
            if !out.data.is_empty() || !out.credits.is_empty() { break }
            out = link.bell.wait_timeout(out, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        if out.is_over { return }
        data.clear();
        std::mem::swap(&mut data, &mut out.data);
        for (target, n) in out.credits.drain() {
            let mut body = vec![];
            put_number(target, &mut body);
            put_number(n as u64, &mut body);
            frame(&mut data, ROOM, &body);
        }
        let is_last = out.is_last;
        drop(out);
        link.sent.fetch_add(data.len() as u64, Ordering::Relaxed);
        for part in data.chunks(64 << 10) {
            let mut tls = open(&link.tls);
            let done = tls.writer().write_all(part).and_then(|()| {
                while tls.wants_write() { tls.write_tls(&mut sealed)?; }
                Ok(())
            });
            drop(tls);
            if done.and_then(|()| (&link.socket).write_all(&sealed)).is_err() { return link.end() }
            sealed.clear();
        }
        if data.capacity() > 1 << 20 { data = vec![] }
        let waiting = std::mem::take(&mut open(&link.out).waiting);
        if !waiting.is_empty() {
            shared(|| waiting.into_iter().for_each(|id| { wake(id); }));
            ring();
        }
        if is_last {
            // The other side ends it once it has read this.
            let _ = link.socket.shutdown(Shutdown::Write);
            return;
        }
    }
}

const ENDED: &str = "it ended";

/// Reads until the connection ends. Says why it did.
fn read_all(link: &Arc<Link>) -> String {
    let mut raw = vec![0; 64 << 10];
    let mut data: Vec<u8> = vec![];
    loop {
        // Some may have come along with the greeting.
        let mut at = 0;
        loop {
            let Some(size) = data.get(at..at + 4) else { break };
            let size = u32::from_le_bytes(size.try_into().unwrap()) as usize;
            let Some(body) = data.get(at + 4..at + 4 + size) else { break };
            match take(link, body) {
                Ok(true) => {}
                Ok(false) => return ENDED.into(),
                Err(Bad(why)) => return format!("it sent something that makes no sense: {why}"),
            }
            at += 4 + size;
        }
        if at > 0 {
            data.drain(..at);
            ring();
        }
        let mut tls = open(&link.tls);
        let before = data.len();
        if let Err(e) = tls.reader().read_to_end(&mut data) && e.kind() != std::io::ErrorKind::WouldBlock { return "the connection broke".into() }
        drop(tls);
        link.received.fetch_add((data.len() - before) as u64, Ordering::Relaxed);
        if data.len() > before { continue }
        let n = match (&link.socket).read(&mut raw) {
            Ok(0) => return "the connection broke".into(),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return format!("nothing came for {} seconds", LOST.as_secs()),
            Err(e) => return net::reason(&e),
        };
        let (mut came, before) = (&raw[..n], data.len());
        while !came.is_empty() {
            let mut tls = open(&link.tls);
            if tls.read_tls(&mut came).is_err() || tls.process_new_packets().is_err() { return "the connection broke".into() }
            if tls.reader().read_to_end(&mut data).is_err_and(|e| e.kind() != std::io::ErrorKind::WouldBlock) { return "the connection broke".into() }
        }
        link.received.fetch_add((data.len() - before) as u64, Ordering::Relaxed);
    }
}

/// How it goes between this node and another one.
pub struct Traffic {
    pub node: String,
    pub sent: u64,
    pub received: u64,
    pub unsent: u64,
    pub latency: u64, // there and back in ns, with what stood in front, and 0 if nobody knows yet
}

/// One for each other node. Those with the same name have a piece of their id behind it, so nobody mixes them up.
pub fn traffic() -> Vec<Traffic> {
    let all = links();
    all.iter().map(|l| {
        let is_only = l.node.name != HERE.get().unwrap().name && all.iter().filter(|o| o.node.name == l.node.name).count() == 1;
        let node = if is_only { l.node.name.clone() } else { format!("{}-{:06x}", l.node.name, l.node.uid >> 104) };
        let of = |n: &AtomicU64| n.load(Ordering::Relaxed);
        Traffic { node, sent: of(&l.sent), received: of(&l.received), unsent: open(&l.out).data.len() as u64, latency: of(&l.latency) }
    }).collect()
}

/// What this node is called, if it belongs to a cluster.
pub fn name() -> Option<&'static str> { HERE.get().map(|h| &*h.name) }

// ---- meeting others

/// The nodes that this one is connected with, or about to be.
static MET: Mutex<BTreeMap<u128, bool>> = Mutex::new(BTreeMap::new());

/// So many can greet at the same time from one address. Several nodes may share one, but not very many.
const MOST_FROM_ONE: usize = 32;

/// An address where there should be a node.
#[derive(Default)]
struct Sought {
    is_busy: bool,
    uid: Option<u128>, // who was there last
    problem: Option<String>, // somebody was told
}

static SOUGHT: Mutex<BTreeMap<String, Sought>> = Mutex::new(BTreeMap::new());

/// Opens the door, and from here on this node belongs to a cluster.
pub fn join(name: String, port: i64, secret: String, strict: bool, observes: bool) -> Result<(), String> {
    if shared(|| seen().is_test) { return Err("a test runs alone. A registry `across nodes` works in it as any other".into()) }
    if HERE.get().is_some() { return Err("this program belongs to a cluster already".into()) }
    let port = u16::try_from(port).map_err(|_| format!("{port} is no port"))?;
    let shapes = own_shapes();
    let (door, key) = elsewhere("a port", move || -> Result<_, String> {
        let key = Key::new(&secret)?;
        // Both kinds of addresses, unless the system has no IPv6.
        let door = TcpListener::bind(("::", port)).or_else(|_| TcpListener::bind(("0.0.0.0", port))).map_err(|e| format!("cannot listen on port {port}: {}", net::reason(&e)))?;
        Ok((door, key))
    })?;
    let port = door.local_addr().map_or(port, |a| a.port());
    let name = if name.is_empty() { hostname() } else { name };
    log::set_node(&name);
    if HERE.set(Here { name, port, strict, observes, key, shapes }).is_err() { return Err("this program belongs to a cluster already".into()) }
    JOINED.store(true, Ordering::Release);
    std::thread::Builder::new().name("eciton-cluster".into()).spawn(move || {
        for socket in door.incoming() {
            let Ok(socket) = socket else { std::thread::sleep(Duration::from_millis(50)); continue };
            let Some(guest) = Guest::new(&socket) else { continue };
            in_thread(GREETS, move || {
                let _guest = guest;
                let _ = meet(socket, false);
            });
        }
    }).map_err(|e| net::reason(&e))?;
    Ok(())
}

/// Somebody at the door who has not shown the secret yet. The place is free again when this is dropped, also if there was no
/// thread for it.
struct Guest(u64);

/// Who is at the door: a number, where from, and the connection.
static GUESTS: Mutex<Vec<(u64, IpAddr, TcpStream)>> = Mutex::new(vec![]);
const MOST_GUESTS: usize = 256;

impl Guest {
    /// None if there are too many from there. If there are too many in all, the one that is here the longest has to go: a node
    /// needs a moment, and only those who want to block the door stay.
    fn new(socket: &TcpStream) -> Option<Guest> {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let from = origin_of(socket.peer_addr().ok()?.ip());
        let own = socket.try_clone().ok()?;
        let mut guests = open(&GUESTS);
        if guests.iter().filter(|g| g.1 == from).count() >= MOST_FROM_ONE { return None }
        if guests.len() >= MOST_GUESTS { let _ = guests.remove(0).2.shutdown(std::net::Shutdown::Both); }
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        guests.push((number, from, own));
        Some(Guest(number))
    }
}

impl Drop for Guest {
    fn drop(&mut self) { open(&GUESTS).retain(|g| g.0 != self.0) }
}

/// What counts as one: an address, or on the internet with IPv6 all those that one home has.
fn origin_of(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(ip) if ip.segments()[0] >> 13 == 1 => std::net::Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).into(),
        ip => ip,
    }
}

fn hostname() -> String {
    let mut name = [0u8; 256];
    let is_there = unsafe { libc::gethostname(name.as_mut_ptr().cast(), name.len()) } == 0;
    let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
    Some(String::from_utf8_lossy(&name[..end]).into_owned()).filter(|n| is_there && !n.is_empty()).unwrap_or("a node".into())
}

/// Room for the greeting, which anybody can begin.
const GREETS: usize = 8 << 20;
/// Values can be deep. This is only room, and what nobody uses costs nothing.
const TALKS: usize = 256 << 20;

/// Whether there is a thread for it. Otherwise it is only dropped.
#[must_use]
fn has_thread(stack: usize, f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name("eciton-node".into()).stack_size(stack).spawn(f).is_ok()
}

fn in_thread(stack: usize, f: impl FnOnce() + Send + 'static) { let _ = has_thread(stack, f); }

/// Tries the addresses where nobody is known to be, and forgets all others.
pub fn seek(addresses: Vec<String>) {
    let mut all = open(&SOUGHT);
    all.retain(|a, s| s.is_busy || addresses.contains(a));
    for a in addresses {
        let s = all.entry(a.clone()).or_default();
        if s.is_busy || s.uid.is_some_and(|u| u == uid() || open(&MET).contains_key(&u)) { continue }
        // Until this returns, nobody else gets to `all`.
        s.is_busy = has_thread(GREETS, move || {
            let found = call_on(&a);
            let mut all = open(&SOUGHT);
            let Some(s) = all.get_mut(&a) else { return };
            s.is_busy = false;
            match found {
                Ok(uid) => (s.uid, s.problem) = (Some(uid), None),
                Err(p) => {
                    let (level, message, why) = match p {
                        Problem::Stranger => (log::Level::Error, "a node has another secret", "it does not belong to this cluster".to_string()),
                        Problem::Other(why) => (log::Level::Warn, "cannot reach a node", why),
                    };
                    // Once is enough, as somebody tries this again and again.
                    if s.problem.as_ref() == Some(&why) { return }
                    s.problem = Some(why.clone());
                    drop(all);
                    say(level, message, vec![("address", &a), ("reason", &why)]);
                }
            }
        });
    }
}

/// `host:port`, or only the host. That of IPv6 stands in brackets if there is a port.
fn parts(address: &str) -> (&str, Option<u16>) {
    let (host, port) = match address.rsplit_once(':').and_then(|(h, p)| Some((h, p.parse::<u16>().ok()?))) {
        Some((host, port)) if !host.contains(':') || host.starts_with('[') => (host, Some(port)),
        _ => (address, None),
    };
    (host.trim_start_matches('[').trim_end_matches(']'), port)
}

/// Goes to an address, and gives who is there.
fn call_on(address: &str) -> Result<u128, Problem> {
    let here = HERE.get().unwrap();
    let (host, port) = parts(address);
    let socket = dial::connect(host, port.unwrap_or(here.port), Instant::now() + Duration::from_secs(5)).map_err(Problem::Other)?;
    meet(socket, true)
}

/// Two nodes greet each other. If both call at the same time, only one of these connections stays: the one from
/// the node with the lower number.
fn meet(socket: TcpStream, calls: bool) -> Result<u128, Problem> {
    let here = HERE.get().unwrap();
    let address = socket.peer_addr().map_or(String::new(), |a| a.to_string());
    let mut m = Meeting::new(socket, &here.key, calls)?;
    m.say(&hello(here))?;
    let hello = heard(&m.hear()?).map_err(Problem::Other)?;
    let them = hello.uid;
    if them == uid() { return Ok(them) }
    let fits = fit(&here.shapes, &hello.shapes);
    if (here.strict || hello.strict) && !fits.differs.is_empty() {
        let (what, own, there) = &fits.differs[0];
        return Err(Problem::Other(format!("its messages differ, and one of the two is strict: {what} is {own} here and {there} there")));
    }
    let forget = || { let mut met = open(&MET); if met.get(&them) == Some(&false) { met.remove(&them); } };
    if calls {
        let is_new = { let mut met = open(&MET); let is_new = !met.contains_key(&them); if is_new { met.insert(them, false); } is_new };
        if !is_new { let _ = m.say(&[0]); return Ok(them) }
        match m.say(&[1]).and_then(|()| m.hear()) {
            Ok(answer) if answer == [1] => { open(&MET).insert(them, true); }
            Ok(_) => { forget(); return Ok(them) }
            Err(p) => { forget(); return Err(p) }
        }
    } else {
        if m.hear()? != [1] { return Ok(them) }
        let is_welcome = {
            let mut met = open(&MET);
            let is_welcome = match met.get(&them) { None => true, Some(true) => false, Some(false) => uid() > them };
            if is_welcome { met.insert(them, true); }
            is_welcome
        };
        if let Err(p) = m.say(&[is_welcome as u8]) {
            if is_welcome { open(&MET).remove(&them); }
            return Err(p);
        }
        if !is_welcome { return Ok(them) }
    }
    if !has_thread(TALKS, move || live_with(m, hello, fits, address)) {
        open(&MET).remove(&them);
        return Err(Problem::Other("the system has no thread for it".into()));
    }
    Ok(them)
}

/// From the first word to the last.
fn live_with(m: Meeting, hello: Hello, fits: Fits, address: String) {
    let node = node_called(hello.uid, &hello.name);
    let _seat = Seat::take();
    let _ = m.socket.set_read_timeout(Some(LOST));
    let _ = m.socket.set_write_timeout(Some(LOST));
    for (message, own, there) in &fits.differs { say(log::Level::Error, "a message differs between nodes", vec![("message", message), ("node", &node.name), ("here", own), ("there", there)]) }
    let link = Arc::new(Link {
        node, socket: m.socket, fits, tls: Mutex::new(m.tls), sent: AtomicU64::new(0), received: AtomicU64::new(0), latency: AtomicU64::new(0), out: Mutex::default(), bell: Condvar::new(), windows: Mutex::default(), pending: Mutex::default(), watched: Mutex::default(), wanted: Mutex::default(), told: Mutex::default(), is_ready: AtomicBool::new(false), observes: hello.observes,
    });
    *open(&node.link) = Some(link.clone());
    {
        // From here on whoever takes a name tells this node too.
        let all = open(&NAMES);
        for ((reg, name), holders) in all.iter() { for h in holders.iter().filter(|h| !is_far(h.id)) { tell_name(&link, *reg, name, h) } }
    }
    topics::tell_all(&link);
    link.push(READY, &[]);
    let writer = link.clone();
    if !has_thread(TALKS, move || { let _seat = Seat::take(); write_all(writer) }) { link.end() }
    let why = read_all(&link);
    link.end();
    lose(&link);
    if link.is_ready.load(Ordering::SeqCst) { say(if why == ENDED { log::Level::Info } else { log::Level::Warn }, "a node is gone", vec![("node", &node.name), ("address", &address), ("reason", &why)]) }
    changed();
}

/// Everybody who waits for something from over there hears that it does not come.
fn lose(link: &Arc<Link>) {
    let node = link.node;
    *open(&node.link) = None;
    let is_there = |h: &Holder| h.id >> SHIFT == node.slot;
    locked(|w| {
        let mut all = open(&NAMES);
        let gone: Vec<Place> = all.iter().filter(|(_, holders)| holders.iter().any(is_there)).map(|(place, _)| place.clone()).collect();
        for place in gone { change_name(&mut w.names[place.0], &mut all, place, |holders| holders.retain(|h| !is_there(h))) }
    });
    let how = format!("the node {} is gone", node.name);
    let pending = std::mem::take(&mut *open(&link.pending));
    let watched = std::mem::take(&mut *open(&link.watched));
    let mut waiting = std::mem::take(&mut open(&link.out).waiting);
    waiting.extend(std::mem::take(&mut *open(&link.windows)).into_values().flat_map(|w| w.waiting));
    shared(|| {
        for (caller, _) in pending { answer(caller, Reply::Failed(how.clone())); }
        for ((watcher, _), all) in watched.all { for (who, kind) in all { put(watcher, News::Down { who, kind, reason: how.clone() }) } }
        for id in waiting { wake(id); }
    });
    ring();
    // Only now can it come back, as all of this is about how it was before.
    open(&MET).remove(&node.uid);
}

/// Tells whoever watches the nodes that there are others now.
fn changed() {
    shared(|| tell(HUB.load(Ordering::SeqCst), "Changed/0", NOBODY));
    ring();
}

/// The addresses at which a host waits, with the port that stands behind it.
pub fn addresses(host: &str) -> Result<Vec<String>, String> {
    let (host, port) = parts(host);
    let host = host.to_string();
    let all = elsewhere("the address of a host", move || dial::addresses(&host))?;
    let port = port.map_or(String::new(), |p| format!(":{p}"));
    Ok(all.into_iter().map(|a| match a { IpAddr::V6(a) => format!("[{a}]{port}"), a => format!("{a}{port}") }).collect())
}

pub fn hub() -> Option<i64> {
    let id = HUB.load(Ordering::SeqCst);
    shared(|| actor(id).map(|a| kind_of(a.mine.job))).map(|kind| address_of(&Who::Id(id), kind))
}

pub fn become_hub() { HUB.store(me().id, Ordering::SeqCst) }

/// The name and the number of each node, and this one is the first. Those that only observe are not among them.
pub fn nodes() -> Vec<(String, String)> {
    let Some(here) = HERE.get() else { return vec![] };
    let mut all: Vec<_> = links().into_iter().filter(|l| l.is_member()).map(|l| (l.node.name.clone(), format!("{:032x}", l.node.uid))).collect();
    all.sort();
    all.insert(0, (here.name.clone(), format!("{:032x}", uid())));
    all
}

/// The node of an actor, if anybody is known at that address.
pub fn home_of(w: i64) -> Option<(String, String)> {
    let here = HERE.get()?;
    let id = shared(|| find(w))?;
    if !is_far(id) { return Some((here.name.clone(), format!("{:032x}", uid()))) }
    link_of(id).map(|l| (l.node.name.clone(), format!("{:032x}", l.node.uid)))
}

/// The program ends, and the others need not wait until they notice.
pub fn leave() {
    if !is_joined() { return }
    let all = links();
    for l in &all {
        let mut out = open(&l.out);
        l.push_to(&mut out, BYE, &[]);
        out.is_last = true;
        l.bell.notify_one();
    }
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until && all.iter().any(|l| open(&l.node.link).is_some()) { std::thread::sleep(Duration::from_millis(2)) }
}

/// What is behind the number of an actor in what people read: nothing, unless there is a cluster.
pub fn suffix(id: usize) -> String {
    match (HERE.get(), is_far(id)) {
        (Some(here), false) if is_joined() => format!("@{}", here.name),
        (_, true) => node_of(id).map_or(String::new(), |n| format!("@{}", n.name)),
        _ => String::new(),
    }
}

// ---- names

#[derive(Clone)]
struct Holder {
    id: usize,
    kind: u32,
    since: (i64, u128), // no two are the same, so all nodes agree which one is older
}

type Names = HashMap<String, usize>;

/// All who say that they have a name, the oldest first, who is the one that counts. While two nodes do not see each
/// other there can be more. Whoever forgot the others would not find them when the first is gone.
static NAMES: Mutex<BTreeMap<Place, Vec<Holder>>> = Mutex::new(BTreeMap::new());
/// Somebody asked for these, and is about to take them.
static RESERVED: Mutex<BTreeMap<Place, (u128, Instant)>> = Mutex::new(BTreeMap::new());

/// A new world begins.
pub fn forget_names() {
    open(&NAMES).clear();
    open(&RESERVED).clear();
}

fn is_across(reg: usize) -> bool { program().registries[reg].across.is_some() }

fn tell_name(link: &Link, reg: usize, name: &str, h: &Holder) {
    let mut out = vec![];
    put_bytes(program().registries[reg].across.as_ref().unwrap().as_bytes(), &mut out);
    put_bytes(name.as_bytes(), &mut out);
    put_number(h.id as u64, &mut out);
    put_number(h.kind as u64, &mut out);
    put_number(h.since.0 as u64, &mut out);
    out.extend(h.since.1.to_le_bytes());
    link.push(NAMED, &out);
}

/// Adds somebody who has a name, or takes them away, and then the world knows who counts now.
fn change_name(names: &mut Names, all: &mut BTreeMap<Place, Vec<Holder>>, place: Place, f: impl FnOnce(&mut Vec<Holder>)) {
    let holders = all.entry(place.clone()).or_default();
    f(holders);
    holders.sort_by_key(|h| h.since);
    match holders.first() {
        Some(h) => { names.insert(place.1, h.id); }
        None => {
            names.remove(&place.1);
            all.remove(&place);
        }
    }
}

/// An actor of this node has a name from now on. For whoever is alone with the world.
pub fn takes(names: &mut Names, reg: usize, name: &str, id: usize, kind: u32) {
    if !is_across(reg) { names.insert(name.into(), id); return }
    let h = Holder { id, kind, since: (system::now(), uid()) };
    let mut all = open(&NAMES);
    if is_joined() { for l in links() { tell_name(&l, reg, name, &h) } }
    change_name(names, &mut all, (reg, name.into()), |holders| holders.push(h));
    drop(all);
    if is_joined() { open(&RESERVED).remove(&(reg, name.into())); }
}

pub fn gives_back(names: &mut Names, reg: usize, name: &str, id: usize) {
    if !is_across(reg) { names.remove(name); return }
    let mut all = open(&NAMES);
    change_name(names, &mut all, (reg, name.into()), |holders| holders.retain(|h| h.id != id));
    if !is_joined() { return }
    let mut out = vec![];
    put_bytes(program().registries[reg].across.as_ref().unwrap().as_bytes(), &mut out);
    put_bytes(name.as_bytes(), &mut out);
    put_number(id as u64, &mut out);
    for l in links() { l.push(UNNAMED, &out); }
}

/// What kind of actor is at an address, if this node knows it.
pub fn kind_at(w: i64) -> Option<u32> {
    if word(w, 0) < 0 { return Some((-1 - word(w, 0)) as u32) }
    open(&NAMES).get(&(word(w, 0) as usize, text::str(word(w, 2)).to_string())).map(|all| all[0].kind)
}

/// Why somebody else cannot have a name.
pub fn is_taken(place: &Place) -> String {
    let holder = open(&NAMES).get(place).map_or("an actor", |all| kind_name(all[0].kind));
    format!("{holder} is already registered as {}", shown(&Who::Name(place.clone())))
}

fn kind_name(kind: u32) -> &'static str { program().specs.get(kind as usize).map_or("an actor", |s| &*s.name) }

/// The node that decides who gets a name. All that see the same nodes come to the same one.
fn judge_of(across: &str, name: &str) -> Option<Arc<Link>> {
    let key = across.bytes().chain([0]).chain(name.bytes()).fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let weight = |uid: u128| (values::mix(key, values::mix(uid as u64, (uid >> 64) as u64)), uid);
    let best = links().into_iter().filter(|l| l.is_member()).max_by_key(|l| weight(l.node.uid))?;
    // One that only observes comes and goes, and the others do not ask it.
    (HERE.get().is_some_and(|h| h.observes) || weight(best.node.uid) > weight(uid())).then_some(best)
}

/// Whether a node may take a name now. If so, nobody else gets it for a moment.
fn judge(place: &Place, whose: u128) -> i64 {
    // First who wants names and then who has them: a name goes from here to there, and in the other order it could slip
    // through between the two looks, so that two nodes get it.
    let mut all = open(&RESERVED);
    if open(&NAMES).contains_key(place) { return TAKEN }
    let now = Instant::now();
    if all.len() > 1000 { all.retain(|_, (_, until)| *until > now) }
    if all.get(place).is_some_and(|(by, until)| *by != whose && *until > now) { return LATER }
    all.insert(place.clone(), (whose, now + RESERVED_FOR));
    GRANTED
}

/// Asks for a name. Gives false if somebody has it, and then this node knows who.
pub fn claim(place: &Place) -> bool {
    let Some(across) = &program().registries[place.0].across else { return true };
    let until = Instant::now() + NEWS_OF_NAMES;
    loop {
        if shared(|| seen().names[place.0].contains_key(&place.1)) { return false }
        let verdict = match judge_of(across, &place.1) {
            None => judge(place, uid()),
            Some(link) => {
                let mut body = vec![];
                put_bytes(across.as_bytes(), &mut body);
                put_bytes(place.1.as_bytes(), &mut body);
                exchange(link, 0, moment(PATIENCE), ("a name from ", "another node"), CLAIM, body).map_or(LATER, |v| v.words[0])
            }
        };
        if verdict == GRANTED { return true }
        // Somebody has it, and is not to be found. Two are better than none, and the nodes sort it out later.
        if Instant::now() > until { return true }
        sleep(5);
    }
}

fn registry_across(name: &str) -> Option<usize> { program().registries.iter().position(|r| r.across.as_deref() == Some(name)) }

/// Another node says that an actor there has a name. If one here has it too, the older one keeps it.
fn hear_name(link: &Arc<Link>, reg: usize, name: &str, h: Holder) {
    let place = (reg, name.to_string());
    let lost = locked(|w| {
        let mut all = open(&NAMES);
        change_name(&mut w.names[reg], &mut all, place.clone(), |holders| {
            holders.retain(|o| o.id != h.id);
            holders.push(h);
        });
        // The one here ends as soon as no actor runs.
        let own = all[&place].iter().skip(1).find(|o| !is_far(o.id))?;
        w.ends.push_back(End { id: own.id, life: CUT, reason: NO_NAME.into(), failed: false, at: Spot::default(), trace: None });
        ENDS.store(true, Ordering::SeqCst);
        Some(())
    });
    open(&RESERVED).remove(&place);
    if lost.is_some() { say(log::Level::Warn, "two nodes had the same name, and the older actor keeps it", vec![("name", &shared(|| shown(&Who::Name(place)))), ("node", &link.node.name)]) }
}

// ---- topics

/// Tells one node or all of them that somebody here listens to a topic, whose values look like this, or nobody any more.
pub(super) fn tell_topic(link: Option<&Link>, name: &str, form: Option<&str>) {
    if !is_joined() { return }
    let mut out = vec![];
    put_bytes(name.as_bytes(), &mut out);
    if let Some(form) = form { put_bytes(form.as_bytes(), &mut out) }
    let kind = if form.is_some() { LISTENS } else { LEAVES };
    match link {
        Some(l) => { l.push(kind, &out); }
        None => for l in links() { l.push(kind, &out); }
    }
}

pub(super) fn is_wanted(name: &str) -> bool { is_joined() && links().iter().any(|l| open(&l.wanted).all.contains_key(name)) }

/// Sends a value to every node where somebody listens. Gives how many of them do not get it, as too much is on its
/// way there already.
pub(super) fn publish(name: &str, form: &str, hash: u64, data: &[u8]) -> u64 {
    if !is_joined() { return 0 }
    let (mut frame, mut lost) = (vec![], 0);
    for l in links() {
        let mut wanted = open(&l.wanted);
        match wanted.all.get(name) {
            None => continue,
            Some(f) if f == form => {}
            Some(_) => {
                if wanted.told.insert(name.into()) { say(log::Level::Error, "a topic has values of another type on another node", vec![("topic", name), ("node", &l.node.name)]) }
                continue;
            }
        }
        drop(wanted);
        if frame.is_empty() {
            put_bytes(name.as_bytes(), &mut frame);
            put_number(hash, &mut frame);
            frame.extend_from_slice(data);
        }
        let mut out = open(&l.out);
        if out.data.len() >= MOST_UNSENT { lost += 1 } else { l.push_to(&mut out, TOPIC, &frame); }
    }
    lost
}

/// Writes an address so that every node can read it. Only this node understands its own names.
pub(super) fn write_address_for_all(w: i64, is_local: bool, out: &mut Vec<u8>) {
    let who = who(w);
    if let Who::Name((reg, name)) = &who && (is_local || is_across(*reg)) {
        out.push(b'N');
        put_number(*reg as u64, out);
        match &program().registries[*reg].across { Some(across) if !is_local => put_bytes(across.as_bytes(), out), _ => put_bytes(b"", out) }
        return put_bytes(name.as_bytes(), out);
    }
    let (id, kind) = shared(|| match &who {
        Who::Id(id) => (*id, (-1 - word(w, 0)) as u32),
        name => find_who(name).map_or((NOBODY_THERE, NO_KIND), |id| (id, actor(id).map_or(NO_KIND, |a| kind_of(a.mine.job)))),
    });
    let (uid, name) = node_of(id).map_or((uid(), name().unwrap_or("")), |n| (n.uid, &n.name));
    out.push(b'T');
    out.extend(uid.to_le_bytes());
    put_bytes(name.as_bytes(), out);
    put_number(there_of(id), out);
    // Each program counts its kinds on its own.
    put_bytes(program().specs.get(kind as usize).map_or("", |s| &s.home).as_bytes(), out);
}

pub(super) fn read_address_for_all(from: &mut Reader) -> Res<i64> {
    match from.byte()? {
        b'N' => {
            let (reg, across, name) = (from.number()? as usize, from.text()?, from.text()?);
            let reg = if across.is_empty() { Some(reg).filter(|r| *r < program().registries.len()) } else { registry_across(across) };
            Ok(reg.map_or_else(|| address_of(&Who::Id(NOBODY_THERE), NO_KIND), |reg| address((reg, name.into()))))
        }
        b'T' => {
            let (uid, name, id, home) = (from.id()?, from.text()?, from.number()?, from.text()?);
            let id = if uid == self::uid() { there_of(id as usize) as usize } else { far(node_called(uid, name), id) };
            let kind = program().specs.iter().position(|s| s.home == home).map_or(NO_KIND, |i| i as u32);
            Ok(address_of(&Who::Id(id), kind))
        }
        _ => Err(Bad("no such address")),
    }
}

// ---- sending

/// Writes an address for another node. `find` looks up a name that only this node knows.
fn write_address(w: i64, link: &Link, out: &mut Vec<u8>, is_inside: bool) {
    let who = who(w);
    if let Who::Name((reg, name)) = &who && let Some(across) = &program().registries[*reg].across {
        out.push(b'N');
        put_bytes(across.as_bytes(), out);
        return put_bytes(name.as_bytes(), out);
    }
    let look = || match &who {
        Who::Id(id) => (*id, (-1 - word(w, 0)) as u32),
        name => find_who(name).map_or((NOBODY_THERE, NO_KIND), |id| (id, actor(id).map_or(NO_KIND, |a| kind_of(a.mine.job)))),
    };
    let (id, kind) = if is_inside { look() } else { shared(look) };
    match (id >> SHIFT, node_of(id)) {
        (_, Some(n)) if n.uid == link.node.uid => out.push(b'Y'),
        (_, Some(n)) => {
            out.push(b'T');
            out.extend(n.uid.to_le_bytes());
            put_bytes(n.name.as_bytes(), out);
        }
        _ => out.push(b'M'),
    }
    put_number(there_of(id), out);
    put_number(kind.wrapping_add(1) as u64, out);
}

fn read_address(link: &Link, from: &mut Reader) -> Res<i64> {
    let node = match from.byte()? {
        b'N' => {
            let (across, name) = (from.text()?, from.text()?);
            return Ok(match registry_across(across) {
                Some(reg) => address((reg, name.into())),
                None => address_of(&Who::Id(NOBODY_THERE), NO_KIND),
            });
        }
        b'Y' => None,
        b'M' => Some(link.node),
        b'T' => {
            let (uid, name) = (from.id()?, from.text()?);
            if uid == self::uid() { None } else { Some(node_called(uid, name)) }
        }
        _ => return Err(Bad("no such address")),
    };
    let id = from.number()?;
    let kind = (from.number()? as u32).wrapping_sub(1);
    Ok(address_of(&Who::Id(node.map_or(there_of(id as usize) as usize, |n| far(n, id))), link.fits.kinds.get(kind as usize).copied().unwrap_or(NO_KIND)))
}

fn write_values(words: &[i64], types: &[usize], link: &Link, out: &mut Vec<u8>, is_inside: bool) {
    for (w, t) in words.iter().zip(types) { wire::write(*w, *t, out, &|w, out| write_address(w, link, out, is_inside)) }
}

fn read_values(types: &[usize], link: &Link, from: &mut Reader) -> Res<Parcel> {
    let mut heap = Box::new(Heap::new());
    let words = with_heap(&mut *heap, || types.iter().map(|t| wire::read(*t, from, 0, &|r| read_address(link, r))).collect::<Res<Box<[i64]>>>())?;
    Ok(Parcel { words, _heap: types.iter().any(|t| ty(*t).counted).then_some(heap) })
}

/// A message, but for where it goes.
fn write_message(m: &Message, link: &Link, out: &mut Vec<u8>, is_inside: bool) {
    put_number(m.spec as u64, out);
    put_number(m.tag as u64, out);
    match &m.trace {
        None => out.push(0),
        Some(t) => {
            out.push(1);
            t.context.write(out);
        }
    }
    write_values(&m.args.words, &handler(m.spec as usize, m.tag as usize).params, link, out, is_inside);
}

fn read_message(link: &Link, from: &mut Reader) -> Res<Option<Message>> {
    let (spec, tag) = (from.number()? as usize, from.number()? as usize);
    let Some((spec, tag)) = link.fits.tags.get(spec).and_then(|s| s.get(tag)).copied().flatten() else { return Ok(None) };
    let trace = match from.byte()? { 0 => None, _ => Some(Box::new(Sent { context: Context::read(from)?, at: Instant::now() })) };
    let args = read_values(&handler(spec as usize, tag as usize).params, link, from)?;
    Ok(Some(Message { spec, tag, args, caller: None, trace }))
}

fn complain(link: &Link, m: &Message, why: &str) {
    if !open(&link.told).insert((m.spec, m.tag)) { return }
    let message = name_of(m.spec as usize, handler(m.spec as usize, m.tag as usize));
    say(log::Level::Error, "a message cannot go to another node", vec![("message", &message), ("node", &link.node.name), ("reason", why)]);
}

/// The frame for a message that nobody waits for.
fn cast_frame(link: &Link, id: usize, m: &Message, is_inside: bool) -> Option<Vec<u8>> {
    if let Some(why) = link.problem(m.spec as usize, m.tag as usize) {
        complain(link, m, why);
        return None;
    }
    let mut out = vec![];
    put_number(there_of(id), &mut out);
    // Whoever sent it, and whether they want to hear when it is done.
    let (sender, call) = m.caller.unwrap_or((NOBODY_THERE, NOBODY));
    put_number(there_of(sender), &mut out);
    out.push((call == RECEIPT) as u8);
    write_message(m, link, &mut out, is_inside);
    Some(out)
}

/// Sends a message, and waits while too much is on its way there. Whoever is gone does not get it.
pub(super) fn cast(id: usize, m: &Message) {
    let Some(mut link) = link_of(id) else { return };
    let Some(mut frame) = cast_frame(&link, id, m, false) else { return };
    let (target, now) = (there_of(id), me().id);
    let has_receipt = m.caller.is_some_and(|c| c.1 == RECEIPT);
    let wait = ("room in the mailbox of ", "an actor on another node");
    while !has_receipt {
        let has_room = shared(|| {
            let try_it = |again: bool| {
                let mut all = open(&link.windows);
                let w = all.entry(target).or_default();
                if w.used < WINDOW { w.used += 1; return true }
                if again { w.waiting.push_back(now) }
                false
            };
            if try_it(false) { return true }
            will_wait(None, wait);
            // It may be over, and then nobody makes room any more.
            try_it(true) || open(&link.out).is_over
        });
        if has_room { break }
        hold((link, frame));
        pause(Pause::Wait);
        (link, frame) = let_loose();
    }
    loop {
        let is_done = shared(|| {
            let mut out = open(&link.out);
            if out.is_over || out.data.len() < MOST_UNSENT { link.push_to(&mut out, CAST, &frame); return true }
            drop(out);
            will_wait(None, wait);
            let mut out = open(&link.out);
            if out.is_over || out.data.len() < MOST_UNSENT { link.push_to(&mut out, CAST, &frame); return true }
            out.waiting.push(now);
            false
        });
        if is_done { return }
        hold((link, frame));
        pause(Pause::Wait);
        (link, frame) = let_loose();
    }
}

/// The same for a message whose time has come. For whoever is in `shared`, and nobody waits.
pub(super) fn cast_now(id: usize, m: &Message) {
    let Some(link) = link_of(id) else { return };
    let Some(frame) = cast_frame(&link, id, m, true) else { return };
    if m.caller.is_none_or(|c| c.1 != RECEIPT) { open(&link.windows).entry(there_of(id)).or_default().used += 1 }
    link.push(CAST, &frame);
}

/// Sends something to which the other node answers, and waits for that.
fn exchange(link: Arc<Link>, ret: usize, until: Option<Instant>, what: Wait, kind: u8, body: Vec<u8>) -> Result<Parcel, String> {
    let now = me().id;
    let call = shared(|| {
        let mut a = grip_me();
        a.calls += 1;
        a.until = until;
        a.reply = None;
        will_wait_it(now, &mut a, until, what);
        a.calls
    });
    open(&link.pending).insert((now, call), ret);
    let mut frame = vec![];
    put_number(now as u64, &mut frame);
    put_number(call, &mut frame);
    frame.extend(body);
    let is_sent = link.push(kind, &frame);
    drop(frame);
    let link = hold(link);
    let reply = if is_sent { wait_for_reply(until, what) } else { Reply::Failed(format!("the node {} is gone", link.node.name)) };
    let link: Arc<Link> = let_loose();
    open(&link.pending).remove(&(now, call));
    match reply { Reply::Value(v) => Ok(v), Reply::Failed(why) => Err(why), Reply::Written(_) => unreachable!("this is for others") }
}

fn wait_for_reply(until: Option<Instant>, what: Wait) -> Reply {
    loop {
        let reply = shared(|| {
            let mut a = grip_me();
            if let Some(r) = a.reply.take() { return Some(r) }
            if is_over(until) {
                a.calls += 1;
                return Some(Reply::Failed(String::new()));
            }
            will_wait_it(me().id, &mut a, until, what);
            None
        });
        if let Some(r) = reply { return r }
        pause(Pause::Wait);
    }
}

/// Calls an actor on another node.
pub(super) fn call(id: usize, to: i64, m: Message, until: Option<Instant>, limit: i64) -> Result<i64, String> {
    let name = kind_name(kind_at(to).unwrap_or(m.spec));
    let h = handler(m.spec as usize, m.tag as usize);
    let gone = || format!("the node of {name} is gone");
    let link = link_of(id).ok_or_else(gone)?;
    if let Some(why) = link.problem(m.spec as usize, m.tag as usize) { return Err(format!("{} cannot go to the node {}: {why}", name_of(m.spec as usize, h), link.node.name)) }
    let mut out = vec![];
    put_number(there_of(id), &mut out);
    write_message(&m, &link, &mut out, false);
    drop(m);
    let found = exchange(link, h.ret, until, ("an answer from ", name), CALL, out);
    match found {
        Ok(v) => Ok(v.open(&[h.ret])[0]),
        Err(why) if why.is_empty() => Err(format!("{name}{} did not answer {} within {limit} ms", suffix(id), plain_name(h))),
        Err(why) => Err(why),
    }
}

/// What an actor on another node is, if it still runs.
pub fn kind_there(id: usize) -> Option<u32> {
    let link = link_of(id)?;
    let mut out = vec![];
    put_number(there_of(id), &mut out);
    match exchange(link, 0, moment(PATIENCE), ("an answer from ", "another node"), KIND, out).map_or(0, |v| v.words[0]) {
        0 => None,
        1 => Some(NO_KIND),
        kind => Some(link_of(id)?.fits.kinds.get(kind as usize - 2).copied().unwrap_or(NO_KIND)),
    }
}

/// The running actor hears when another one ends. Gives false if that one is on this node.
pub fn watch(at: i64) -> bool {
    let (now, who, kind) = (me().id, who(at), kind_at(at).unwrap_or(NO_KIND));
    let id = match (&who, shared(|| find(at))) {
        (Who::Id(id), _) => *id,
        (_, Some(id)) => id,
        (Who::Name((reg, _)), None) if is_across(*reg) => {
            shared(|| put(now, News::Down { reason: format!("nobody is registered as {}", shown(&who)), who, kind }));
            return true;
        }
        _ => return false,
    };
    if !is_far(id) { return false }
    let is_sent = link_of(id).is_some_and(|link| {
        let mut out = vec![];
        put_number(there_of(id), &mut out);
        put_number(now as u64, &mut out);
        shared(|| open(&link.watched).add(now, id, who.clone(), kind));
        // Either the one who cleans up tells it, or this does.
        link.push(WATCH, &out) || open(&link.watched).take(now, id).is_none()
    });
    if !is_sent { shared(|| put(now, News::Down { who, kind, reason: "its node is gone".into() })) }
    true
}

/// The answer to somebody over there, with a value that is written already.
pub(super) fn answer_far((id, call): (usize, u64), reply: Reply) -> bool {
    let Some(link) = link_of(id) else { return false };
    let mut out = vec![];
    put_number(there_of(id), &mut out);
    if call == RECEIPT { return link.push(RECEIPT_FOR, &out) }
    if call >= NOBODY { return false }
    if call >= CREDIT { link.credit(call - CREDIT); return true }
    put_number(call, &mut out);
    match reply {
        Reply::Written(v) => { out.push(VALUE); out.extend_from_slice(&v) }
        Reply::Failed(why) => { out.push(FAILED); put_bytes(why.as_bytes(), &mut out) }
        Reply::Value(_) => unreachable!("whoever makes it knows where it goes"),
    }
    link.push(REPLY, &out)
}

/// A value for somebody over there. The connection may be gone, and then nobody reads it.
pub(super) fn written(caller: usize, t: usize, value: i64) -> Reply {
    let mut out = vec![];
    if let Some(link) = link_of(caller) { write_values(&[value], &[t], &link, &mut out, false) }
    Reply::Written(out)
}

/// Tells somebody over there that an actor of this node ended.
pub fn down(watcher: usize, who: &Who, reason: &str) {
    let (Some(link), Who::Id(id)) = (link_of(watcher), who) else { return };
    let mut out = vec![];
    put_number(there_of(watcher), &mut out);
    put_number(*id as u64, &mut out);
    put_bytes(reason.as_bytes(), &mut out);
    link.push(DOWN, &out);
}

// ---- what comes in

/// Does what a frame says. Gives false if it is the last one.
fn take(link: &Arc<Link>, data: &[u8]) -> Res<bool> {
    let mut r = Reader(data);
    let node = link.node;
    let own = |n: u64| there_of(n as usize) as usize;
    match r.byte()? {
        PING => { link.push(PONG, &data[1..]); }
        PONG => link.latency.store(clock().saturating_sub(r.number()?).max(1), Ordering::Relaxed),
        CAST => {
            let (target, sender) = (there_of(r.number()? as usize), far(node, r.number()?));
            // Whoever sent it hears when it is done, so it knows how much is still to do here.
            let caller = (sender, if r.byte()? == 1 { RECEIPT } else { CREDIT + target });
            let m = read_message(link, &mut r)?;
            shared(|| if !m.is_some_and(|m| put_message(own(target), Message { caller: Some(caller), ..m })) { answer(caller, Reply::Failed(String::new())); });
        }
        CALL => {
            let (from, call, target) = (r.number()?, r.number()?, r.number()?);
            let caller = (far(node, from), call);
            let m = read_message(link, &mut r)?;
            shared(|| {
                let kind = actor(own(target)).map_or("an actor", |a| a.name);
                let why = match m {
                    None => format!("{kind} does not know this message"),
                    Some(m) => if put_message(own(target), Message { caller: Some(caller), ..m }) { return } else { format!("{kind} has stopped") },
                };
                answer(caller, Reply::Failed(why));
            });
        }
        REPLY => {
            let caller = (own(r.number()?), r.number()?);
            let ret = open(&link.pending).get(&caller).copied();
            // It gave up in the meantime.
            let Some(ret) = ret else { return Ok(true) };
            let reply = match r.byte()? {
                FAILED => Reply::Failed(r.text()?.into()),
                VALUE => Reply::Value(read_values(&[ret], link, &mut r)?),
                PLAIN => Reply::Value(Parcel { words: [r.number()? as i64].into(), _heap: None }),
                _ => return Err(Bad("no such reply")),
            };
            // Whoever asked may be gone, and then nobody else forgets it.
            open(&link.pending).remove(&caller);
            shared(|| answer(caller, reply));
        }
        ROOM => {
            let (target, n) = (r.number()?, r.number()? as u32);
            // The world first, and then the lock, like everybody.
            shared(|| {
                let mut all = open(&link.windows);
                let Some(w) = all.get_mut(&target) else { return };
                w.used = w.used.saturating_sub(n);
                let mut room = WINDOW.saturating_sub(w.used);
                // Some of those may be gone, and leave their place to the next.
                while room > 0 && let Some(id) = w.waiting.pop_front() { room -= wake(id) as u32 }
                if w.used == 0 && w.waiting.is_empty() { all.remove(&target); }
            });
        }
        RECEIPT_FOR => {
            let id = own(r.number()?);
            shared(|| answer((id, RECEIPT), Reply::Failed(String::new())));
        }
        WATCH => {
            let (target, watcher) = (own(r.number()?), far(node, r.number()?));
            shared(|| {
                if awake(target) && let Some(mut a) = grip(target) { return add_watcher(&mut a, watcher, Who::Id(target)) }
                down(watcher, &Who::Id(target), "it was gone already")
            });
        }
        DOWN => {
            let (watcher, id, reason) = (own(r.number()?), far(node, r.number()?), r.text()?);
            let found = open(&link.watched).take(watcher, id);
            if let Some((who, kind)) = found { shared(|| put(watcher, News::Down { who, kind, reason: reason.into() })) }
        }
        NAMED => {
            let (reg, name) = (registry_across(r.text()?), r.text()?);
            let (id, kind, since) = (far(node, r.number()?), r.number()? as usize, (r.number()? as i64, r.id()?));
            let kind = link.fits.kinds.get(kind).copied().unwrap_or(NO_KIND);
            if let Some(reg) = reg { hear_name(link, reg, name, Holder { id, kind, since }) }
        }
        UNNAMED => {
            let (reg, name, id) = (registry_across(r.text()?), r.text()?, far(node, r.number()?));
            let Some(reg) = reg else { return Ok(true) };
            locked(|w| {
                let mut all = open(&NAMES);
                change_name(&mut w.names[reg], &mut all, (reg, name.into()), |holders| holders.retain(|h| h.id != id));
            });
        }
        CLAIM => {
            let (from, call) = (r.number()?, r.number()?);
            let (across, name) = (r.text()?, r.text()?);
            // Whoever does not know this registry has no actor in it.
            let verdict = registry_across(across).map_or(GRANTED, |reg| judge(&(reg, name.into()), node.uid));
            plain_reply(link, from, call, verdict as u64);
        }
        KIND => {
            let (from, call, target) = (r.number()?, r.number()?, own(r.number()?));
            // Nothing, or one that is no actor, or which of them.
            let kind = shared(|| actor(target).filter(|a| !a.dormant).map(|a| kind_of(a.mine.job)));
            plain_reply(link, from, call, kind.map_or(0, |k| k.wrapping_add(1) as u64 + 1));
        }
        READY => {
            link.is_ready.store(true, Ordering::SeqCst);
            say(log::Level::Info, if link.observes { "a node observes this one" } else { "a node is here" }, vec![("node", &node.name)]);
            changed();
        }
        LISTENS => {
            let (name, form) = (r.text()?.to_string(), r.text()?.to_string());
            let mut wanted = open(&link.wanted);
            wanted.told.remove(&name);
            wanted.all.insert(name, form);
        }
        LEAVES => { open(&link.wanted).all.remove(r.text()?); }
        TOPIC => topics::hear(r.text()?, r.number()?, r.0),
        BYE => return Ok(false),
        _ => return Err(Bad("no such frame")),
    }
    Ok(true)
}

fn plain_reply(link: &Link, from: u64, call: u64, what: u64) {
    let mut out = vec![];
    put_number(from, &mut out);
    put_number(call, &mut out);
    out.push(PLAIN);
    put_number(what, &mut out);
    link.push(REPLY, &out);
}

/// For whoever is in `shared`. Gives whether anybody took it.
fn put_message(id: usize, m: Message) -> bool {
    if !awake(id) { return false }
    let Some(mut a) = grip(id) else { return false };
    if !is_one_of(kind_of(a.mine.job), m.spec as usize) { return false }
    a.mailbox.push_back(News::Message(m));
    tell_it(id, &mut a);
    true
}
