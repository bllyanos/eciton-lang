//! Traces, after OpenTelemetry: what happened for one request, through all actors that had a part in
//! it. Every message carries where it comes from, and whoever takes it goes on from there. Without a
//! collector there are none, and then all of this is one question whether a pointer is there.

use crate::rt::data::Data;
use crate::rt::otlp::{self, attributes, map, text, Export, Fields};
use crate::rt::system;
use crate::rt::wire::{Reader, Res};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Internal = 1, Server = 2, Client = 3, Consumer = 5 }

/// What others add to a span while it is open.
#[derive(Default)]
pub struct Notes {
    name: Option<String>,
    fields: Fields,
}

/// Where something belongs. What follows from it becomes a child of `span`.
#[derive(Clone)]
pub struct Context {
    pub trace: u128,
    pub span: u64,
    is_kept: bool, // whether anybody wants to see it
    notes: Option<Arc<Mutex<Notes>>>,
}

/// Something that has begun and is not over.
pub struct Open {
    pub context: Context,
    parent: u64,
    kind: Kind,
    name: String,
    start: i64,
    since: Instant,
    fields: Fields,
}

struct Span {
    trace: u128,
    id: u64,
    parent: u64,
    kind: Kind,
    name: String,
    start: i64,
    took: Duration,
    fields: Fields,
    problem: Option<String>,
}

enum Sampler { All, None, Some(f64) }

struct Settings {
    export: Arc<Export<Span>>,
    first: Sampler,
    asks_parent: bool,
}

static SETTINGS: LazyLock<Option<Settings>> = LazyLock::new(|| {
    let export = Export::start("traces", "BSP", 5_000, as_otlp)?;
    let name = otlp::env("OTEL_TRACES_SAMPLER").unwrap_or("parentbased_always_on".into());
    let part = || otlp::env("OTEL_TRACES_SAMPLER_ARG").and_then(|v| v.parse().ok()).filter(|p| (0.0..=1.0).contains(p)).unwrap_or(1.0);
    let first = match name.strip_prefix("parentbased_").unwrap_or(&name) {
        "always_off" => Sampler::None,
        "traceidratio" => Sampler::Some(part()),
        _ => Sampler::All,
    };
    Some(Settings { export, first, asks_parent: name.starts_with("parentbased_") })
});

/// Nanoseconds since 1970.
fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |t| t.as_nanos() as i64)
}

/// Nobody has to be unable to guess it, but no two may be the same, also in other programs.
fn new_id() -> u64 {
    static START: LazyLock<u64> = LazyLock::new(|| u64::from_le_bytes(system::random_bytes(8).try_into().unwrap()));
    static COUNT: AtomicU64 = AtomicU64::new(1);
    loop {
        let mut x = START.wrapping_add(COUNT.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        if x != 0 { return x }
    }
}

/// `00-<trace>-<span>-<flags>`, as the header `traceparent` has it.
fn read_parent(s: &str) -> Option<Context> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    let [version, trace, span, flags, ..] = parts[..] else { return None };
    let is_hex = |s: &str, n| s.len() == n && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !is_hex(version, 2) || version == "ff" || version == "00" && parts.len() != 4 || !is_hex(trace, 32) || !is_hex(span, 16) || !is_hex(flags, 2) { return None }
    let (trace, span) = (u128::from_str_radix(trace, 16).ok()?, u64::from_str_radix(span, 16).ok()?);
    if trace == 0 || span == 0 { return None }
    Some(Context { trace, span, is_kept: u8::from_str_radix(flags, 16).ok()? & 1 == 1, notes: None })
}

impl Context {
    /// For another node.
    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.trace.to_le_bytes());
        out.extend(self.span.to_le_bytes());
        out.push(self.is_kept as u8);
    }

    pub fn read(from: &mut Reader) -> Res<Context> {
        Ok(Context { trace: from.id()?, span: u64::from_le_bytes(from.take(8)?.try_into().unwrap()), is_kept: from.byte()? != 0, notes: None })
    }

    pub fn header(&self) -> String {
        format!("00-{:032x}-{:016x}-{:02x}", self.trace, self.span, self.is_kept as u8)
    }

    fn with_notes(&self, f: impl FnOnce(&mut Notes)) {
        if let Some(n) = &self.notes { f(&mut n.lock().unwrap_or_else(|e| e.into_inner())) }
    }

    pub fn note(&self, fields: Fields) {
        self.with_notes(|n| {
            // Somebody who does it in a loop should not fill the memory.
            let left = 128usize.saturating_sub(n.fields.len());
            n.fields.extend(fields.into_iter().take(left))
        })
    }

    pub fn rename(&self, name: &str) { self.with_notes(|n| n.name = Some(name.into())) }
}

/// Begins something new, or the next step of what came before. `None` if nobody collects them.
pub fn begin(parent: Option<&Context>, kind: Kind, name: impl Into<String>) -> Option<Open> {
    let settings = SETTINGS.as_ref()?;
    // Only at its beginning does somebody decide about a trace.
    Some(open(settings, parent.cloned(), false, kind, name.into()))
}

