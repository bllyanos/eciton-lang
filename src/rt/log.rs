//! What a program says about its work, after the data model of OpenTelemetry for logs. It goes
//! to the error output, as a line for people or as JSON. If the environment names a collector,
//! as OpenTelemetry describes it, everything goes there too: in groups, from a thread of its
//! own, and without holding up the program if the collector is slow or gone.

use crate::rt::data::Data;
use crate::rt::{client, json, system};
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::io::{IsTerminal, Write as _};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Level { Debug, Info, Warn, Error }

const LEVELS: [(Level, &str); 4] = [(Level::Debug, "debug"), (Level::Info, "info"), (Level::Warn, "warn"), (Level::Error, "error")];

impl Level {
    fn name(self) -> &'static str { LEVELS[self as usize].1 }
    /// The number that OpenTelemetry has for it.
    fn number(self) -> u8 { 5 + 4 * self as u8 }
}

type Fields = Vec<(String, Data<'static>)>;

struct Record {
    time: i64,
    level: Level,
    module: String,
    message: String,
    fields: Fields,
}

/// What the program is called, where the environment does not say it.
pub static NAME: OnceLock<String> = OnceLock::new();

struct Settings {
    least: Level,
    is_json: bool,
    has_colors: bool,
    service: String,
    export: Option<Arc<Export>>,
}

static SETTINGS: LazyLock<Settings> = LazyLock::new(|| {
    let env = |name: &str| system::env(name).filter(|v| !v.is_empty());
    let complain = |name: &str, value: &str, wants: &str| eprintln!("{name} is `{value}`, and has to be {wants}");
    let least = env("LOG_LEVEL").and_then(|v| {
        let found = LEVELS.iter().find(|l| l.1.eq_ignore_ascii_case(&v));
        if found.is_none() { complain("LOG_LEVEL", &v, "debug, info, warn or error") }
        found
    });
    let is_json = env("LOG_FORMAT").is_some_and(|v| {
        if v != "json" && v != "text" { complain("LOG_FORMAT", &v, "text or json") }
        v == "json"
    });
    let resource = resource(&env);
    let service = resource[0].1.clone();
    let base = || env("OTEL_EXPORTER_OTLP_ENDPOINT").map(|e| format!("{}/v1/logs", e.trim_end_matches('/')));
    let url = env("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT").or_else(base).filter(|_| env("OTEL_SDK_DISABLED").is_none_or(|v| !v.eq_ignore_ascii_case("true")));
    Settings {
        least: least.map_or(Level::Info, |l| l.0),
        is_json,
        has_colors: !is_json && env("NO_COLOR").is_none() && std::io::stderr().is_terminal(),
        service,
        export: url.map(|url| {
            let number = |name: &str, usual: usize| env(name).and_then(|v| v.parse().ok()).filter(|n| *n > 0).unwrap_or(usual);
            let headers = env("OTEL_EXPORTER_OTLP_LOGS_HEADERS").or_else(|| env("OTEL_EXPORTER_OTLP_HEADERS")).unwrap_or_default();
            let export = Arc::new(Export {
                url, resource,
                headers: std::iter::once(("content-type".into(), "application/json".into())).chain(pairs(&headers)).collect(),
                timeout: Duration::from_millis(number("OTEL_EXPORTER_OTLP_TIMEOUT", 10_000) as u64),
                delay: Duration::from_millis(number("OTEL_BLRP_SCHEDULE_DELAY", 1_000) as u64),
                most: number("OTEL_BLRP_MAX_QUEUE_SIZE", 2_048),
                group: number("OTEL_BLRP_MAX_EXPORT_BATCH_SIZE", 512),
                queue: Mutex::default(), news: Condvar::new(), empty: Condvar::new(),
            });
            let its = export.clone();
            std::thread::spawn(move || its.work());
            export
        }),
    }
});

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

/// What is the same for everything this program says. The name of the service comes first.
fn resource(env: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let mut all = pairs(&env("OTEL_RESOURCE_ATTRIBUTES").unwrap_or_default());
    let named = all.iter().position(|(k, _)| k == "service.name").map(|i| all.remove(i).1);
    let name = env("OTEL_SERVICE_NAME").or(named).or_else(|| NAME.get().cloned()).unwrap_or_else(|| "swarm".into());
    all.insert(0, ("service.name".into(), name));
    all
}

/// Whether anybody wants to hear this, so nothing is worked out for nobody.
pub fn is_heard(level: Level) -> bool {
    level >= SETTINGS.least
}

/// What came with a message. Only a struct and a map have names for what is in them.
pub fn fields(data: Data<'static>) -> Fields {
    match data {
        Data::Null => vec![],
        Data::Map(all) => all.into_iter().map(|(k, v)| (k.into_owned(), v)).collect(),
        other => vec![("value".into(), other)],
    }
}

pub fn write(level: Level, message: &str, fields: Fields, module: &str) {
    if !is_heard(level) { return }
    let record = Record { time: system::now(), level, module: module.into(), message: message.into(), fields };
    show(&record);
    if let Some(export) = &SETTINGS.export { export.add(record) }
}

/// What swarm itself says when something crashed: `line` as people know it, and a collector
/// gets it as well.
pub fn crash(line: &str) {
    let record = || Record { time: system::now(), level: Level::Error, module: "swarm".into(), message: line.into(), fields: vec![] };
    if SETTINGS.is_json { show(&record()) } else { put(line.into()) }
    if let Some(export) = &SETTINGS.export { export.add(record()) }
}

fn show(record: &Record) {
    put(if SETTINGS.is_json { as_json(record, &SETTINGS.service) } else { as_text(record, SETTINGS.has_colors) });
}

/// If nobody reads it any more, the program goes on. `eprintln!` would panic in the middle of the scheduler.
fn put(mut line: String) {
    line.push('\n');
    // All at once, so lines of several threads never mix.
    let _ = std::io::stderr().write_all(line.as_bytes());
}

fn text(s: &str) -> Data<'static> { Data::Text(s.to_string().into()) }

fn map(all: Vec<(&'static str, Data<'static>)>) -> Data<'static> {
    Data::Map(all.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn written(data: &Data) -> String {
    let mut out = String::new();
    // Only what is too deep to write fails, and that was read before.
    let _ = json::write(data, None, &mut out);
    out
}

fn as_json(record: &Record, service: &str) -> String {
    let mut all = vec![
        ("time", text(&system::to_iso(record.time))), ("level", text(record.level.name())), ("severity", Data::Int(record.level.number().into())),
        ("message", text(&record.message)), ("service", text(service)), ("module", text(&record.module)),
    ];
    if !record.fields.is_empty() { all.push(("attributes", Data::Map(record.fields.iter().map(|(k, v)| (k.clone().into(), v.clone())).collect()))) }
    written(&map(all))
}

fn as_text(record: &Record, has_colors: bool) -> String {
    let (dim, color, end) = if !has_colors { ("", "", "") } else {
        ("\x1b[2m", ["\x1b[2m", "\x1b[32m", "\x1b[33m", "\x1b[31m"][record.level as usize], "\x1b[0m")
    };
    // A message that has lines or colors of its own must not look like another one.
    let plain = |s: &str| s.chars().map(|c| if c.is_control() { c.escape_default().to_string() } else { c.into() }).collect::<String>();
    let message = plain(&record.message);
    let mut out = format!("{dim}{}{end} {color}{:<5}{end} {message}", system::to_iso(record.time), record.level.name());
    for (name, value) in &record.fields {
        let value = match value {
            Data::Text(s) if !s.is_empty() && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !"\"=".contains(c)) => s.to_string(),
            other => written(other),
        };
        write!(out, " {dim}{}={end}{value}", plain(name)).unwrap();
    }
    if !record.module.is_empty() { write!(out, " {dim}[{}]{end}", record.module).unwrap() }
    out
}

// ---- a collector

#[derive(Default)]
struct Queue {
    waiting: VecDeque<Record>,
    is_busy: bool,
    lost: usize,
    /// How long is left to send what is there, once the program is over.
    until: Option<Instant>,
}

struct Export {
    url: String,
    resource: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    timeout: Duration,
    delay: Duration,
    most: usize,
    group: usize,
    queue: Mutex<Queue>,
    news: Condvar,
    empty: Condvar,
}

/// A value the way OTLP writes it in JSON.
fn any_value(data: &Data) -> Data<'static> {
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

/// Everything in one request, sorted by the module that said it.
fn as_otlp(resource: &[(String, String)], records: &[Record]) -> String {
    let mut scopes: Vec<(&str, Vec<Data>)> = vec![];
    for r in records {
        let time = text(&(r.time as i128 * 1_000_000).to_string());
        let one = map(vec![
            ("timeUnixNano", time.clone()), ("observedTimeUnixNano", time), ("severityNumber", Data::Int(r.level.number().into())), ("severityText", text(&r.level.name().to_uppercase())),
            ("body", any_value(&text(&r.message))), ("attributes", Data::List(r.fields.iter().map(|(k, v)| named(k, any_value(v))).collect())),
        ]);
        match scopes.iter_mut().find(|s| s.0 == r.module) { Some(s) => s.1.push(one), None => scopes.push((&r.module, vec![one])) }
    }
    let scopes = scopes.into_iter().map(|(name, all)| map(vec![("scope", map(vec![("name", text(name))])), ("logRecords", Data::List(all))])).collect();
    let resource = Data::List(resource.iter().map(|(k, v)| named(k, any_value(&text(v)))).collect());
    written(&map(vec![("resourceLogs", Data::List(vec![map(vec![("resource", map(vec![("attributes", resource)])), ("scopeLogs", Data::List(scopes))])]))]))
}

impl Export {
    fn lock(&self) -> MutexGuard<'_, Queue> { self.queue.lock().unwrap_or_else(|e| e.into_inner()) }

    fn add(&self, record: Record) {
        let mut q = self.lock();
        if q.waiting.len() >= self.most { q.lost += 1 } else { q.waiting.push_back(record) }
        if q.waiting.len() == 1 || q.waiting.len() == self.group { self.news.notify_all() }
    }

    fn work(&self) {
        let mut complained: Option<Instant> = None;
        loop {
            let mut q = self.lock();
            while q.waiting.is_empty() { q = self.news.wait(q).unwrap_or_else(|e| e.into_inner()) }
            // Others may come soon, and go along.
            let start = Instant::now();
            while q.waiting.len() < self.group && q.until.is_none() && let Some(left) = self.delay.checked_sub(start.elapsed()).filter(|l| !l.is_zero()) {
                q = self.news.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0;
            }
            let count = q.waiting.len().min(self.group);
            let group: Vec<Record> = q.waiting.drain(..count).collect();
            q.is_busy = true;
            drop(q);
            let sent = self.send(&group);
            let mut q = self.lock();
            q.is_busy = false;
            if let Err(why) = sent {
                q.lost += count;
                // Once a minute is enough for whoever reads the error output.
                if complained.is_none_or(|c| c.elapsed() > Duration::from_secs(60)) {
                    complained = Some(Instant::now());
                    show(&Record { time: system::now(), level: Level::Warn, module: "log".into(), message: "logs do not reach the collector".into(), fields: vec![("reason".into(), text(&why)), ("lost".into(), Data::Int(q.lost as i64))] });
                    q.lost = 0;
                }
            }
            if q.waiting.is_empty() { self.empty.notify_all() }
        }
    }

    /// Tries it a few times if the collector may only be busy or starting again.
    fn send(&self, group: &[Record]) -> Result<(), String> {
        let body = as_otlp(&self.resource, group);
        let mut pause = Duration::from_millis(500);
        for attempt in 1.. {
            let until = self.lock().until;
            let left = until.map_or(self.timeout, |u| u.saturating_duration_since(Instant::now()).min(self.timeout));
            let why = match client::send(client::Asked { method: "POST".into(), url: self.url.clone(), headers: self.headers.clone(), body: body.clone().into_bytes(), timeout: left, follows: false }) {
                Ok(page) if (200..300).contains(&page.status) => return Ok(()),
                Ok(page) if !matches!(page.status, 429 | 502 | 503 | 504) => return Err(format!("{} answers with status {}", self.url, page.status)),
                Ok(page) => format!("{} answers with status {}", self.url, page.status),
                Err(why) => why,
            };
            if attempt == 4 || until.is_some_and(|u| Instant::now() + pause >= u) { return Err(why) }
            // The end of the program does not wait for the end of a pause.
            let q = self.lock();
            drop(self.news.wait_timeout_while(q, pause, |q| q.until.is_none()).unwrap_or_else(|e| e.into_inner()));
            pause *= 2;
        }
        unreachable!()
    }

    fn close(&self, limit: Duration) {
        let mut q = self.lock();
        let until = Instant::now() + limit;
        q.until = Some(until);
        self.news.notify_all();
        while !q.waiting.is_empty() || q.is_busy {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() { break }
            q = self.empty.wait_timeout(q, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

/// Before the program ends: what is left still has a few seconds to go out.
pub fn close() {
    if let Some(settings) = LazyLock::get(&SETTINGS) && let Some(export) = &settings.export { export.close(Duration::from_secs(5)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        let fields = fields(map(vec![("code", text("a b")), ("clicks", Data::Int(3)), ("ok", Data::Bool(true)), ("at", Data::List(vec![Data::Float(1.5), Data::Null]))]));
        Record { time: 1_766_664_000_123, level: Level::Info, module: "links.main".into(), message: "link\nadded".into(), fields }
    }

    #[test]
    fn writes_for_people_and_programs() {
        assert_eq!(as_text(&record(), false), "2025-12-25T12:00:00.123Z info  link\\nadded code=\"a b\" clicks=3 ok=true at=[1.5,null] [links.main]");
        assert!(as_text(&record(), true).contains("\x1b[32minfo \x1b[0m"));
        assert_eq!(as_json(&record(), "links"), "{\"time\":\"2025-12-25T12:00:00.123Z\",\"level\":\"info\",\"severity\":9,\"message\":\"link\\nadded\",\"service\":\"links\",\"module\":\"links.main\",\"attributes\":{\"code\":\"a b\",\"clicks\":3,\"ok\":true,\"at\":[1.5,null]}}");
        assert_eq!([Level::Debug, Level::Warn, Level::Error].map(Level::number), [5, 13, 17]);
    }

    #[test]
    fn writes_for_a_collector() {
        let sent: serde_json::Value = serde_json::from_str(&as_otlp(&[("service.name".into(), "links".into())], &[record(), record()])).unwrap();
        let of = &sent["resourceLogs"][0];
        assert_eq!(of["resource"]["attributes"][0], serde_json::json!({"key": "service.name", "value": {"stringValue": "links"}}));
        assert_eq!((of["scopeLogs"].as_array().unwrap().len(), &of["scopeLogs"][0]["scope"]["name"]), (1, &serde_json::json!("links.main")));
        assert_eq!(of["scopeLogs"][0]["logRecords"][1], serde_json::json!({
            "timeUnixNano": "1766664000123000000", "observedTimeUnixNano": "1766664000123000000", "severityNumber": 9, "severityText": "INFO", "body": {"stringValue": "link\nadded"},
            "attributes": [
                {"key": "code", "value": {"stringValue": "a b"}}, {"key": "clicks", "value": {"intValue": "3"}}, {"key": "ok", "value": {"boolValue": true}},
                {"key": "at", "value": {"arrayValue": {"values": [{"doubleValue": 1.5}, {}]}}},
            ],
        }));
    }

    #[test]
    fn knows_the_environment() {
        let env = |name: &str| (name == "OTEL_RESOURCE_ATTRIBUTES").then(|| "a=1%2C2, service.name=shop,bad".to_string());
        assert_eq!(resource(&env), [("service.name".into(), "shop".into()), ("a".into(), "1,2".to_string())]);
        assert_eq!(unescaped("100%é%2"), "100%é%2");
    }
}
