//! Files and the network.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::fd::FromRawFd;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

struct Open {
    path: String,
    file: Mutex<Option<BufReader<File>>>, // None once it is closed
    writes: bool,
    adds: bool,
    /// A pipe, a terminal: it has no positions, and may have to wait for others.
    is_special: bool,
}

type Failing<T> = Result<T, String>;

/// The files that are open. A place is used again, so a number also says for the how manieth time it was: somebody
/// may still be at a file whose actor is gone, and must not get to another one.
struct Files {
    all: Vec<(u32, Option<Arc<Open>>)>,
    free: Vec<u32>,
}

static FILES: Mutex<Files> = Mutex::new(Files { all: Vec::new(), free: Vec::new() });

fn files() -> MutexGuard<'static, Files> { FILES.lock().unwrap_or_else(|e| e.into_inner()) }

fn opened(i: i64) -> Failing<Arc<Open>> {
    let found = files().all.get(i as u32 as usize).filter(|f| f.0 == (i >> 32) as u32).and_then(|f| f.1.clone());
    found.ok_or("this file is already closed".into())
}

pub fn reason(path: &str, e: std::io::Error) -> String {
    if e.kind() == ErrorKind::NotFound { return format!("there is no file {path}") }
    let text = e.to_string();
    format!("{path}: {}", text.split(" (os error").next().unwrap().to_lowercase())
}

fn keep(path: &str, file: File, writes: bool, adds: bool) -> Failing<i64> {
    let kind = file.metadata().map_err(|e| reason(path, e))?;
    if kind.is_dir() { return Err(format!("{path} is a folder")) }
    let new = Arc::new(Open { path: path.into(), file: Mutex::new(Some(BufReader::new(file))), writes, adds, is_special: !kind.is_file() });
    let mut files = files();
    let at = files.free.pop().unwrap_or_else(|| {
        files.all.push((0, None));
        files.all.len() as u32 - 1
    });
    let place = &mut files.all[at as usize];
    place.1 = Some(new);
    Ok((place.0 as i64) << 32 | at as i64)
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
    opened(i).is_ok_and(|f| f.is_special)
}

/// The next line, if it is a text.
pub fn next_line(i: i64) -> Failing<Option<String>> {
    let mut line = vec![];
    if using(i, |r| r.read_until(b'\n', &mut line))? == 0 { return Ok(None) }
    if line.ends_with(b"\n") { line.pop(); }
    if line.ends_with(b"\r") { line.pop(); }
    String::from_utf8(line).map(Some).map_err(|_| format!("{} is no text in UTF-8", opened(i).map_or_else(|_| "this file".into(), |f| f.path.clone())))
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
    let open = opened(i)?;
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
/// The size of a file and a tag that is another one as soon as it changes. None if there is no file, or
/// something else like a folder. Opening it says whether it can be read, and never waits.
pub fn look_at(path: &str) -> Failing<Option<(u64, String)>> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path) {
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => return Ok(None),
        file => file.map_err(|e| reason(path, e))?,
    };
    let about = file.metadata().map_err(|e| reason(path, e))?;
    let changed = about.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    Ok(about.is_file().then(|| (about.len(), format!("\"{changed:x}-{:x}\"", about.len()))))
}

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
    let open = opened(i)?;
    let mut file = open.file.lock().unwrap_or_else(|e| e.into_inner());
    match &mut *file {
        Some(file) => f(file).map_err(|e| reason(&open.path, e)),
        None => Err(format!("{} is already closed", open.path)),
    }
}

/// Closes what an actor left open.
pub fn forget(i: i64) {
    let Ok(open) = opened(i) else { return };
    let mut files = files();
    let place = &mut files.all[i as u32 as usize];
    (place.0, place.1) = ((place.0 + 1) & 0x7fff_ffff, None);
    files.free.push(i as u32);
    drop(files);
    // Somebody may still be at it, and is the last one then.
    *open.file.lock().unwrap_or_else(|e| e.into_inner()) = None;
}
