//! Files and the network.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::process::Command;

struct Open {
    path: String,
    file: Option<BufReader<File>>, // None once it is closed
    writes: bool,
}

static mut FILES: Vec<Open> = Vec::new();

fn files() -> &'static mut Vec<Open> {
    unsafe { &mut *(&raw mut FILES) }
}

pub fn path_of(i: i64) -> &'static str {
    &files()[i as usize].path
}

fn reason(path: &str, e: std::io::Error) -> String {
    if e.kind() == ErrorKind::NotFound { return format!("there is no file {path}") }
    let text = e.to_string();
    format!("{path}: {}", text.split(" (os error").next().unwrap().to_lowercase())
}

/// A file nobody may change can still be read.
pub fn open(path: &str) -> Result<i64, String> {
    let both = OpenOptions::new().read(true).append(true).open(path);
    let writes = both.is_ok();
    let file = both.or_else(|_| File::open(path)).map_err(|e| reason(path, e))?;
    if file.metadata().is_ok_and(|m| m.is_dir()) { return Err(format!("{path} is a folder")) }
    files().push(Open { path: path.into(), file: Some(BufReader::new(file)), writes });
    Ok(files().len() as i64 - 1)
}

type Failing<T> = Result<T, String>;

fn using<T>(i: i64, f: impl FnOnce(&mut BufReader<File>, bool) -> std::io::Result<T>) -> Failing<T> {
    let open = &mut files()[i as usize];
    match &mut open.file {
        Some(file) => f(file, open.writes).map_err(|e| reason(&open.path, e)),
        None => Err(format!("{} is already closed", open.path)),
    }
}

/// Everything in it, wherever read_line is.
pub fn read_all(i: i64) -> Failing<String> {
    using(i, |r, _| {
        let at = r.stream_position()?;
        r.seek(SeekFrom::Start(0))?;
        let mut all = vec![];
        r.read_to_end(&mut all)?;
        r.seek(SeekFrom::Start(at))?;
        Ok(String::from_utf8_lossy(&all).into_owned())
    })
}

pub fn read_line(i: i64) -> Failing<Option<String>> {
    using(i, |r, _| {
        let mut line = vec![];
        if r.read_until(b'\n', &mut line)? == 0 { return Ok(None) }
        if line.ends_with(b"\n") { line.pop(); }
        if line.ends_with(b"\r") { line.pop(); }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    })
}

/// If the last line does not end yet, it does now.
pub fn write_line(i: i64, line: &str) -> Failing<()> {
    if files()[i as usize].file.is_some() && !files()[i as usize].writes {
        return Err(format!("{} can only be read", path_of(i)));
    }
    using(i, |r, _| {
        let at = r.stream_position()?;
        let end = r.seek(SeekFrom::End(0))?;
        let mut last = [b'\n'];
        if end > 0 {
            r.seek(SeekFrom::Start(end - 1))?;
            r.read_exact(&mut last)?;
        }
        let gap = if last[0] == b'\n' { "" } else { "\n" };
        r.get_mut().write_all(format!("{gap}{line}\n").as_bytes())?;
        r.seek(SeekFrom::Start(at))?;
        Ok(())
    })
}

pub fn close(i: i64) -> Failing<()> {
    using(i, |_, _| Ok(()))?;
    files()[i as usize].file = None;
    Ok(())
}

/// Closes what an actor left open.
pub fn forget(i: i64) {
    files()[i as usize].file = None;
}

/// Fetches a page with curl, which knows everything about certificates. This runs
/// on a thread of its own, so the actors go on.
pub fn fetch(url: &str) -> Failing<(i64, String)> {
    let out = Command::new("curl")
        .args(["-sSL", "--max-time", "30", "--proto", "=http,https", "-w", "\n%{http_code}", "--", url])
        .output().map_err(|e| format!("cannot start curl: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cannot fetch {url}: {}", why.trim().trim_start_matches("curl: ")));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, status) = text.rsplit_once('\n').ok_or("curl gave no answer")?;
    Ok((status.parse().map_err(|_| "curl gave no answer")?, body.into()))
}
