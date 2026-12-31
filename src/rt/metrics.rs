//! Numbers about a running program: what Eciton knows itself about actors, requests and memory, and
//! what the program counts. They go to a collector now and then, or out as a text for Prometheus,
//! and `eciton top` shows some of them.

use crate::rt::data::Data;
use crate::rt::otlp::{self, attributes, float, map, text, written, Complaints, Fields, Target};
use crate::rt::{actors, guests, system};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
use std::sync::{Condvar, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Up to where the parts of a histogram go, in seconds, as OpenTelemetry has it for HTTP.
const SECONDS: [f64; 14] = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0];
/// The same for numbers of a program, which can be anything.
const ANY: [f64; 22] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0];
/// So many groups one number can have. Whoever puts the name of a user into them would fill the memory.
const MOST: usize = 2000;

type Labels = Vec<(String, String)>;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Count(f64),
    Gauge(f64),
    Spread { bounds: &'static [f64], parts: Vec<u64>, sum: f64 },
}

struct Series {
    name: String,
    unit: &'static str, // as OpenTelemetry writes them: s, By, or something in {}
    help: &'static str,
    points: Vec<(Labels, Value)>,
}

// ---- HTTP, which many threads count at once

/// Each thread has one of its own, or cores would take turns with the same memory all the time.
#[repr(align(128))]
#[derive(Default)]
struct Spread {
    parts: [AtomicU64; SECONDS.len() + 1],
    ns: AtomicU64,
}

type Spreads = [Spread; 16];

const METHODS: [&str; 10] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "CONNECT", "TRACE", "_OTHER"];
const STATUSES: usize = 600;

/// The number of a method. Whoever asks can write anything, so the others are all one.
pub fn method(name: &str) -> usize {
    METHODS.iter().position(|m| *m == name).unwrap_or(METHODS.len() - 1)
}

/// How long requests took, by method and status.
pub struct Requests([[AtomicPtr<Spreads>; STATUSES]; METHODS.len()]);

pub static SERVER: Requests = Requests::new();
pub static CLIENT: Requests = Requests::new();

impl Requests {
    const fn new() -> Requests { Requests([const { [const { AtomicPtr::new(std::ptr::null_mut()) }; STATUSES] }; METHODS.len()]) }

    /// Status 0 is that there was no answer.
    pub fn add(&self, method: usize, status: u16, took: Duration) {
        let at = &self.0[method][(status as usize).min(STATUSES - 1)];
        let mut it = at.load(Ordering::Acquire);
        if it.is_null() {
            let new = Box::into_raw(Box::<Spreads>::default());
            it = match at.compare_exchange(std::ptr::null_mut(), new, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => new,
                Err(other) => {
                    drop(unsafe { Box::from_raw(new) });
                    other
                }
            };
        }
        let it = &unsafe { &*it }[actors::thread() % 16];
        it.parts[part_of(&SECONDS, took.as_secs_f64())].fetch_add(1, Ordering::Relaxed);
        it.ns.fetch_add(took.as_nanos() as u64, Ordering::Relaxed);
    }

    fn points(&self) -> Vec<(Labels, Value)> {
        let mut out = vec![];
        for (method, row) in METHODS.iter().zip(&self.0) {
            for (status, at) in row.iter().enumerate() {
                let Some(it) = (unsafe { at.load(Ordering::Acquire).as_ref() }) else { continue };
                let result = if status == 0 { ("error.type".into(), "no answer".into()) } else { ("http.response.status_code".into(), status.to_string()) };
                let value = Value::Spread { bounds: &SECONDS, parts: (0..=SECONDS.len()).map(|i| it.iter().map(|s| s.parts[i].load(Ordering::Relaxed)).sum()).collect(), sum: it.iter().map(|s| s.ns.load(Ordering::Relaxed)).sum::<u64>() as f64 / 1e9 };
                out.push((vec![("http.request.method".into(), method.to_string()), result], value));
            }
        }
        out
    }
}

fn part_of(bounds: &[f64], value: f64) -> usize {
    bounds.iter().position(|b| value <= *b).unwrap_or(bounds.len())
}

// ---- what a program counts

static OWN: Mutex<BTreeMap<String, BTreeMap<Labels, Value>>> = Mutex::new(BTreeMap::new());

