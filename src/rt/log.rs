//! What a program says about its work, after the data model of OpenTelemetry for logs. It goes
//! to the error output, as a line for people or as JSON. If the environment names a collector,
//! as OpenTelemetry describes it, everything goes there too: in groups, from a thread of its
//! own, and without holding up the program if the collector is slow or gone.

use crate::rt::data::Data;
use crate::rt::otlp::{attributes, env, map, text, written, Export, Fields, RESOURCE};
use crate::rt::traces::Context;
use crate::rt::{otlp, system};
use std::fmt::Write as _;
use std::io::{IsTerminal, Write as _};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Level { Debug, Info, Warn, Error }

const LEVELS: [(Level, &str); 4] = [(Level::Debug, "debug"), (Level::Info, "info"), (Level::Warn, "warn"), (Level::Error, "error")];

impl Level {
    fn name(self) -> &'static str { LEVELS[self as usize].1 }
    /// The number that OpenTelemetry has for it.
    fn number(self) -> u8 { 5 + 4 * self as u8 }
}

struct Record {
    time: i64,
    level: Level,
    module: String,
    message: String,
    fields: Fields,
    /// What it belongs to, if somebody follows that.
    of: Option<(u128, u64)>,
}

struct Settings {
    least: Level,
    is_json: bool,
    has_colors: bool,
    service: String,
    export: Option<Arc<Export<Record>>>,
}

static SETTINGS: LazyLock<Settings> = LazyLock::new(|| {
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
    Settings {
        least: least.map_or(Level::Info, |l| l.0),
        is_json,
        has_colors: !is_json && env("NO_COLOR").is_none() && std::io::stderr().is_terminal(),
        service: RESOURCE[0].1.clone(),
        export: Export::start("logs", "BLRP", 1_000, |all| as_otlp(&RESOURCE, all)),
    }
});

/// The name of this node, in a program that belongs to a cluster.
static NODE: OnceLock<String> = OnceLock::new();

pub fn set_node(name: &str) { let _ = NODE.set(name.into()); }

/// Whether anybody wants to hear this, so nothing is worked out for nobody.
pub fn is_heard(level: Level) -> bool {
    level >= SETTINGS.least
}

pub fn write(level: Level, message: &str, fields: Fields, module: &str, of: Option<&Context>) {
    if !is_heard(level) { return }
    let record = Record { time: system::now(), level, module: module.into(), message: message.into(), fields, of: of.map(|c| (c.trace, c.span)) };
    show(&record);
    // It goes out later, when the values of the program may be gone.
    if let Some(export) = &SETTINGS.export { export.add(Record { fields: record.fields.into_iter().map(|(k, v)| (k, v.owned())).collect(), ..record }) }
}

/// What Eciton itself says when something crashed: `line` as people know it, with what the program said made `plain`, and a collector
/// gets it as well. People find `more` below it, and programs read the fields.
pub fn crash(line: &str, more: &str, fields: Fields, of: Option<(u128, u64)>) {
    let record = || Record { time: system::now(), level: Level::Error, module: "eciton".into(), message: line.into(), fields: fields.clone(), of };
    if SETTINGS.is_json { show(&record()) } else { put(NODE.get().map_or(format!("{line}{more}"), |n| format!("{line} @{n}{more}"))) }
    if let Some(export) = &SETTINGS.export { export.add(record()) }
}

/// What Eciton says about the way to the collector. It does not go there.
pub fn complain(message: &str, fields: Fields) {
    show(&Record { time: system::now(), level: Level::Warn, module: "eciton".into(), message: message.into(), fields, of: None });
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

fn as_json(record: &Record, service: &str) -> String {
    let mut all = vec![
        ("time", text(&system::to_iso(record.time))), ("level", text(record.level.name())), ("severity", Data::Int(record.level.number().into())),
        ("message", text(&record.message)), ("service", text(service)), ("module", text(&record.module)),
    ];
    if let Some(node) = NODE.get() { all.push(("node", text(node))) }
    if let Some((trace, span)) = record.of { all.extend([("trace_id", text(&format!("{trace:032x}"))), ("span_id", text(&format!("{span:016x}")))]) }
    if !record.fields.is_empty() { all.push(("attributes", Data::Map(record.fields.iter().map(|(k, v)| (k.clone().into(), v.clone())).collect()))) }
    written(&map(all))
}

/// A message that has lines or colors of its own must not look like another one.
pub fn plain(s: &str) -> String { s.chars().map(|c| if c.is_control() { c.escape_default().to_string() } else { c.into() }).collect() }

fn as_text(record: &Record, has_colors: bool) -> String {
    let (dim, color, end) = if !has_colors { ("", "", "") } else {
        ("\x1b[2m", ["\x1b[2m", "\x1b[32m", "\x1b[33m", "\x1b[31m"][record.level as usize], "\x1b[0m")
    };
    let message = plain(&record.message);
    let mut out = format!("{dim}{}{end} {color}{:<5}{end} {message}", system::to_iso(record.time), record.level.name());
    for (name, value) in &record.fields {
        let value = match value {
            Data::Text(s) if !s.is_empty() && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !"\"=".contains(c)) => s.to_string(),
            other => written(other),
        };
        write!(out, " {dim}{}={end}{value}", plain(name)).unwrap();
    }
    let at = NODE.get().map_or(String::new(), |n| format!("@{}", plain(n)));
    if !record.module.is_empty() || !at.is_empty() { write!(out, " {dim}[{}{at}]{end}", record.module).unwrap() }
    out
}