/// The same for a request, which can belong to a trace of another program.
pub fn begin_request(headers: &[(String, String)], method: &str, path: &str) -> Option<Open> {
    let settings = SETTINGS.as_ref()?;
    let mut all = headers.iter().filter(|h| h.0.eq_ignore_ascii_case("traceparent"));
    let parent = all.next().filter(|_| all.next().is_none()).and_then(|h| read_parent(&h.1));
    let mut open = open(settings, parent, true, Kind::Server, method.into());
    open.add("http.request.method", text(method));
    open.add("url.path", text(path));
    Some(open)
}

fn open(settings: &Settings, parent: Option<Context>, is_foreign: bool, kind: Kind, name: String) -> Open {
    let trace = parent.as_ref().map_or_else(|| (new_id() as u128) << 64 | new_id() as u128, |p| p.trace);
    let is_kept = match &parent {
        Some(p) if !is_foreign || settings.asks_parent => p.is_kept,
        _ => match settings.first {
            Sampler::All => true,
            Sampler::None => false,
            // By its number, so every program that has a part in it decides the same.
            Sampler::Some(part) => ((trace as u64) >> 1) as f64 <= part * (1u64 << 63) as f64 && part > 0.0,
        },
    };
    let context = Context { trace, span: new_id(), is_kept, notes: is_kept.then(Default::default) };
    Open { context, parent: parent.map_or(0, |p| p.span), kind, name, start: now(), since: Instant::now(), fields: vec![] }
}

impl Open {
    pub fn add(&mut self, name: &str, value: Data<'static>) {
        if self.context.is_kept { self.fields.push((name.into(), value)) }
    }

    /// It is over, and maybe something went wrong.
    pub fn end(mut self, problem: Option<String>) {
        if !self.context.is_kept { return }
        let Some(settings) = SETTINGS.as_ref() else { return };
        let mut name = self.name;
        self.context.with_notes(|n| {
            self.fields.append(&mut n.fields);
            if let Some(other) = n.name.take() { name = other }
        });
        settings.export.add(Span { trace: self.context.trace, id: self.context.span, parent: self.parent, kind: self.kind, name, start: self.start, took: self.since.elapsed(), fields: self.fields, problem });
    }

    /// The end of a request, or of an answer to one: from 500 on it is a problem of the server.
    pub fn end_with(mut self, status: u16) {
        self.add("http.response.status_code", Data::Int(status.into()));
        let is_bad = status >= if self.kind == Kind::Client { 400 } else { 500 };
        self.end(is_bad.then(String::new));
    }
}

fn as_otlp(all: &[Span]) -> String {
    let spans = all.iter().map(|s| {
        let mut one = vec![("traceId", text(&format!("{:032x}", s.trace))), ("spanId", text(&format!("{:016x}", s.id)))];
        if s.parent != 0 { one.push(("parentSpanId", text(&format!("{:016x}", s.parent)))) }
        one.extend([
            ("name", text(&s.name)), ("kind", Data::Int(s.kind as i64)), ("startTimeUnixNano", text(&s.start.to_string())), ("endTimeUnixNano", text(&(s.start + s.took.as_nanos() as i64).to_string())),
            ("attributes", attributes(&s.fields)), ("flags", Data::Int(1)),
        ]);
        if let Some(why) = &s.problem {
            let mut status = vec![("code", Data::Int(2))];
            if !why.is_empty() { status.push(("message", text(why))) }
            one.push(("status", map(status)));
        }
        map(one)
    }).collect();
    otlp::whole(&otlp::RESOURCE, "resourceSpans", "scopeSpans", vec![otlp::scope("amerta", "spans", spans)])
}

pub fn close(until: Instant) {
    if let Some(Some(settings)) = LazyLock::get(&SETTINGS) { settings.export.close(until) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_a_request_comes_from() {
        let good = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        assert_eq!(read_parent(good).unwrap().header(), good);
        assert!(!read_parent(&good.replace("-01", "-00")).unwrap().is_kept);
        assert!(read_parent(&good.replacen("00", "cc", 1).replace("-01", "-01-more")).is_some());
        for bad in ["", "00", &good.replacen("00", "ff", 1), &good.to_uppercase(), &format!("{good}-more"), "00-00000000000000000000000000000000-b7ad6b7169203331-01", "00-0af7651916cd43dd8448eb211c80319c-0000000000000000-01", "00-0af7651916cd43dd8448eb211c80319-b7ad6b7169203331-01"] { assert!(read_parent(bad).is_none(), "{bad}") }
    }

    #[test]
    fn takes_only_a_part() {
        let settings = |part| Settings { export: Export::start_for_tests(as_otlp), first: Sampler::Some(part), asks_parent: true };
        let kept = |s: &Settings| (0..10_000).filter(|_| open(s, None, false, Kind::Internal, String::new()).context.is_kept).count();
        assert_eq!((kept(&settings(0.0)), kept(&settings(1.0))), (0, 10_000));
        assert!((2_200..2_800).contains(&kept(&settings(0.25))));
        let parent = read_parent("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01").unwrap();
        let next = open(&settings(0.0), Some(parent.clone()), true, Kind::Server, String::new());
        assert!(next.context.is_kept && next.context.trace == parent.trace && next.parent == parent.span && next.context.span != parent.span);
    }
}