fn own() -> MutexGuard<'static, BTreeMap<String, BTreeMap<Labels, Value>>> {
    OWN.lock().unwrap_or_else(|e| e.into_inner())
}

fn labels(fields: Fields) -> Result<Labels, String> {
    let mut all: Labels = fields.into_iter().map(|(k, v)| Ok((k.clone(), match v {
        Data::Text(s) | Data::Digits(s) => s.into_owned(),
        Data::Bool(b) => b.to_string(),
        Data::Int(n) => n.to_string(),
        Data::Null => String::new(),
        _ => return Err(format!("`{k}` is a list or something else with parts, and a number is only sorted by strings, integers and Bools")),
    }))).collect::<Result<_, String>>()?;
    all.sort();
    Ok(all)
}

fn change(name: &str, fields: Fields, first: Value, f: impl FnOnce(&mut Value)) -> Result<(), String> {
    let is_name = name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "_.".contains(c));
    if !is_name { return Err(format!("`{name}` cannot be the name of a number. It has letters, digits, `_` and `.`, and starts with a letter")) }
    let labels = labels(fields)?;
    let mut own = own();
    let all = own.entry(name.into()).or_default();
    let kind = |v: &Value| match v { Value::Count(_) => "counts", Value::Gauge(_) => "is a gauge", Value::Spread { .. } => "records" };
    if let Some(old) = all.values().next() && kind(old) != kind(&first) { return Err(format!("`{name}` {} already, so it needs another name here", kind(old))) }
    let labels = if all.len() < MOST || all.contains_key(&labels) { labels } else { vec![("overflow".into(), "true".into())] };
    f(all.entry(labels).or_insert(first));
    Ok(())
}

pub fn count(name: &str, amount: i64, fields: Fields) -> Result<(), String> {
    if amount < 0 { return Err(format!("`{name}` cannot count {amount}. What goes up and down is a gauge")) }
    change(name, fields, Value::Count(0.0), |v| if let Value::Count(n) = v { *n += amount as f64 })
}

pub fn gauge(name: &str, value: f64, fields: Fields) -> Result<(), String> {
    change(name, fields, Value::Gauge(0.0), |v| if let Value::Gauge(n) = v { *n = value })
}

pub fn record(name: &str, value: f64, fields: Fields) -> Result<(), String> {
    if value.is_nan() { return Err(format!("`{name}` cannot record NaN")) }
    change(name, fields, Value::Spread { bounds: &ANY, parts: vec![0; ANY.len() + 1], sum: 0.0 }, |v| if let Value::Spread { bounds, parts, sum } = v {
        parts[part_of(bounds, value)] += 1;
        *sum += value;
    })
}

// ---- all of it

static BEGAN: LazyLock<(i64, Instant)> = LazyLock::new(|| (system::now(), Instant::now()));

pub fn clock() -> f64 { BEGAN.1.elapsed().as_secs_f64() }

/// Memory in bytes, and how long all cores together worked.
fn process() -> (u64, f64) {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0);
    let used = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        [u.ru_utime, u.ru_stime].iter().map(|t| t.tv_sec as f64 + t.tv_usec as f64 / 1e6).sum()
    };
    (pages * unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64, used)
}

