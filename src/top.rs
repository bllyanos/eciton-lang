//! `eciton top`: looks into a program that runs on this computer. It asks with a signal, and the
//! program writes one file that only its user can read. So nothing listens, and a program that nobody
//! asks does nothing for this.

use crate::rt::{actors::LISTENER, metrics};
use serde_json::Value;
use std::fmt::Write as _;
use std::io::{IsTerminal, Write as _};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;

/// Whether it is a program of Eciton that knows this signal. Any other would end by it.
fn can_answer(pid: u32) -> bool {
    let names = || std::fs::read_dir(format!("/proc/{pid}/task")).ok()?.flatten().find(|t| std::fs::read_to_string(t.path().join("comm")).is_ok_and(|n| n.trim() == LISTENER));
    let caught = || {
        let about = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        u64::from_str_radix(about.lines().find_map(|l| l.strip_prefix("SigCgt:"))?.trim(), 16).ok()
    };
    names().is_some() && caught().is_some_and(|c| c >> (libc::SIGUSR1 - 1) & 1 == 1)
}

fn command_of(pid: u32) -> String {
    let all = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    String::from_utf8_lossy(&all).trim_end_matches('\0').replace('\0', " ").chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

fn ask(pid: u32) -> Res<Value> {
    if !can_answer(pid) { return Err(format!("{pid} is no running program of Eciton, or one of an older version")) }
    let dir = metrics::folder().ok_or("there is no folder that only you can read. Set XDG_RUNTIME_DIR to one")?;
    let file = dir.join(format!("{pid}.json"));
    let _ = std::fs::remove_file(&file);
    if unsafe { libc::kill(pid as i32, libc::SIGUSR1) } != 0 { return Err(format!("cannot ask {pid}: {}", std::io::Error::last_os_error())) }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            let _ = std::fs::remove_file(&file);
            return serde_json::from_str(&text).map_err(|e| format!("{pid} gives a strange answer: {e}"));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Err(format!("{pid} does not answer. It may run as another user, or with another XDG_RUNTIME_DIR"))
}

fn int(v: &Value, name: &str) -> u64 { v[name].as_u64().unwrap_or(0) }

fn size(bytes: u64) -> String {
    match bytes { 0 => "-".into(), ..10_000 => format!("{bytes} B"), ..10_000_000 => format!("{} KB", bytes / 1000), ..10_000_000_000 => format!("{} MB", bytes / 1_000_000), _ => format!("{} GB", bytes / 1_000_000_000) }
}

fn count(n: u64) -> String {
    match n { 0 => "-".into(), ..100_000 => n.to_string(), ..100_000_000 => format!("{}k", n / 1000), _ => format!("{}M", n / 1_000_000) }
}

/// Up to where so many of a hundred requests went, in ms.
fn within(parts: &[u64], bounds: &[f64], percent: u64) -> String {
    let all: u64 = parts.iter().sum();
    let mut so_far = 0;
    for (i, n) in parts.iter().enumerate() {
        so_far += n;
        if so_far * 100 >= all * percent { return bounds.get(i).map_or("over 10 s".into(), |b| if *b < 1.0 { format!("under {} ms", b * 1000.0) } else { format!("under {b} s") }) }
    }
    "-".into()
}

/// What happened between two answers. Without an older one, that is since the start.
fn page(now: &Value, old: Option<&Value>, rows: usize) -> String {
    let was = |f: &dyn Fn(&Value) -> u64| f(now).saturating_sub(old.map_or(0, f));
    let ns = was(&|v| int(v, "uptime")).max(1);
    let each_second = |n: u64| (n as f64 * 1e9 / ns as f64).round() as u64;
    let up = int(now, "uptime") / 1_000_000_000;
    let mut out = format!(
        "{}  {}  up {}  cpu {}%  memory {}  threads {}  connections {}\n", now["name"].as_str().unwrap_or("?"), int(now, "pid"),
        match up { ..60 => format!("{up} s"), ..3600 => format!("{} min", up / 60), ..86_400 => format!("{} h {} min", up / 3600, up / 60 % 60), _ => format!("{} days {} h", up / 86_400, up / 3600 % 24) },
        was(&|v| int(v, "cpu")) * 100 / ns, size(int(now, "memory")), int(now, "threads"), int(now, "connections"),
    );
    let parts: Vec<u64> = (0..now["requests"].as_array().map_or(0, Vec::len)).map(|i| was(&|v| v["requests"][i].as_u64().unwrap_or(0))).collect();
    let bounds: Vec<f64> = now["bounds"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    if now["requests"].as_array().is_some_and(|r| r.iter().any(|n| n.as_u64() != Some(0))) {
        writeln!(out, "requests {}/s  half {}  99 of 100 {}  with 5xx {}", count(each_second(parts.iter().sum())), within(&parts, &bounds, 50), within(&parts, &bounds, 99), count(was(&|v| int(v, "errors")))).unwrap();
    }
    let mut rows = match now["mailboxes"].as_array().map_or(0, Vec::len) { 0 => rows, n => rows.saturating_sub(n + 2).max(3) };
    if let Some(own) = now["node"].as_str() {
        let nodes = now["nodes"].as_array().map_or(&[][..], |n| n);
        writeln!(out, "\n{:<28} {:>8} {:>11} {:>11} {:>8}", format!("NODE  (this is {own})"), "LATENCY", "SENT/S", "RECEIVED/S", "UNSENT").unwrap();
        for n in nodes {
            let before = old.and_then(|o| o["nodes"].as_array()?.iter().find(|o| o["name"] == n["name"]));
            let more = |f: &str| size(each_second(int(n, f).saturating_sub(before.map_or(0, |b| int(b, f)))));
            let latency = match int(n, "latency") { 0 => "-".into(), ns @ ..10_000_000 => format!("{:.1} ms", ns as f64 / 1e6), ns => format!("{} ms", ns / 1_000_000) };
            let short: String = n["name"].as_str().unwrap_or("?").chars().take(28).collect();
            writeln!(out, "{short:<28} {latency:>8} {:>11} {:>11} {:>8}", more("sent"), more("received"), size(int(n, "unsent"))).unwrap();
        }
        if nodes.is_empty() { writeln!(out, "nobody else is here").unwrap() }
        rows = rows.saturating_sub(nodes.len().max(1) + 2).max(3);
    }
    writeln!(out, "\n{:<28} {:>8} {:>9} {:>9} {:>6} {:>8} {:>8} {:>8} {:>8} {:>8}", "ACTOR", "ALIVE", "STARTS/S", "MSGS/S", "CPU%", "WAITING", "LONGEST", "MEMORY", "LARGEST", "CRASHES").unwrap();
    let mut kinds: Vec<(u64, String)> = now["kinds"].as_array().into_iter().flatten().map(|k| {
        let name = k["name"].as_str().unwrap_or("?");
        let before = |f: &str| old.and_then(|o| o["kinds"].as_array()?.iter().find(|o| o["name"] == k["name"]).map(|o| int(o, f))).unwrap_or(0);
        let more = |f: &str| int(k, f).saturating_sub(before(f));
        let busy = more("busy");
        let short: String = name.chars().take(28).collect();
        (busy, format!("{short:<28} {:>8} {:>9} {:>9} {:>6.1} {:>8} {:>8} {:>8} {:>8} {:>8}", count(int(k, "alive")), count(each_second(more("started"))), count(each_second(more("handled"))), busy as f64 * 100.0 / ns as f64, count(int(k, "waiting")), count(int(k, "longest")), size(int(k, "memory")), size(int(k, "largest")), count(int(k, "crashed"))))
    }).collect();
    kinds.sort_by(|a, b| b.0.cmp(&a.0));
    let more = kinds.len().saturating_sub(rows);
    for (_, line) in kinds.iter().take(rows) { writeln!(out, "{line}").unwrap() }
    if more > 0 { writeln!(out, "and {more} more").unwrap() }
    if let Some(all) = now["mailboxes"].as_array().filter(|all| !all.is_empty()) {
        writeln!(out, "\n{:<60} {:>8}", "LONGEST MAILBOXES", "WAITING").unwrap();
        for m in all {
            let name = m["name"].as_str().unwrap_or("?");
            let short: String = if name.chars().count() > 60 { name.chars().take(59).chain(['…']).collect() } else { name.into() };
            writeln!(out, "{short:<60} {:>8}", count(int(m, "waiting"))).unwrap();
        }
    }
    out
}

fn rows() -> usize {
    unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut w) == 0 && w.ws_row > 0 { (w.ws_row as usize).saturating_sub(6).max(3) } else { usize::MAX }
    }
}

