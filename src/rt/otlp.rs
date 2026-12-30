//! The way to a collector of OpenTelemetry, for logs, metrics and traces: what the environment says
//! about it, how values are written, and a queue that never holds up the program.

use crate::rt::data::Data;
use crate::rt::{client, json, log, system};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

pub type Fields = Vec<(String, Data<'static>)>;

/// What the program is called, where the environment does not say it.
pub static NAME: OnceLock<String> = OnceLock::new();

/// What is the same for everything this program says. The name of the service comes first.
pub static RESOURCE: LazyLock<Vec<(String, String)>> = LazyLock::new(|| resource(&env));

pub fn env(name: &str) -> Option<String> {
    system::env(name).filter(|v| !v.is_empty())
}

pub fn number(name: &str, usual: usize) -> usize {
    env(name).and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(usual)
}

/// `a=1,b=2`, with `%..` for what cannot stand there.
fn pairs(s: &str) -> Vec<(String, String)> {
    s.split(',').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().into(), unescaped(v.trim()))).filter(|(k, _): &(String, _)| !k.is_empty()).collect()
}

fn unescaped(s: &str) -> String {
    let mut out = vec![];
    let mut rest = s.as_bytes();
    while let Some((b, after)) = rest.split_first() {
        let code = after.get(..2).filter(|_| *b == b'%').and_then(|d| std::str::from_utf8(d).ok()).and_then(|d| u8::from_str_radix(d, 16).ok());
        out.push(code.unwrap_or(*b));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn resource(env: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut all = pairs(&env("OTEL_RESOURCE_ATTRIBUTES").unwrap_or_default());
    let named = all.iter().position(|(k, _)| k == "service.name").map(|i| all.remove(i).1);
    let name = env("OTEL_SERVICE_NAME").or(named).or_else(|| NAME.get().cloned()).unwrap_or_else(|| "eciton".into());
    all.insert(0, ("service.name".into(), name));
    all
}

// ---- how it is written

pub fn text(s: &str) -> Data<'static> { Data::Text(s.to_string().into()) }

pub fn map(all: Vec<(&'static str, Data<'static>)>) -> Data<'static> {
    Data::Map(all.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

pub fn written(data: &Data) -> String {
    let mut out = String::new();
    // Only what is too deep to write fails, and that was read before.
    let _ = json::write(data, None, &mut out);
    out
}

/// What came with a message. Only a struct and a map have names for what is in them.
pub fn fields(data: Data<'static>) -> Fields {
    match with_numbers(data) {
        Data::Null => vec![],
        Data::Map(all) => all.into_iter().map(|(k, v)| (k.into_owned(), v)).collect(),
        other => vec![("value".into(), other)],
    }
}

/// JSON has no NaN and no infinity. OTLP writes them as texts, and one of them must not spoil the whole line or
/// batch that it stands in.
fn with_numbers(data: Data<'static>) -> Data<'static> {
    match data {
        Data::Float(f) => float(f),
        Data::List(all) => Data::List(all.into_iter().map(with_numbers).collect()),
        Data::Map(all) => Data::Map(all.into_iter().map(|(k, v)| (k, with_numbers(v))).collect()),
        other => other,
    }
}

pub fn float(f: f64) -> Data<'static> {
    if f.is_finite() { Data::Float(f) } else { text(if f.is_nan() { "NaN" } else if f > 0.0 { "Infinity" } else { "-Infinity" }) }
}

/// A value the way OTLP writes it in JSON.
pub fn any_value(data: &Data) -> Data<'static> {
    let of = |kind, value| map(vec![(kind, value)]);
    match data {
        Data::Null => map(vec![]),
        Data::Bool(b) => of("boolValue", Data::Bool(*b)),
        // Numbers with 64 bits are texts, as JavaScript would round them.
        Data::Int(n) => of("intValue", text(&n.to_string())),
        Data::Float(f) => of("doubleValue", Data::Float(*f)),
        Data::Digits(s) => of("stringValue", text(s)),
        Data::Text(s) => of("stringValue", text(s)),
        Data::Bytes(b) => of("bytesValue", text(&crate::rt::bytes::base64(b))),
        Data::List(all) => of("arrayValue", of("values", Data::List(all.iter().map(any_value).collect()))),
        Data::Map(all) => of("kvlistValue", of("values", Data::List(all.iter().map(|(k, v)| named(k, any_value(v))).collect()))),
    }
}

fn named(key: &str, value: Data<'static>) -> Data<'static> {
    map(vec![("key", text(key)), ("value", value)])
}

pub fn attributes(fields: &Fields) -> Data<'static> {
    Data::List(fields.iter().map(|(k, v)| named(k, any_value(v))).collect())
}

/// One request: what the program is, and then what stands in each scope.
pub fn whole(resource: &[(String, String)], all: &'static str, scopes: &'static str, each: Vec<Data<'static>>) -> String {
    let resource = Data::List(resource.iter().map(|(k, v)| named(k, any_value(&text(v)))).collect());
    written(&map(vec![(all, Data::List(vec![map(vec![("resource", map(vec![("attributes", resource)])), (scopes, Data::List(each))])]))]))
}

pub fn scope(name: &str, what: &'static str, all: Vec<Data<'static>>) -> Data<'static> {
    map(vec![("scope", map(vec![("name", text(name))])), (what, Data::List(all))])
}

// ---- where it goes

pub struct Target {
    signal: &'static str, // logs, metrics or traces
    url: String,
    headers: Vec<(String, String)>,
    timeout: Duration,
}

impl Target {
    /// None if nobody wants to have it.
    pub fn of(signal: &'static str) -> Option<Target> {
        let own = |what: &str| env(&format!("OTEL_EXPORTER_OTLP_{}_{what}", signal.to_uppercase())).or_else(|| (what != "ENDPOINT").then(|| env(&format!("OTEL_EXPORTER_OTLP_{what}"))).flatten());
        if env("OTEL_SDK_DISABLED").is_some_and(|v| v.eq_ignore_ascii_case("true")) || env(&format!("OTEL_{}_EXPORTER", signal.to_uppercase())).is_some_and(|v| v == "none") { return None }
        let url = own("ENDPOINT").or_else(|| env("OTEL_EXPORTER_OTLP_ENDPOINT").map(|e| format!("{}/v1/{signal}", e.trim_end_matches('/'))))?;
        Some(Target {
            signal, url,
            headers: std::iter::once(("content-type".into(), "application/json".into())).chain(pairs(&own("HEADERS").unwrap_or_default())).collect(),
            timeout: Duration::from_millis(own("TIMEOUT").and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(10_000)),
        })
    }

    /// Sends it once. The mistake says whether it is worth trying again.
    pub fn post(&self, body: &str, left: Option<Duration>) -> Result<(), (bool, String)> {
        let timeout = left.map_or(self.timeout, |l| l.min(self.timeout));
        match client::send(client::Asked { method: "POST".into(), url: self.url.clone(), headers: self.headers.clone(), body: client::Body::Whole(body.into()), timeout, follows: false }) {
            Ok(page) if (200..300).contains(&page.status) => Ok(()),
            Ok(page) => Err((matches!(page.status, 429 | 502 | 503 | 504), format!("{} answers with status {}", self.url, page.status))),
            Err(why) => Err((true, why)),
        }
    }
}

/// Says that something got lost, but only now and then.
#[derive(Default)]
pub struct Complaints {
    last: Option<Instant>,
    lost: usize,
}

impl Complaints {
    pub fn add(&mut self, signal: &'static str, why: &str, lost: usize) {
        self.lost += lost;
        // Once a minute is enough for whoever reads the error output.
        if self.last.is_some_and(|c| c.elapsed() <= Duration::from_secs(60)) { return }
        self.last = Some(Instant::now());
        log::complain(&format!("{signal} do not reach the collector"), vec![("reason".into(), text(why)), ("lost".into(), Data::Int(self.lost as i64))]);
        self.lost = 0;
    }
}

struct Queue<T> {
    waiting: VecDeque<T>,
    is_busy: bool,
    lost: usize,
    /// How long is left to send what is there, once the program is over.
    until: Option<Instant>,
}

/// Sends things in groups, from a thread of its own.
pub struct Export<T> {
    target: Target,
    delay: Duration,
    most: usize,
    group: usize,
    write: fn(&[T]) -> String,
    queue: Mutex<Queue<T>>,
    news: Condvar,
    empty: Condvar,
}

impl<T: Send + 'static> Export<T> {
    /// `prefix` is what OpenTelemetry calls the settings of this queue.
    pub fn start(signal: &'static str, prefix: &str, delay: usize, write: fn(&[T]) -> String) -> Option<Arc<Export<T>>> {
        let export = Arc::new(Export {
            target: Target::of(signal)?,
            delay: Duration::from_millis(number(&format!("OTEL_{prefix}_SCHEDULE_DELAY"), delay) as u64),
            most: number(&format!("OTEL_{prefix}_MAX_QUEUE_SIZE"), 2_048),
            group: number(&format!("OTEL_{prefix}_MAX_EXPORT_BATCH_SIZE"), 512),
            write,
            queue: Mutex::new(Queue { waiting: VecDeque::new(), is_busy: false, lost: 0, until: None }), news: Condvar::new(), empty: Condvar::new(),
        });
        let its = export.clone();
        std::thread::spawn(move || its.work());
        Some(export)
    }

    /// One that sends nothing anywhere.
    #[cfg(test)]
    pub fn start_for_tests(write: fn(&[T]) -> String) -> Arc<Export<T>> {
        let target = Target { signal: "traces", url: String::new(), headers: vec![], timeout: Duration::ZERO };
        Arc::new(Export { target, delay: Duration::ZERO, most: 0, group: 1, write, queue: Mutex::new(Queue { waiting: VecDeque::new(), is_busy: false, lost: 0, until: None }), news: Condvar::new(), empty: Condvar::new() })
    }

    fn lock(&self) -> MutexGuard<'_, Queue<T>> { self.queue.lock().unwrap_or_else(|e| e.into_inner()) }

    pub fn add(&self, one: T) {
        let mut q = self.lock();
        if q.waiting.len() >= self.most { q.lost += 1 } else { q.waiting.push_back(one) }
        if q.waiting.len() == 1 || q.waiting.len() == self.group { self.news.notify_all() }
    }

    fn work(&self) {
        let mut complaints = Complaints::default();
        loop {
            let mut q = self.lock();
            while q.waiting.is_empty() { q = self.news.wait(q).unwrap_or_else(|e| e.into_inner()) }
            // Others may come soon, and go along.
            let start = Instant::now();
            while q.waiting.len() < self.group && q.until.is_none() && let Some(left) = self.delay.checked_sub(start.elapsed()).filter(|l| !l.is_zero()) {
                q = self.news.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0;
            }
            let count = q.waiting.len().min(self.group);
            let group: Vec<T> = q.waiting.drain(..count).collect();
            q.is_busy = true;
            drop(q);
            let sent = self.send(&group);
            let mut q = self.lock();
            q.is_busy = false;
            let lost = std::mem::take(&mut q.lost);
            if q.waiting.is_empty() { self.empty.notify_all() }
            drop(q);
            match sent {
                Err(why) => complaints.add(self.target.signal, &why, lost + count),
                Ok(()) if lost > 0 => complaints.add(self.target.signal, "there are more than it takes", lost),
                Ok(()) => {}
            }
        }
    }

    /// Tries it a few times if the collector may only be busy or starting again.
    fn send(&self, group: &[T]) -> Result<(), String> {
        let body = (self.write)(group);
        let mut pause = Duration::from_millis(500);
        for attempt in 1.. {
            let until = self.lock().until;
            let why = match self.target.post(&body, until.map(|u| u.saturating_duration_since(Instant::now()))) {
                Ok(()) => return Ok(()),
                Err((false, why)) => return Err(why),
                Err((true, why)) => why,
            };
            if attempt == 4 || until.is_some_and(|u| Instant::now() + pause >= u) { return Err(why) }
            // The end of the program does not wait for the end of a pause.
            let q = self.lock();
            drop(self.news.wait_timeout_while(q, pause, |q| q.until.is_none()).unwrap_or_else(|e| e.into_inner()));
            pause *= 2;
        }
        unreachable!()
    }

    pub fn close(&self, until: Instant) {
        let mut q = self.lock();
        q.until = Some(until);
        self.news.notify_all();
        while !q.waiting.is_empty() || q.is_busy {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { break }
            q = self.empty.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_environment() {
        let env = |name: &str| (name == "OTEL_RESOURCE_ATTRIBUTES").then(|| "a=1%2C2, service.name=shop,bad".to_string());
        assert_eq!(resource(&env), [("service.name".into(), "shop".into()), ("a".into(), "1,2".to_string())]);
        assert_eq!(unescaped("100%é%2"), "100%é%2");
    }
}