fn everything() -> Vec<Series> {
    let look = actors::look();
    let (memory, cpu) = process();
    let mut out = vec![];
    let mut add = |name: &str, unit, help, points: Vec<(Labels, Value)>| if !points.is_empty() { out.push(Series { name: name.into(), unit, help, points }) };
    let of = |f: &dyn Fn(&actors::Sort) -> Value| look.kinds.iter().map(|k| (vec![("actor".into(), k.name.clone())], f(k))).collect::<Vec<_>>();
    let one = |v: f64| vec![(vec![], Value::Gauge(v))];
    add("eciton.actors", "{actor}", "Actors that are there now", of(&|k| Value::Gauge(k.alive as f64)));
    add("eciton.actor.starts", "{start}", "Actors that started, also again after a crash", of(&|k| Value::Count(k.started as f64)));
    add("eciton.actor.crashes", "{crash}", "Actors that crashed", of(&|k| Value::Count(k.crashed as f64)));
    add("eciton.actor.messages", "{message}", "Messages that actors have done", of(&|k| Value::Count(k.handled as f64)));
    add("eciton.actor.busy", "s", "How long actors ran", of(&|k| Value::Count(k.busy as f64 / 1e9)));
    add("eciton.actor.memory", "By", "Memory of the actors for their own values", of(&|k| Value::Gauge(k.memory as f64)));
    add("eciton.actor.memory.largest", "By", "Memory of the one that has the most", of(&|k| Value::Gauge(k.largest as f64)));
    add("eciton.mailbox.messages", "{message}", "Messages that wait", of(&|k| Value::Gauge(k.waiting as f64)));
    add("eciton.mailbox.longest", "{message}", "Messages that wait for the one that has the most", of(&|k| Value::Gauge(k.longest as f64)));
    add("eciton.ready", "{actor}", "Actors that could run, and wait for a thread", one(look.ready as f64));
    add("eciton.threads", "{thread}", "Threads that run actors", one(look.threads as f64));
    add("eciton.connections.refused", "{connection}", "Connections for which there was no room", vec![(vec![], Value::Count(guests::refused() as f64))]);
    add("eciton.connections", "{connection}", "Connections and ports that are open", one(look.connections as f64));
    let (listeners, published, lost) = actors::topics::numbers();
    if listeners > 0 || published > 0 {
        add("eciton.topics.listeners", "{listener}", "Who listens to topics now", one(listeners as f64));
        add("eciton.topics.published", "{value}", "Values that somebody published here", vec![(vec![], Value::Count(published as f64))]);
        add("eciton.topics.lost", "{value}", "Values that a listener or another node was too slow for", vec![(vec![], Value::Count(lost as f64))]);
    }
    if actors::far::is_joined() {
        let nodes = actors::far::traffic();
        let to = |f: &dyn Fn(&actors::far::Traffic) -> Value| nodes.iter().map(|n| (vec![("node".into(), n.node.clone())], f(n))).collect::<Vec<_>>();
        add("eciton.cluster.nodes", "{node}", "Nodes of the cluster, with this one", one(actors::far::nodes().len() as f64));
        add("eciton.cluster.sent", "By", "What went to other nodes, before it was encrypted", to(&|n| Value::Count(n.sent as f64)));
        add("eciton.cluster.received", "By", "What came from other nodes", to(&|n| Value::Count(n.received as f64)));
        add("eciton.cluster.unsent", "By", "What waits to go to other nodes", to(&|n| Value::Gauge(n.unsent as f64)));
        let known = nodes.iter().filter(|n| n.latency > 0).map(|n| (vec![("node".into(), n.node.clone())], Value::Gauge(n.latency as f64 / 1e9))).collect();
        add("eciton.cluster.latency", "s", "How long it took to another node and back, looked at every 5 seconds", known);
    }
    add("process.memory.usage", "By", "Memory of the whole program", one(memory as f64));
    add("process.cpu.time", "s", "How long the cores worked for this program", vec![(vec![], Value::Count(cpu))]);
    add("process.uptime", "s", "How long the program runs", one(BEGAN.1.elapsed().as_secs_f64()));
    add("http.server.request.duration", "s", "How long requests took", SERVER.points());
    add("http.client.request.duration", "s", "How long other servers took to answer", CLIENT.points());
    for (name, all) in own().iter() { add(name, "", "", all.iter().map(|(l, v)| (l.clone(), v.clone())).collect()) }
    out
}