pub fn run(pid: Option<&String>, is_once: bool, is_json: bool) -> Res<()> {
    let pid = match pid {
        Some(p) => p.parse().map_err(|_| format!("`{p}` is no number of a program. `eciton top` alone shows which ones run"))?,
        None => {
            let mut all: Vec<u32> = std::fs::read_dir("/proc").map_err(|e| e.to_string())?.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).filter(|p| can_answer(*p)).collect();
            all.sort();
            match all[..] {
                [] => return Err("no program of Eciton runs here".into()),
                [one] => one,
                _ => {
                    println!("several run here. `eciton top <number>` looks into one:\n");
                    for p in all { println!("{p:>8}  {}", command_of(p)) }
                    return Ok(());
                }
            }
        }
    };
    let mut last = ask(pid)?;
    let say = |text: &str| std::io::stdout().write_all(text.as_bytes()).and_then(|()| std::io::stdout().flush()).is_ok();
    if is_json {
        say(&format!("{last}\n"));
        return Ok(());
    }
    let lives = !is_once && std::io::stdout().is_terminal();
    if lives { say(&format!("\x1b[2J\x1b[H{}", page(&last, None, rows()))); }
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = match ask(pid) {
            Ok(now) => now,
            Err(_) if !can_answer(pid) => return Err(format!("{pid} has ended")),
            Err(why) => return Err(why),
        };
        let text = page(&now, Some(&last), if lives { rows() } else { usize::MAX });
        if !say(&if lives { format!("\x1b[H{}\x1b[J", text.replace('\n', "\x1b[K\n")) } else { text }) || !lives { return Ok(()) }
        last = now;
    }
}
