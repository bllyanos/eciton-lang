//! Files and the network.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::process::Command;
use std::sync::Mutex;

struct Open {
    path: String,
    file: Mutex<Option<BufReader<File>>>, // None once it is closed
    writes: bool,
}

static FILES: Mutex<Vec<&'static Open>> = Mutex::new(Vec::new());

fn opened(i: i64) -> &'static Open {
    FILES.lock().unwrap()[i as usize]
}

pub fn path_of(i: i64) -> &'static str {
    &opened(i).path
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
    let mut files = FILES.lock().unwrap();
    files.push(Box::leak(Box::new(Open { path: path.into(), file: Mutex::new(Some(BufReader::new(file))), writes })));
    Ok(files.len() as i64 - 1)
}

type Failing<T> = Result<T, String>;

/// Whether reading it takes no time worth mentioning. A pipe may have to wait for others.
pub fn is_small(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() < 1 << 20)
}

/// Everything in a file that nobody opened.
pub fn read_bytes(path: &str) -> Failing<Vec<u8>> {
    std::fs::read(path).map_err(|e| if e.kind() == ErrorKind::IsADirectory { format!("{path} is a folder") } else { reason(path, e) })
}

pub fn read(path: &str) -> Failing<String> {
    String::from_utf8(read_bytes(path)?).map_err(|_| format!("{path} is no text in UTF-8"))
}

fn using<T>(i: i64, f: impl FnOnce(&mut BufReader<File>) -> std::io::Result<T>) -> Failing<T> {
    let open = opened(i);
    match &mut *open.file.lock().unwrap() {
        Some(file) => f(file).map_err(|e| reason(&open.path, e)),
        None => Err(format!("{} is already closed", open.path)),
    }
}

/// Everything in it, wherever read_line is.
pub fn read_all(i: i64) -> Failing<String> {
    using(i, |r| {
        let at = r.stream_position()?;
        r.seek(SeekFrom::Start(0))?;
        let mut all = vec![];
        r.read_to_end(&mut all)?;
        r.seek(SeekFrom::Start(at))?;
        Ok(String::from_utf8_lossy(&all).into_owned())
    })
}

pub fn read_line(i: i64) -> Failing<Option<String>> {
    using(i, |r| {
        let mut line = vec![];
        if r.read_until(b'\n', &mut line)? == 0 { return Ok(None) }
        if line.ends_with(b"\n") { line.pop(); }
        if line.ends_with(b"\r") { line.pop(); }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    })
}

/// If the last line does not end yet, it does now.
pub fn write_line(i: i64, line: &str) -> Failing<()> {
    if !opened(i).writes && opened(i).file.lock().unwrap().is_some() {
        return Err(format!("{} can only be read", path_of(i)));
    }
    using(i, |r| {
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
    using(i, |_| Ok(()))?;
    forget(i);
    Ok(())
}

/// Closes what an actor left open.
pub fn forget(i: i64) {
    *opened(i).file.lock().unwrap() = None;
}

/// A page: its status, headers and body, and where it was in the end.
pub struct Page {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub url: String,
}

/// Takes apart what curl writes: the headers of every step, the page, and a line about it.
fn page(out: &[u8]) -> Option<Page> {
    let end = out.iter().rposition(|b| *b == b'\n')?;
    let about = String::from_utf8_lossy(&out[end + 1..]);
    let mut about = about.splitn(3, ' ');
    let status = about.next()?.parse().ok()?;
    let (heads, body) = out[..end].split_at_checked(about.next()?.parse().ok()?)?;
    let heads = String::from_utf8_lossy(heads);
    let last = heads.trim_end().rsplit("\r\n\r\n").next()?;
    let headers = last.lines().filter_map(|l| l.split_once(':')).map(|(n, v)| (n.to_ascii_lowercase(), v.trim().into())).collect();
    Some(Page { status, headers, body: body.into(), url: about.next()?.into() })
}

/// Fetches a page with curl, which knows everything about certificates. This runs
/// on a thread of its own, so the actors go on.
pub fn fetch(url: &str) -> Failing<Page> {
    let out = Command::new("curl")
        .args(["-sSLi", "--max-time", "30", "--proto", "=http,https", "-w", "\n%{http_code} %{size_header} %{url_effective}", "--", url])
        .output().map_err(|e| format!("cannot start curl: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cannot fetch {url}: {}", why.trim().trim_start_matches("curl: ")));
    }
    page(&out.stdout).ok_or("curl gave no answer".into())
}