/// The way that Prometheus reads it.
pub fn as_text() -> String {
    let mut out = String::new();
    let mut seen = std::collections::BTreeSet::new();
    for s in everything() {
        let mut name = plain(&s.name);
        for (unit, word) in [("s", "_seconds"), ("By", "_bytes")] { if s.unit == unit && !name.ends_with(word) { name.push_str(word) } }
        let kind = match s.points[0].1 { Value::Count(_) => "counter", Value::Gauge(_) => "gauge", Value::Spread { .. } => "histogram" };
        if kind == "counter" && !name.ends_with("_total") { name.push_str("_total") }
        // `a.b` and `a_b` are the same here, and the whole page would be wrong.
        if !seen.insert(name.clone()) { continue }
        if !s.help.is_empty() { writeln!(out, "# HELP {name} {}", s.help).unwrap() }
        writeln!(out, "# TYPE {name} {kind}").unwrap();
        for (labels, value) in &s.points {
            let with = |more: Option<(&str, String)>| {
                let all: Vec<String> = labels.iter().map(|(k, v)| (plain(k), v.clone())).chain(more.map(|(k, v)| (k.into(), v))).map(|(k, v)| format!("{k}=\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))).collect();
                if all.is_empty() { String::new() } else { format!("{{{}}}", all.join(",")) }
            };
            match value {
                Value::Count(n) | Value::Gauge(n) => writeln!(out, "{name}{} {n}", with(None)).unwrap(),
                Value::Spread { bounds, parts, sum } => {
                    let mut so_far = 0;
                    for (i, n) in parts.iter().enumerate() {
                        so_far += n;
                        writeln!(out, "{name}_bucket{} {so_far}", with(Some(("le", bounds.get(i).map_or("+Inf".into(), f64::to_string))))).unwrap();
                    }
                    writeln!(out, "{name}_sum{0} {sum}\n{name}_count{0} {so_far}", with(None)).unwrap();
                }
            }
        }
    }
    out
}

fn plain(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if s.starts_with(|c: char| c.is_ascii_digit()) { format!("_{s}") } else { s }
}

fn as_otlp(all: &[Series], start: i64, now: i64) -> String {
    let ns = |ms: i64| text(&(ms as i128 * 1_000_000).to_string());
    let list = |all: Vec<Data<'static>>| Data::List(all);
    let metrics = all.iter().map(|s| {
        let points = s.points.iter().map(|(labels, value)| {
            let fields: Fields = labels.iter().map(|(k, v)| (k.clone(), if k == "http.response.status_code" { Data::Int(v.parse().unwrap_or(0)) } else { text(v) })).collect();
            let mut one = vec![("attributes", attributes(&fields)), ("startTimeUnixNano", ns(start)), ("timeUnixNano", ns(now))];
            match value {
                Value::Count(n) | Value::Gauge(n) => one.push(("asDouble", float(*n))),
                Value::Spread { bounds, parts, sum } => one.extend([
                    ("count", text(&parts.iter().sum::<u64>().to_string())), ("sum", float(*sum)),
                    ("bucketCounts", list(parts.iter().map(|p| text(&p.to_string())).collect())), ("explicitBounds", list(bounds.iter().map(|b| Data::Float(*b)).collect())),
                ]),
            }
            map(one)
        }).collect();
        // Everything counts from the start of the program: 2 is cumulative.
        let (kind, about) = match s.points[0].1 {
            Value::Count(_) => ("sum", vec![("aggregationTemporality", Data::Int(2)), ("isMonotonic", Data::Bool(true)), ("dataPoints", list(points))]),
            Value::Gauge(_) => ("gauge", vec![("dataPoints", list(points))]),
            Value::Spread { .. } => ("histogram", vec![("aggregationTemporality", Data::Int(2)), ("dataPoints", list(points))]),
        };
        map(vec![("name", text(&s.name)), ("description", text(s.help)), ("unit", text(s.unit)), (kind, map(about))])
    }).collect();
    otlp::whole(&otlp::RESOURCE, "resourceMetrics", "scopeMetrics", vec![otlp::scope("eciton", "metrics", metrics)])
}

// ---- to a collector

static IS_CLOSING: Mutex<(bool, bool)> = Mutex::new((false, false)); // and whether the last one is sent
static BELL: Condvar = Condvar::new();
static IS_ON: AtomicBool = AtomicBool::new(false);

/// Looks at everything once a minute, or as often as the environment says.
pub fn start() {
    LazyLock::force(&BEGAN);
    let Some(target) = Target::of("metrics") else { return };
    let pause = Duration::from_millis(otlp::number("OTEL_METRIC_EXPORT_INTERVAL", 60_000) as u64);
    IS_ON.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        let mut complaints = Complaints::default();
        loop {
            let closing = |c: &mut (bool, bool)| !c.0;
            let (state, _) = BELL.wait_timeout_while(IS_CLOSING.lock().unwrap_or_else(|e| e.into_inner()), pause, closing).unwrap_or_else(|e| e.into_inner());
            let is_last = state.0;
            drop(state);
            if let Err((_, why)) = target.post(&as_otlp(&everything(), BEGAN.0, system::now()), is_last.then_some(Duration::from_secs(4))) { complaints.add("metrics", &why, 1) }
            if is_last {
                IS_CLOSING.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
                return BELL.notify_all();
            }
        }
    });
}

