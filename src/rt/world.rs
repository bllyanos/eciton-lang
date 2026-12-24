//! Files and the network.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::fd::FromRawFd;
use std::process::Command;
use std::sync::{LazyLock, Mutex};

struct Open {
    path: String,
    file: Mutex<Option<BufReader<File>>>, // None once it is closed
    writes: bool,
    adds: bool,
    /// A pipe, a terminal: it has no positions, and may have to wait for others.
    is_special: bool,
}

type Failing<T> = Result<T, String>;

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
    keep(path, file, writes, writes)
}

fn keep(path: &str, file: File, writes: bool, adds: bool) -> Failing<i64> {
    let kind = file.metadata().map_err(|e| reason(path, e))?;
    if kind.is_dir() { return Err(format!("{path} is a folder")) }
    let mut files = FILES.lock().unwrap();
    files.push(Box::leak(Box::new(Open { path: path.into(), file: Mutex::new(Some(BufReader::new(file))), writes, adds, is_special: !kind.is_file() })));
    Ok(files.len() as i64 - 1)
}

/// Opens a file for an actor: to read, to write anew, to add, or to change.
pub fn attach(path: &str, access: i64) -> Failing<i64> {
    let mut how = OpenOptions::new();
    // Not every pipe can be read by whoever writes to it.
    how.read(access != 1 || !is_special(path));
    match access { 0 => &mut how, 1 => how.write(true).create(true).truncate(true), 2 => how.append(true).create(true), _ => how.write(true).create(true).truncate(false) };
    let file = how.open(path).map_err(|e| match e.kind() {
        ErrorKind::IsADirectory => format!("{path} is a folder"),
        ErrorKind::NotFound if access != 0 => format!("there is no folder for {path}"),
        _ => reason(path, e),
    })?;
    keep(path, file, access != 0, access == 2)
}

/// Whether using it can take a while.
pub fn is_slow(i: i64) -> bool {
    opened(i).is_special
}

/// The next line, if it is a text.
pub fn next_line(i: i64) -> Failing<Option<String>> {
    let mut line = vec![];
    if using(i, |r| r.read_until(b'\n', &mut line))? == 0 { return Ok(None) }
    if line.ends_with(b"\n") { line.pop(); }
    if line.ends_with(b"\r") { line.pop(); }
    String::from_utf8(line).map(Some).map_err(|_| format!("{} is no text in UTF-8", path_of(i)))
}

pub fn next_bytes(i: i64, most: usize) -> Failing<Option<Vec<u8>>> {
    let special = is_slow(i);
    let data = using(i, |r| {
        let mut data = vec![];
        if special {
            // What is there now is enough.
            let all = r.fill_buf()?;
            data.extend_from_slice(&all[..all.len().min(most)]);
            r.consume(data.len());
        } else {
            r.take(most as u64).read_to_end(&mut data)?;
        }
        Ok(data)
    })?;
    Ok((!data.is_empty()).then_some(data))
}

/// Writes where it stands, or at the end if it is there to add.
pub fn put(i: i64, data: &[u8]) -> Failing<()> {
    let open = opened(i);
    if !open.writes { return Err(format!("{} can only be read", open.path)) }
    using(i, |r| {
        if open.is_special { return r.get_mut().write_all(data) }
        let at = r.stream_position()?;
        r.seek(SeekFrom::Start(at))?; // forgets what was read ahead
        r.get_mut().write_all(data)?;
        if open.adds { r.seek(SeekFrom::Start(at))?; }
        Ok(())
    })
}

pub fn seek(i: i64, position: i64) -> Failing<()> {
    if position < 0 { return Err(format!("there is no position {position} in a file")) }
    using(i, |r| r.seek(SeekFrom::Start(position as u64)).map(|_| ()))
}

pub fn size(i: i64) -> Failing<i64> {
    using(i, |r| Ok(r.get_ref().metadata()?.len() as i64))
}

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

/// Whether it is there, and neither a file nor a folder.
pub fn is_special(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| !m.is_file() && !m.is_dir())
}

pub fn write(path: &str, data: &[u8], adds: bool) -> Failing<()> {
    let mut how = OpenOptions::new();
    how.create(true);
    if adds { how.append(true) } else { how.write(true).truncate(true) };
    how.open(path).and_then(|mut f| f.write_all(data)).map_err(|e| match e.kind() {
        ErrorKind::IsADirectory => format!("{path} is a folder"),
        ErrorKind::NotFound => format!("there is no folder for {path}"),
        _ => reason(path, e),
    })
}

pub fn delete(path: &str) -> Failing<()> {
    // A link is deleted itself, and not what it leads to.
    let is_folder = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
    if is_folder { std::fs::remove_dir(path) } else { std::fs::remove_file(path) }.map_err(|e| reason(path, e))
}

pub fn list(path: &str) -> Failing<Vec<String>> {
    let why = |e: std::io::Error| match e.kind() {
        ErrorKind::NotFound => format!("there is no folder {path}"),
        ErrorKind::NotADirectory => format!("{path} is no folder"),
        _ => reason(path, e),
    };
    let mut out = std::fs::read_dir(path).map_err(why)?.map(|e| Ok(e?.file_name().to_string_lossy().into_owned())).collect::<std::io::Result<Vec<_>>>().map_err(why)?;
    out.sort();
    Ok(out)
}

pub fn make_folder(path: &str) -> Failing<()> {
    std::fs::create_dir_all(path).map_err(|e| reason(path, e))
}

static INPUT: LazyLock<Mutex<BufReader<File>>> = LazyLock::new(|| Mutex::new(BufReader::with_capacity(1 << 16, unsafe { File::from_raw_fd(0) })));

/// Whether the next line came already, along with the last one. Mostly so if a file comes in.
pub fn has_input_line() -> bool {
    INPUT.try_lock().is_ok_and(|r| r.buffer().contains(&b'\n'))
}

/// The next line of what comes in, without its end.
pub fn read_input_line() -> Failing<Option<String>> {
    let mut line = vec![];
    if INPUT.lock().unwrap().read_until(b'\n', &mut line).map_err(|e| reason("the input", e))? == 0 { return Ok(None) }
    if line.ends_with(b"\n") { line.pop(); }
    if line.ends_with(b"\r") { line.pop(); }
    Ok(Some(String::from_utf8_lossy(&line).into_owned()))
}

pub fn read_input() -> Failing<String> {
    let mut all = vec![];
    INPUT.lock().unwrap().read_to_end(&mut all).map_err(|e| reason("the input", e))?;
    Ok(String::from_utf8_lossy(&all).into_owned())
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