// ---- a collector

/// Everything in one request, sorted by the module that said it.
fn as_otlp(resource: &[(String, String)], records: &[Record]) -> String {
    let mut scopes: Vec<(&str, Vec<Data>)> = vec![];
    for r in records {
        let time = text(&(r.time as i128 * 1_000_000).to_string());
        let mut one = vec![
            ("timeUnixNano", time.clone()), ("observedTimeUnixNano", time), ("severityNumber", Data::Int(r.level.number().into())), ("severityText", text(&r.level.name().to_uppercase())),
            ("body", otlp::any_value(&text(&r.message))), ("attributes", attributes(&r.fields)),
        ];
        if let Some((trace, span)) = r.of { one.extend([("traceId", text(&format!("{trace:032x}"))), ("spanId", text(&format!("{span:016x}")))]) }
        let one = map(one);
        match scopes.iter_mut().find(|s| s.0 == r.module) { Some(s) => s.1.push(one), None => scopes.push((&r.module, vec![one])) }
    }
    let node = NODE.get().map(|n| ("service.instance.id".to_string(), n.clone()));
    let mut resource = resource.to_vec();
    if node.is_some() { resource.retain(|r| r.0 != "service.instance.id") }
    resource.extend(node);
    otlp::whole(&resource, "resourceLogs", "scopeLogs", scopes.into_iter().map(|(name, all)| otlp::scope(name, "logRecords", all)).collect())
}

/// Before the program ends: what is left still has a few seconds to go out.
pub fn close(until: Instant) {
    if let Some(settings) = LazyLock::get(&SETTINGS) && let Some(export) = &settings.export { export.close(until) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        let fields = otlp::fields(map(vec![("code", text("a b")), ("clicks", Data::Int(3)), ("ok", Data::Bool(true)), ("at", Data::List(vec![Data::Float(1.5), Data::Null]))]));
        Record { time: 1_766_664_000_123, level: Level::Info, module: "links.main".into(), message: "link\nadded".into(), fields, of: None }
    }

    #[test]
    fn writes_for_people_and_programs() {
        assert_eq!(as_text(&record(), false), "2025-12-25T12:00:00.123Z info  link\\nadded code=\"a b\" clicks=3 ok=true at=[1.5,null] [links.main]");
        assert!(as_text(&record(), true).contains("\x1b[32minfo \x1b[0m"));
        assert_eq!(as_json(&record(), "links"), "{\"time\":\"2025-12-25T12:00:00.123Z\",\"level\":\"info\",\"severity\":9,\"message\":\"link\\nadded\",\"service\":\"links\",\"module\":\"links.main\",\"attributes\":{\"code\":\"a b\",\"clicks\":3,\"ok\":true,\"at\":[1.5,null]}}");
        assert_eq!([Level::Debug, Level::Warn, Level::Error].map(Level::number), [5, 13, 17]);
    }

    #[test]
    fn what_is_no_number_spoils_nothing() {
        let list = Data::List(vec![Data::Float(1.5), Data::Float(f64::NAN)]);
        let odd = Record { fields: otlp::fields(map(vec![("a", Data::Float(-f64::INFINITY)), ("b", list), ("c", Data::Int(1))])), ..record() };
        assert!(as_json(&odd, "links").ends_with("\"attributes\":{\"a\":\"-Infinity\",\"b\":[1.5,\"NaN\"],\"c\":1}}"));
        assert!(as_text(&odd, false).ends_with(" a=-Infinity b=[1.5,\"NaN\"] c=1 [links.main]"));
        assert!(serde_json::from_str::<serde_json::Value>(&as_otlp(&[], &[odd, record()])).is_ok());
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
}