/// Sends the last numbers, which a short program never came to.
pub fn close(until: Instant) {
    if !IS_ON.load(Ordering::SeqCst) { return }
    let mut state = IS_CLOSING.lock().unwrap_or_else(|e| e.into_inner());
    state.0 = true;
    BELL.notify_all();
    drop(BELL.wait_timeout_while(state, until.saturating_duration_since(Instant::now()), |c| !c.1).unwrap_or_else(|e| e.into_inner()));
}

// ---- why actors crashed

/// All crashes of one kind of actor at one place in the program.
struct Crash {
    sort: usize,
    place: String,
    reason: String, // of the last one
    count: u64,
    last: i64,
}

/// So many places are kept. After that the one goes where nothing happened for longest.
const PLACES: usize = 100;
/// A reason can hold anything, so only its beginning is kept.
const LONGEST_REASON: usize = 500;

static CRASHES: Mutex<Vec<Crash>> = Mutex::new(vec![]);

pub fn note_crash(sort: usize, reason: &str, place: &str) {
    let mut reason: String = reason.chars().take(LONGEST_REASON + 1).collect();
    if reason.chars().count() > LONGEST_REASON { reason.pop(); reason.push('…') }
    let now = system::now();
    let mut all = CRASHES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = all.iter_mut().find(|c| c.sort == sort && c.place == place) {
        (c.reason, c.count, c.last) = (reason, c.count + 1, now);
        return;
    }
    if all.len() >= PLACES && let Some(i) = (0..all.len()).min_by_key(|i| all[*i].last) { all.swap_remove(i); }
    all.push(Crash { sort, place: place.into(), reason, count: 1, last: now });
}

// ---- for `eciton top`

/// What it wants to know, as JSON.
fn snapshot() -> String {
    let look = actors::look();
    let longest = look.mailboxes.iter().map(|(n, name)| map(vec![("name", text(name)), ("waiting", Data::Int(*n as i64))])).collect();
    let mut all = numbers(look);
    all.push(("mailboxes", Data::List(longest)));
    written(&map(all))
}

/// The same for other nodes, which know this one by more than its name.
pub fn report() -> String {
    let mut all = numbers(actors::look());
    all.retain(|(k, _)| *k != "node");
    if let Some((name, id)) = actors::far::nodes().first() { all.push(("node", map(vec![("name", text(name)), ("id", text(id))]))) }
    written(&map(all))
}

fn numbers(look: actors::Look) -> Vec<(&'static str, Data<'static>)> {
    let (memory, cpu) = process();
    let int = |n: u64| Data::Int(n as i64);
    let kinds = look.kinds.iter().map(|k| map(vec![
        ("name", text(&k.name)), ("alive", int(k.alive)), ("started", int(k.started)), ("crashed", int(k.crashed)), ("handled", int(k.handled)), ("busy", int(k.busy)),
        ("waiting", int(k.waiting)), ("longest", int(k.longest)), ("memory", int(k.memory)), ("largest", int(k.largest)),
    ])).collect();
    let mut parts = vec![0; SECONDS.len() + 1];
    let mut errors = 0;
    for (labels, value) in SERVER.points() {
        let Value::Spread { parts: more, .. } = value else { continue };
        if labels[1].1.starts_with('5') { errors += more.iter().sum::<u64>() }
        parts.iter_mut().zip(more).for_each(|(a, b)| *a += b);
    }
    let crashes = CRASHES.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|c| map(vec![
        ("name", text(actors::name_of_sort(c.sort))), ("place", text(&c.place)), ("reason", text(&c.reason)), ("count", int(c.count)), ("last", Data::Int(c.last)),
    ])).collect();
    let nodes = if actors::far::is_joined() { actors::far::traffic() } else { vec![] };
    let nodes = nodes.iter().map(|n| map(vec![("name", text(&n.node)), ("latency", int(n.latency)), ("sent", int(n.sent)), ("received", int(n.received)), ("unsent", int(n.unsent))])).collect();
    vec![
        ("pid", int(std::process::id().into())), ("name", text(&otlp::RESOURCE[0].1)), ("uptime", int(BEGAN.1.elapsed().as_nanos() as u64)), ("cpu", int((cpu * 1e9) as u64)), ("memory", int(memory)),
        ("threads", int(look.threads as u64)), ("ready", int(look.ready as u64)), ("connections", int(look.connections as u64)), ("kinds", Data::List(kinds)),
        ("requests", Data::List(parts.into_iter().map(int).collect())), ("bounds", Data::List(SECONDS.iter().map(|b| Data::Float(*b)).collect())), ("errors", int(errors)),
        ("node", actors::far::name().map_or(Data::Null, text)), ("nodes", Data::List(nodes)),
        ("refused", int(guests::refused())), ("crashes", Data::List(crashes)),
    ]
}

/// A folder that nobody else can read or write, for what `eciton top` asks for.
pub fn folder() -> Option<std::path::PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let user = unsafe { libc::getuid() };
    let dir = match system::env("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) { Some(d) => std::path::Path::new(&d).join("eciton"), None => format!("/tmp/eciton-{user}").into() };
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    // In /tmp, somebody else could have been there first.
    let about = std::fs::symlink_metadata(&dir).ok()?;
    (about.is_dir() && about.uid() == user && about.mode() & 0o077 == 0).then_some(dir)
}

/// Somebody asked with a signal.
pub fn answer() {
    let Some(dir) = folder() else { return };
    let (file, part) = (dir.join(format!("{}.json", std::process::id())), dir.join(format!("{}.part", std::process::id())));
    if std::fs::write(&part, snapshot()).is_ok() { let _ = std::fs::rename(part, file); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_parts() {
        assert_eq!([0.0, 0.005, 0.0051, 10.0, 11.0].map(|v| part_of(&SECONDS, v)), [0, 0, 1, 13, 14]);
        let all = Requests::new();
        all.add(method("GET"), 200, Duration::from_millis(3));
        all.add(method("GET"), 200, Duration::from_millis(30));
        all.add(method("HACK"), 9999, Duration::ZERO);
        let points = all.points();
        assert_eq!(points.len(), 2);
        assert!(matches!(&points[0].1, Value::Spread { parts, sum, .. } if parts[0] == 1 && parts[3] == 1 && (sum - 0.033).abs() < 1e-9));
        assert_eq!(points[1].0[0].1, "_OTHER");
    }

    #[test]
    fn keeps_why_actors_crashed() {
        for i in 0..3 { note_crash(1, &format!("no {i}"), "a.etn:1") }
        note_crash(1, &"é".repeat(LONGEST_REASON * 2), "a.etn:2");
        for i in 0..PLACES * 2 { note_crash(0, "x", &format!("b.etn:{i}")) }
        note_crash(0, &"y".repeat(LONGEST_REASON), "a.etn:3");
        let all = CRASHES.lock().unwrap();
        assert_eq!(all.len(), PLACES);
        assert_eq!(all.last().unwrap().reason.len(), LONGEST_REASON);
        drop(all);
        CRASHES.lock().unwrap().clear();
        for i in 0..3 { note_crash(1, &format!("no {i}"), "a.etn:1") }
        note_crash(1, &"é".repeat(LONGEST_REASON * 2), "a.etn:2");
        let all = CRASHES.lock().unwrap();
        assert_eq!((all.len(), all[0].count, &*all[0].reason), (2, 3, "no 2"));
        assert_eq!((all[1].reason.chars().count(), all[1].reason.ends_with('…')), (LONGEST_REASON + 1, true));
    }

    #[test]
    fn keeps_what_a_program_counts() {
        let by = |k: &str, v: &str| vec![(k.to_string(), text(v))];
        count("t.orders", 2, by("kind", "new")).unwrap();
        count("t.orders", 3, by("kind", "new")).unwrap();
        assert_eq!(own()["t.orders"].values().collect::<Vec<_>>(), [&Value::Count(5.0)]);
        assert!(gauge("t.orders", 1.0, vec![]).unwrap_err().contains("`t.orders` counts already"));
        assert!(count("t.orders", -1, vec![]).is_err() && count("no name", 1, vec![]).is_err() && record("t.x", f64::NAN, vec![]).is_err());
        assert!(count("t.x", 1, vec![("a".into(), Data::List(vec![]))]).is_err());
        for i in 0..MOST + 50 { count("t.many", 1, by("user", &i.to_string())).unwrap() }
        let all = own()["t.many"].clone();
        assert_eq!((all.len(), &all[&vec![("overflow".to_string(), "true".to_string())]]), (MOST + 1, &Value::Count(50.0)));
    }
}
