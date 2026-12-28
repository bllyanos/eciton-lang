//! Zip and tar, from and to memory or folders.
//!
//! What stands in an archive is somebody else's idea, so all of it goes through the same few places: `clean` for names,
//! `Budget` for sizes and numbers, and `Folder` for whatever is written. `Folder` never goes through a link, replaces
//! what is in the way of a file instead of writing into it, and makes links only when everything else is done.
//!
//! The packed parts of a zip are a gzip without its first and last bytes, so `gzip` does those too, and also compares sums.

use crate::rt::{folders, gzip, net, system};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

type Failing<T> = Result<T, String>;

/// So many files, folders and links can come out of one archive.
const MOST_ENTRIES: usize = 100_000;
/// All names of a zip together, and one name or one link of a tar.
const MOST_NAMES: u64 = 64 << 20;
const MOST_NAME: u64 = 64 << 10;
const MOST_PATH: usize = 4096;
const PIECE: usize = 256 << 10;
const BLOCK: usize = 512;

const SHORT: &str = "the archive ends too early";

fn why(e: io::Error) -> String {
    if e.kind() == io::ErrorKind::UnexpectedEof { SHORT.into() } else if e.raw_os_error().is_some() { net::reason(&e) } else { e.to_string() }
}

fn at(path: &Path) -> impl Fn(io::Error) -> String { move |e| format!("{}: {}", path.display(), why(e)) }

/// The parts of a name, if it stays where it belongs.
fn clean(name: &str) -> Failing<Vec<&str>> {
    // No system has room for more.
    if name.len() > MOST_PATH { return Err(format!("a name in the archive has more than {MOST_PATH} bytes")) }
    let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    if name.starts_with('/') || parts.contains(&"..") { return Err(format!("`{name}` in the archive leads out of its folder")) }
    if name.contains('\0') { return Err("a name in the archive has a zero byte".into()) }
    Ok(parts)
}

/// Whether a link at such a place stays inside. After its first `..` come only names, as another link could stand
/// before a later one, and then nobody knows where that leads.
fn stays_inside(place: &[&str], target: &str) -> bool {
    let parts: Vec<&str> = target.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let up = parts.iter().take_while(|p| **p == "..").count();
    !target.is_empty() && !target.starts_with('/') && !target.contains('\0') && up < place.len() && !parts[up..].contains(&"..")
}

/// What may still come out.
struct Budget {
    bytes: u64,
    most: u64,
    entries: usize,
}

impl Budget {
    fn new(most: u64) -> Budget { Budget { bytes: most, most, entries: MOST_ENTRIES } }

    fn take(&mut self, n: u64) -> Failing<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or_else(|| format!("there are more than {} bytes in this archive", self.most))?;
        Ok(())
    }

    fn entry(&mut self) -> Failing<()> {
        self.entries = self.entries.checked_sub(1).ok_or_else(|| format!("there are more than {MOST_ENTRIES} files in this archive"))?;
        Ok(())
    }
}

/// Reads on until there is nothing, and counts it.
fn pour(from: &mut dyn Read, budget: &mut Budget, mut to: impl FnMut(&[u8]) -> io::Result<()>) -> Failing<u64> {
    let (mut piece, mut all) = (vec![0; 64 << 10], 0);
    loop {
        match from.read(&mut piece) {
            Ok(0) => return Ok(all),
            Ok(n) => {
                budget.take(n as u64)?;
                all += n as u64;
                to(&piece[..n]).map_err(why)?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(why(e)),
        }
    }
}

/// One thing in an archive. `size` is known before for all of them.
struct Entry<'a> {
    place: Vec<&'a str>,
    size: u64,
    mode: u32,
    changed: Option<u64>,
}

/// Where it goes.
trait To {
    fn folder(&mut self, place: &[&str], budget: &mut Budget) -> Failing<()>;
    fn file(&mut self, entry: &Entry, from: &mut dyn Read, budget: &mut Budget) -> Failing<()>;
    fn link(&mut self, place: &[&str], target: &str) -> Failing<()>;
    /// The same content as a file from before.
    fn again(&mut self, place: &[&str], other: &[&str], budget: &mut Budget) -> Failing<()>;
}

// ---- to memory

#[derive(Default)]
struct Memory(BTreeMap<String, Vec<u8>>);

impl To for Memory {
    fn folder(&mut self, _: &[&str], _: &mut Budget) -> Failing<()> { Ok(()) }

    fn file(&mut self, entry: &Entry, from: &mut dyn Read, budget: &mut Budget) -> Failing<()> {
        if entry.place.is_empty() { return Err("a file in the archive has no name".into()) }
        let mut data = vec![];
        let n = pour(from, budget, |piece| { data.extend(piece); Ok(()) })?;
        if n != entry.size { return Err(SHORT.into()) }
        self.0.insert(entry.place.join("/"), data);
        Ok(())
    }

    fn link(&mut self, _: &[&str], _: &str) -> Failing<()> { Ok(()) }

    fn again(&mut self, place: &[&str], other: &[&str], budget: &mut Budget) -> Failing<()> {
        let data = self.0.get(&other.join("/")).ok_or("a link in the archive leads to a file that is not there")?;
        budget.take(data.len() as u64)?;
        let data = data.clone();
        self.0.insert(place.join("/"), data);
        Ok(())
    }
}

// ---- to a folder

struct Folder {
    root: PathBuf,
    /// The last one that was looked at, as most files have the same one as the file before.
    last: Vec<String>,
    links: Vec<(Vec<String>, String)>,
}

impl Folder {
    fn new(root: &str) -> Failing<Folder> {
        fs::create_dir_all(root).map_err(at(Path::new(root)))?;
        Ok(Folder { root: fs::canonicalize(root).map_err(at(Path::new(root)))?, last: vec![], links: vec![] })
    }

    /// Makes all folders of a place. None of them is a link.
    fn make(&mut self, place: &[&str], budget: &mut Budget) -> Failing<PathBuf> {
        let mut path = self.root.clone();
        if self.last == place {
            path.extend(place);
            return Ok(path);
        }
        for part in place {
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_dir() => {}
                Ok(_) => return Err(format!("{} is in the way, and is no folder", path.display())),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    budget.entry()?;
                    fs::create_dir(&path).map_err(at(&path))?;
                }
                Err(e) => return Err(at(&path)(e)),
            }
        }
        self.last = place.iter().map(|p| p.to_string()).collect();
        Ok(path)
    }

    /// A place for something new. A file or a link that is there goes.
    fn room(&mut self, place: &[&str], budget: &mut Budget) -> Failing<PathBuf> {
        let Some((name, folder)) = place.split_last() else { return Err("a file in the archive has no name".into()) };
        let path = self.make(folder, budget)?.join(name);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => return Err(format!("{} is in the way, and is a folder", path.display())),
            Ok(_) => fs::remove_file(&path).map_err(at(&path))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(at(&path)(e)),
        }
        Ok(path)
    }

    fn finish(mut self, budget: &mut Budget) -> Failing<()> {
        for (place, target) in std::mem::take(&mut self.links) {
            let place: Vec<&str> = place.iter().map(String::as_str).collect();
            // A link from just before can be one of its folders now.
            self.last.clear();
            let path = self.room(&place, budget)?;
            std::os::unix::fs::symlink(target, &path).map_err(at(&path))?;
        }
        Ok(())
    }
}

impl To for Folder {
    fn folder(&mut self, place: &[&str], budget: &mut Budget) -> Failing<()> { self.make(place, budget).map(|_| ()) }

    fn file(&mut self, entry: &Entry, from: &mut dyn Read, budget: &mut Budget) -> Failing<()> {
        let path = self.room(&entry.place, budget)?;
        // Never more than reading, writing and running it, so nothing runs as somebody else.
        let mut file = OpenOptions::new().write(true).create_new(true).mode(entry.mode & 0o777 | 0o600).open(&path).map_err(at(&path))?;
        let n = pour(from, budget, |piece| file.write_all(piece)).map_err(|e| format!("{}: {e}", entry.place.join("/")))?;
        if n != entry.size { return Err(SHORT.into()) }
        if let Some(t) = entry.changed.and_then(|t| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(t))) {
            // Not every file system knows all times.
            let _ = file.set_modified(t);
        }
        Ok(())
    }

    fn link(&mut self, place: &[&str], target: &str) -> Failing<()> {
        if !stays_inside(place, target) { return Err(format!("the link `{}` in the archive leads out of its folder, to {target}", place.join("/"))) }
        self.links.push((place.iter().map(|p| p.to_string()).collect(), target.into()));
        Ok(())
    }

    fn again(&mut self, place: &[&str], other: &[&str], budget: &mut Budget) -> Failing<()> {
        let Some((name, folder)) = other.split_last() else { return Err("a file in the archive has no name".into()) };
        let from = self.make(folder, budget)?.join(name);
        // It may lead to itself, and then it has to stay.
        if place == other { return Ok(()) }
        if !fs::symlink_metadata(&from).is_ok_and(|m| m.is_file()) { return Err("a link in the archive leads to a file that is not there".into()) }
        let to = self.room(place, budget)?;
        fs::hard_link(&from, &to).map_err(at(&to))
    }
}

// ---- reading zip

trait Seeks: Read + Seek {}
impl<T: Read + Seek> Seeks for T {}

fn u16_at(b: &[u8], at: usize) -> u64 { u16::from_le_bytes([b[at], b[at + 1]]).into() }
fn u32_at(b: &[u8], at: usize) -> u64 { u32::from_le_bytes(b[at..at + 4].try_into().unwrap()).into() }
fn u64_at(b: &[u8], at: usize) -> u64 { u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) }

fn read_at<const N: usize>(from: &mut dyn Seeks, at: u64) -> Failing<[u8; N]> {
    let mut all = [0; N];
    from.seek(SeekFrom::Start(at)).and_then(|_| from.read_exact(&mut all)).map_err(why)?;
    Ok(all)
}

/// The gzip that these bytes would be, with what stands around them.
struct Unpacks<R> {
    from: R,
    tail: Option<[u8; 8]>,
    unpacker: gzip::Unpacker,
    ready: Vec<u8>,
    given: usize,
}

impl<R: Read> Unpacks<R> {
    fn raw(from: R, sum: u32, size: u32) -> Unpacks<R> {
        let mut unpacker = gzip::Unpacker::new();
        unpacker.add(&gzip::HEAD);
        let mut tail = [0; 8];
        tail[..4].copy_from_slice(&sum.to_le_bytes());
        tail[4..].copy_from_slice(&size.to_le_bytes());
        Unpacks { from, tail: Some(tail), unpacker, ready: vec![], given: 0 }
    }

    /// A gzip as it is.
    fn whole(from: R) -> Unpacks<R> { Unpacks { from, tail: None, unpacker: gzip::Unpacker::new(), ready: vec![], given: 0 } }
}

impl<R: Read> Read for Unpacks<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let broken = |_| io::Error::other("a packed part of the archive is broken");
        while self.given == self.ready.len() {
            self.given = 0;
            self.ready = self.unpacker.next(64 << 10).map_err(broken)?;
            if !self.ready.is_empty() { break }
            let mut piece = vec![0; 32 << 10];
            match self.from.read(&mut piece)? {
                0 => match self.tail.take() {
                    Some(tail) => self.unpacker.add(&tail),
                    None if self.unpacker.is_done() => return Ok(0),
                    None => return Err(broken("")),
                },
                n => self.unpacker.add(&piece[..n]),
            }
        }
        let n = to.len().min(self.ready.len() - self.given);
        to[..n].copy_from_slice(&self.ready[self.given..self.given + n]);
        self.given += n;
        Ok(n)
    }
}

/// Compares the sum of what is not packed.
struct Sums<R> {
    from: R,
    now: u32,
    want: u32,
}

impl<R: Read> Read for Sums<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read(to)?;
        self.now = gzip::sum(self.now, &to[..n]);
        if n == 0 && !to.is_empty() && self.now != self.want { return Err(io::Error::other("a part of the archive is broken")) }
        Ok(n)
    }
}

const END: [u8; 4] = *b"PK\x05\x06";

fn read_zip(from: &mut dyn Seeks, to: &mut dyn To, budget: &mut Budget) -> Failing<()> {
    let len = from.seek(SeekFrom::End(0)).map_err(why)?;
    // It ends with a list of all files, and that with a comment of any size.
    let start = len.saturating_sub(22 + 65_535);
    let mut last = vec![];
    from.seek(SeekFrom::Start(start)).and_then(|_| from.take(22 + 65_535).read_to_end(&mut last)).map_err(why)?;
    let found = (0..last.len().saturating_sub(21)).rev().find(|i| last[*i..*i + 4] == END && *i + 22 + u16_at(&last, *i + 20) as usize <= last.len());
    let Some(i) = found else { return Err("this is no zip, or its end is missing".into()) };
    let (end, last) = (start + i as u64, &last[i..]);
    let (mut count, mut size, mut list) = (u16_at(last, 10), u32_at(last, 12), u32_at(last, 16));
    let mut before = 0;
    if count == 0xffff || size == 0xffff_ffff || list == 0xffff_ffff {
        let place: [u8; 20] = read_at(from, end.checked_sub(20).ok_or(SHORT)?)?;
        if place[..4] == *b"PK\x06\x07" {
            let large: [u8; 56] = read_at(from, u64_at(&place, 8))?;
            if large[..4] != *b"PK\x06\x06" { return Err("the list of files in this zip is broken".into()) }
            (count, size, list) = (u64_at(&large, 32), u64_at(&large, 40), u64_at(&large, 48));
        }
    } else {
        // A program can stand before it that unpacks the rest.
        before = end.checked_sub(size + list).ok_or("the list of files in this zip is broken")?;
    }
    if count > MOST_ENTRIES as u64 { return Err(format!("there are more than {MOST_ENTRIES} files in this archive")) }
    if size > MOST_NAMES { return Err("the list of files in this zip is too long".into()) }
    let mut all = vec![];
    let list = list.checked_add(before).ok_or(SHORT)?;
    from.seek(SeekFrom::Start(list)).and_then(|_| from.take(size).read_to_end(&mut all)).map_err(why)?;
    let mut rest = &all[..];
    // Many files could share the same packed bytes, and each would take its time.
    let mut packed_left = len;
    for _ in 0..count {
        budget.entry()?;
        if rest.len() < 46 || rest[..4] != *b"PK\x01\x02" { return Err("the list of files in this zip is broken".into()) }
        let (head, more) = rest.split_at(46);
        let [name, extra, comment] = [28, 30, 32].map(|at| u16_at(head, at) as usize);
        if more.len() < name + extra + comment { return Err(SHORT.into()) }
        rest = &more[name + extra + comment..];
        let (mut size, mut packed, mut place) = (u32_at(head, 24), u32_at(head, 20), u32_at(head, 42));
        let mut extra = &more[name..name + extra];
        while extra.len() >= 4 {
            let n = (4 + u16_at(extra, 2) as usize).min(extra.len());
            if u16_at(extra, 0) == 1 {
                // Only what has no room above stands here.
                let mut wide = extra[4..n].chunks_exact(8).map(|b| u64_at(b, 0));
                for one in [&mut size, &mut packed, &mut place] {
                    if *one == 0xffff_ffff { *one = wide.next().ok_or(SHORT)? }
                }
            }
            extra = &extra[n..];
        }
        let name = String::from_utf8_lossy(&more[..name]);
        let parts = clean(&name)?;
        let attributes = if head[5] == 3 { (u32_at(head, 38) >> 16) as u32 } else { 0 };
        if name.ends_with('/') || attributes & 0o170_000 == 0o040_000 {
            to.folder(&parts, budget)?;
            continue;
        }
        if u16_at(head, 8) & 1 != 0 { return Err(format!("{name} is encrypted, and only its password would help")) }
        packed_left = packed_left.checked_sub(packed).ok_or("files in this zip lie on top of each other")?;
        let own: [u8; 30] = read_at(from, place.checked_add(before).ok_or(SHORT)?)?;
        if own[..4] != *b"PK\x03\x04" { return Err("the list of files in this zip is broken".into()) }
        from.seek(SeekFrom::Current((u16_at(&own, 26) + u16_at(&own, 28)) as i64)).map_err(why)?;
        let sum = u32_at(head, 16) as u32;
        let data = (&mut *from).take(packed);
        let mut data: Box<dyn Read> = match u16_at(head, 10) {
            0 => Box::new(Sums { from: data, now: 0, want: sum }),
            8 => Box::new(Unpacks::raw(data, sum, size as u32)),
            other => return Err(format!("{name} is packed in a way that is not known here (number {other})")),
        };
        match attributes & 0o170_000 {
            0o120_000 => {
                let mut target = vec![];
                (&mut data).take(MOST_NAME).read_to_end(&mut target).map_err(why)?;
                to.link(&parts, &String::from_utf8_lossy(&target))?;
            }
            0 | 0o100_000 => {
                let mode = if attributes == 0 { 0o666 } else { attributes };
                to.file(&Entry { place: parts, size, mode, changed: None }, &mut data, budget)?
            }
            _ => return Err(format!("{name} in the archive is no file, folder or link")),
        }
    }
    Ok(())
}

// ---- reading tar

/// Numbers are octal digits, or many bytes if there is no room for those.
fn number(field: &[u8]) -> Failing<u64> {
    if field[0] & 0x80 != 0 {
        if field[0] != 0x80 || field[1..field.len() - 8].iter().any(|b| *b != 0) { return Err("a number in this tar is too large".into()) }
        return Ok(u64::from_be_bytes(field[field.len() - 8..].try_into().unwrap()));
    }
    let digits: Vec<u8> = field.iter().copied().skip_while(|b| *b == b' ').take_while(|b| *b != 0 && *b != b' ').collect();
    if digits.is_empty() { return Ok(0) }
    let text = std::str::from_utf8(&digits).unwrap_or("?");
    u64::from_str_radix(text, 8).map_err(|_| "this is no tar, or a part of it is broken".into())
}

fn text(field: &[u8]) -> String { String::from_utf8_lossy(field.split(|b| *b == 0).next().unwrap()).into_owned() }

/// A part that is short, with what fills its last block.
fn read_part(from: &mut dyn Read, size: u64) -> Failing<Vec<u8>> {
    if size > MOST_NAME { return Err("a name in this tar is too long".into()) }
    let mut all = vec![0; (size as usize).next_multiple_of(BLOCK)];
    from.read_exact(&mut all).map_err(why)?;
    all.truncate(size as usize);
    Ok(all)
}

/// What stands before a file and has no room in its own block.
#[derive(Default)]
struct More {
    name: Option<String>,
    target: Option<String>,
    size: Option<u64>,
    changed: Option<u64>,
}

impl More {
    /// Lines like `20 path=some/where`, with their length in front.
    fn read(&mut self, mut data: &[u8]) -> Failing<()> {
        const BROKEN: &str = "this tar has a line that is broken";
        while !data.is_empty() {
            let space = data.iter().position(|b| *b == b' ').ok_or(BROKEN)?;
            let n: usize = std::str::from_utf8(&data[..space]).ok().and_then(|n| n.parse().ok()).ok_or(BROKEN)?;
            if n <= space + 1 || n > data.len() { return Err(BROKEN.into()) }
            let line = String::from_utf8_lossy(&data[space + 1..n - 1]).into_owned();
            data = &data[n..];
            let (key, value) = line.split_once('=').ok_or(BROKEN)?;
            match key {
                "path" => self.name = Some(value.into()),
                "linkpath" => self.target = Some(value.into()),
                "size" => self.size = Some(value.parse().map_err(|_| BROKEN)?),
                "mtime" => self.changed = value.split('.').next().unwrap().parse().ok(),
                _ if key.starts_with("GNU.sparse") => return Err("this tar has files with holes, which are not known here".into()),
                _ => {}
            }
        }
        Ok(())
    }
}

fn read_tar(from: &mut dyn Read, to: &mut dyn To, budget: &mut Budget) -> Failing<()> {
    // Also what never comes out has an end.
    let mut from = from.take(budget.most.saturating_add((MOST_ENTRIES * 2 * BLOCK) as u64));
    let mut more = More::default();
    let mut is_first = true;
    loop {
        let mut head = vec![];
        (&mut from).take(BLOCK as u64).read_to_end(&mut head).map_err(why)?;
        if head.is_empty() && !is_first {
            // Some leave out the two empty blocks at the end.
            return if from.limit() == 0 { Err(format!("there are more than {} bytes in this archive", budget.most)) } else { Ok(()) };
        }
        if head.len() < BLOCK { return Err(if is_first { "this is no tar".into() } else { SHORT.into() }) }
        if head.iter().all(|b| *b == 0) { return Ok(()) }
        let sum: u64 = head.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { *b as u64 }).sum();
        if number(&head[148..156]).ok() != Some(sum) { return Err("this is no tar, or a part of it is broken".into()) }
        is_first = false;
        budget.entry()?;
        let size = number(&head[124..136])?;
        match head[156] {
            b'x' => { more.read(&read_part(&mut from, size)?)?; continue }
            b'L' => { more.name = Some(text(&read_part(&mut from, size)?)); continue }
            b'K' => { more.target = Some(text(&read_part(&mut from, size)?)); continue }
            b'g' => { read_part(&mut from, size)?; continue }
            _ => {}
        }
        let known = std::mem::take(&mut more);
        let name = known.name.unwrap_or_else(|| {
            let (name, folder) = (text(&head[..100]), text(&head[345..500]));
            // The old format of GNU has something else there.
            if head[257..263] == *b"ustar\0" && !folder.is_empty() { format!("{folder}/{name}") } else { name }
        });
        let target = known.target.unwrap_or_else(|| text(&head[157..257]));
        let size = known.size.unwrap_or(size);
        let parts = clean(&name)?;
        let mut data = (&mut from).take(size);
        match head[156] {
            b'5' => to.folder(&parts, budget)?,
            // Old ones have nothing but the name to say it.
            0 | b'0' if name.ends_with('/') => to.folder(&parts, budget)?,
            0 | b'0' | b'7' => {
                let entry = Entry { place: parts, size, mode: number(&head[100..108])? as u32, changed: known.changed.or(number(&head[136..148]).ok()) };
                to.file(&entry, &mut data, budget)?
            }
            b'1' => to.again(&parts, &clean(&target)?, budget)?,
            b'2' => to.link(&parts, &target)?,
            _ => return Err(format!("{name} in the archive is no file, folder or link")),
        }
        let left = data.limit() + size.wrapping_neg() % BLOCK as u64;
        io::copy(&mut (&mut from).take(left), &mut io::sink()).map_err(why)?;
    }
}

// ---- writing

/// What goes into an archive.
enum Kind { File, Folder, Link }

/// Unix time and mode of what comes out of memory: always the same, so the same files make the same archive.
const PLAIN: (u64, u32) = (0, 0o644);

trait Writes {
    fn add(&mut self, name: &str, kind: Kind, size: u64, of: (u64, u32), from: &mut dyn Read) -> Failing<()>;
    fn end(self: Box<Self>) -> Failing<()>;
}

/// Copies exactly so many bytes.
fn copy(from: &mut dyn Read, to: &mut dyn Write, size: u64, name: &str) -> Failing<()> {
    let n = io::copy(&mut from.take(size), to).map_err(why)?;
    if n != size { return Err(format!("{name} got shorter while it was read")) }
    Ok(())
}

struct Tar<W>(W);

impl<W: Write> Tar<W> {
    fn head(&mut self, name: &[u8], kind: u8, size: u64, (changed, mode): (u64, u32), target: &[u8]) -> Failing<()> {
        let mut b = [0; BLOCK];
        let mut put = |at: usize, data: &[u8], room: usize| b[at..at + data.len().min(room)].copy_from_slice(&data[..data.len().min(room)]);
        put(0, name, 100);
        put(100, format!("{:07o}", mode & 0o777).as_bytes(), 7);
        put(108, b"0000000", 7);
        put(116, b"0000000", 7);
        // A larger one stands in the lines before.
        put(124, format!("{:011o}", if size < 1 << 33 { size } else { 0 }).as_bytes(), 11);
        put(136, format!("{:011o}", changed.min((1 << 33) - 1)).as_bytes(), 11);
        put(148, b"        ", 8);
        put(156, &[kind], 1);
        put(157, target, 100);
        put(257, b"ustar\x0000", 8);
        let sum: u32 = b.iter().map(|b| *b as u32).sum();
        b[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        self.0.write_all(&b).map_err(why)
    }

    fn fill(&mut self, size: u64) -> Failing<()> { self.0.write_all(&[0; BLOCK][..(size.wrapping_neg() % BLOCK as u64) as usize]).map_err(why) }
}

#[cfg(feature = "fuzz")]
/// One thing in a tar with a right sum, whatever stands in it.
pub fn block(name: &[u8], kind: u8, data: &[u8]) -> Vec<u8> {
    let mut to = Tar(vec![]);
    let _ = to.head(name, kind, data.len() as u64, PLAIN, name);
    to.0.extend(data);
    let _ = to.fill(data.len() as u64);
    to.0
}

fn line(key: &str, value: &str) -> String {
    let rest = key.len() + value.len() + 3;
    // The length counts itself.
    let mut n = rest;
    while n != rest + n.to_string().len() { n = rest + n.to_string().len() }
    format!("{n} {key}={value}\n")
}

impl<W: Write> Writes for Tar<W> {
    fn add(&mut self, name: &str, kind: Kind, size: u64, of: (u64, u32), from: &mut dyn Read) -> Failing<()> {
        let mut target = String::new();
        if let Kind::Link = kind { from.take(MOST_NAME).read_to_string(&mut target).map_err(why)?; }
        let size = if let Kind::File = kind { size } else { 0 };
        let mut lines = String::new();
        let fits = |text: &str| text.len() <= 100 && text.is_ascii();
        if !fits(name) { lines += &line("path", name) }
        if !fits(&target) { lines += &line("linkpath", &target) }
        if size >= 1 << 33 { lines += &line("size", &size.to_string()) }
        if !lines.is_empty() {
            self.head(b"more", b'x', lines.len() as u64, of, b"")?;
            self.0.write_all(lines.as_bytes()).map_err(why)?;
            self.fill(lines.len() as u64)?;
        }
        self.head(name.as_bytes(), match kind { Kind::File => b'0', Kind::Folder => b'5', Kind::Link => b'2' }, size, of, target.as_bytes())?;
        if let Kind::File = kind { copy(from, &mut self.0, size, name)? }
        self.fill(size)
    }

    fn end(mut self: Box<Self>) -> Failing<()> { self.0.write_all(&[0; 2 * BLOCK]).and_then(|()| self.0.flush()).map_err(why) }
}

/// Packs what is written, in pieces.
struct Packs<W> {
    to: W,
    known: Vec<u8>,
    /// For a zip: without the first and the last bytes of a gzip.
    is_raw: bool,
    written: u64,
}

impl<W: Write> Packs<W> {
    fn new(to: W, is_raw: bool) -> BufWriter<Packs<W>> { BufWriter::with_capacity(PIECE, Packs { to, known: vec![], is_raw, written: 0 }) }

    /// How many bytes that were, and the sum of what went in.
    fn end(all: BufWriter<Packs<W>>) -> io::Result<(W, u64, u32)> {
        let mut own = all.into_inner().map_err(|e| e.into_error())?;
        if own.known.is_empty() { own.put(b"")? }
        let end = gzip::pack_end(&own.known);
        let end = if own.is_raw { &end[..end.len() - 8] } else { &end };
        own.to.write_all(end)?;
        Ok((own.to, own.written + end.len() as u64, u32::from_le_bytes(own.known[..4].try_into().unwrap())))
    }

    fn put(&mut self, piece: &[u8]) -> io::Result<()> {
        let is_first = self.known.is_empty();
        let (known, out) = gzip::pack_more(&self.known, piece);
        self.known = known;
        let out = if is_first && self.is_raw { &out[gzip::HEAD.len()..] } else { &out };
        self.written += out.len() as u64;
        self.to.write_all(out)
    }
}

impl<W: Write> Write for Packs<W> {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        let piece = &piece[..piece.len().min(PIECE)];
        if !piece.is_empty() { self.put(piece)? }
        Ok(piece.len())
    }
    fn flush(&mut self) -> io::Result<()> { self.to.flush() }
}

struct TarGz<W: Write>(Tar<BufWriter<Packs<W>>>);

impl<W: Write> Writes for TarGz<W> {
    fn add(&mut self, name: &str, kind: Kind, size: u64, of: (u64, u32), from: &mut dyn Read) -> Failing<()> { self.0.add(name, kind, size, of, from) }

    fn end(mut self: Box<Self>) -> Failing<()> {
        self.0.0.write_all(&[0; 2 * BLOCK]).map_err(why)?;
        Packs::end(self.0.0).and_then(|(mut to, ..)| to.flush()).map_err(why)
    }
}

struct Zip<W> {
    to: W,
    list: Vec<u8>,
    count: u16,
}

const TOO_LARGE: &str = "it does not fit into a zip, which has room for 4 GB and 65,534 files. A `.tar.gz` has more";

impl<W: Write + Seek> Writes for Zip<W> {
    fn add(&mut self, name: &str, kind: Kind, size: u64, (changed, mode): (u64, u32), from: &mut dyn Read) -> Failing<()> {
        let place = self.to.stream_position().map_err(why)?;
        let large = |n: u64| u32::try_from(n).ok().filter(|n| *n != u32::MAX).ok_or(TOO_LARGE);
        if self.count == u16::MAX - 1 { return Err(TOO_LARGE.into()) }
        self.count += 1;
        let name = if let Kind::Folder = kind { format!("{name}/") } else { name.into() };
        let len = u16::try_from(name.len()).map_err(|_| format!("the name of {name} is too long"))?;
        let [year, month, day, hour, minute, second, _] = system::parts(changed as i64 * 1000).map(|n| n as u16);
        let (day, time) = if year < 1980 { (1 << 5 | 1, 0) } else { ((year - 1980).min(127) << 9 | month << 5 | day, hour << 11 | minute << 5 | second / 2) };
        let mut common = vec![];
        // Version 2.0, names in UTF-8, how it is packed, the time and the day.
        for n in [20, 1 << 11, if let Kind::File = kind { 8 } else { 0 }, time, day] { common.extend(u16::to_le_bytes(n)) }
        common.extend([0; 12]);
        common.extend(len.to_le_bytes());
        common.extend([0; 2]);
        self.to.write_all(b"PK\x03\x04").and_then(|()| self.to.write_all(&common)).and_then(|()| self.to.write_all(name.as_bytes())).map_err(why)?;
        let (sum, packed, size, kind) = match kind {
            Kind::File => {
                let mut packs = Packs::new(&mut self.to, true);
                copy(from, &mut packs, size, &name)?;
                let (_, packed, sum) = Packs::end(packs).map_err(why)?;
                (sum, packed, size, 0o100_000)
            }
            Kind::Folder => (0, 0, 0, 0o040_000),
            Kind::Link => {
                let mut target = vec![];
                from.take(MOST_NAME).read_to_end(&mut target).map_err(why)?;
                self.to.write_all(&target).map_err(why)?;
                (gzip::sum(0, &target), target.len() as u64, target.len() as u64, 0o120_000)
            }
        };
        // Now it is known what stands before the data.
        let numbers = [sum, large(packed)?, large(size)?].map(u32::to_le_bytes).concat();
        common[10..22].copy_from_slice(&numbers);
        let end = self.to.stream_position().map_err(why)?;
        self.to.seek(SeekFrom::Start(place + 14)).and_then(|_| self.to.write_all(&numbers)).and_then(|()| self.to.seek(SeekFrom::Start(end))).map_err(why)?;
        self.list.extend(b"PK\x01\x02\x14\x03");
        self.list.extend(&common);
        self.list.extend([0; 6]);
        self.list.extend(((kind | mode & 0o777) << 16).to_le_bytes());
        self.list.extend(large(place)?.to_le_bytes());
        self.list.extend(name.as_bytes());
        Ok(())
    }

    fn end(mut self: Box<Self>) -> Failing<()> {
        let place = self.to.stream_position().map_err(why)?;
        let (Ok(size), Ok(place)) = (u32::try_from(self.list.len()), u32::try_from(place)) else { return Err(TOO_LARGE.into()) };
        let count = self.count.to_le_bytes();
        let end = [&self.list[..], &END, &[0; 4], &count, &count, &size.to_le_bytes(), &place.to_le_bytes(), &[0; 2]].concat();
        self.to.write_all(&end).and_then(|()| self.to.flush()).map_err(why)
    }
}

// ---- what the library has

fn pack_map(files: &[(String, Vec<u8>)], to: &mut dyn Writes) -> Failing<()> {
    for (name, data) in files {
        // The same rules as for reading, so nobody makes an archive that cannot be unpacked.
        let parts = clean(name).map_err(|e| if name.len() > MOST_PATH { e } else { format!("`{name}` cannot be the name of a file in an archive") })?;
        if parts.is_empty() || parts.join("/") != *name { return Err(format!("`{name}` cannot be the name of a file in an archive")) }
        to.add(name, Kind::File, data.len() as u64, PLAIN, &mut &data[..])?;
    }
    Ok(())
}

pub fn zip(files: &[(String, Vec<u8>)]) -> Failing<Vec<u8>> {
    let mut out = Cursor::new(vec![]);
    let mut to = Box::new(Zip { to: &mut out, list: vec![], count: 0 });
    pack_map(files, &mut *to)?;
    to.end()?;
    Ok(out.into_inner())
}

pub fn tar(files: &[(String, Vec<u8>)]) -> Failing<Vec<u8>> {
    let mut out = vec![];
    let mut to = Box::new(Tar(&mut out));
    pack_map(files, &mut *to)?;
    to.end()?;
    Ok(out)
}

pub fn unzip(data: &[u8], most: u64) -> Failing<BTreeMap<String, Vec<u8>>> {
    let mut to = Memory::default();
    read_zip(&mut Cursor::new(data), &mut to, &mut Budget::new(most))?;
    Ok(to.0)
}

pub fn untar(data: &[u8], most: u64) -> Failing<BTreeMap<String, Vec<u8>>> {
    let mut to = Memory::default();
    read_tar(&mut &data[..], &mut to, &mut Budget::new(most))?;
    Ok(to.0)
}

/// What is in a folder goes into a file.
pub fn pack(folder: &str, path: &str) -> Failing<()> {
    let root = Path::new(folder);
    if !fs::metadata(root).map_err(at(root))?.is_dir() { return Err(format!("{folder} is no folder")) }
    let old = fs::metadata(path).ok().map(|m| (m.dev(), m.ino()));
    folders::write_atomic_with(path, |file| {
        let own = file.metadata().ok().map(|m| (m.dev(), m.ino()));
        let out = BufWriter::new(file);
        let mut to: Box<dyn Writes + '_> = if path.ends_with(".zip") {
            Box::new(Zip { to: out, list: vec![], count: 0 })
        } else if path.ends_with(".tar") {
            Box::new(Tar(out))
        } else if path.ends_with(".tar.gz") || path.ends_with(".tgz") {
            Box::new(TarGz(Tar(Packs::new(out, false))))
        } else {
            return Err(format!("{path} has to end with .zip, .tar, .tar.gz or .tgz, which says what it becomes"));
        };
        let mut todo = vec![String::new()];
        while let Some(name) = todo.pop() {
            let place = root.join(&name);
            // The folder itself can be a link, and nothing inside is followed.
            let m = if name.is_empty() { fs::metadata(&place) } else { fs::symlink_metadata(&place) }.map_err(at(&place))?;
            if [old, own].contains(&Some((m.dev(), m.ino()))) { continue }
            let of = (m.mtime().max(0) as u64, m.mode());
            if m.is_dir() {
                if !name.is_empty() { to.add(&name, Kind::Folder, 0, of, &mut io::empty())? }
                let mut inside = vec![];
                for one in fs::read_dir(&place).map_err(at(&place))? {
                    let own = one.map_err(at(&place))?.file_name().into_string().map_err(|n| format!("{}: the name is no text in UTF-8", place.join(n).display()))?;
                    inside.push(if name.is_empty() { own } else { format!("{name}/{own}") });
                }
                inside.sort_by(|a, b| b.cmp(a));
                todo.extend(inside);
            } else if m.is_symlink() {
                let target = fs::read_link(&place).map_err(at(&place))?;
                let target = target.to_str().ok_or_else(|| format!("{}: the link leads to a name that is no text in UTF-8", place.display()))?;
                to.add(&name, Kind::Link, target.len() as u64, of, &mut target.as_bytes())?;
            } else if m.is_file() {
                let mut from = File::open(&place).map_err(at(&place))?;
                to.add(&name, Kind::File, m.len(), of, &mut from)?;
            } else {
                return Err(format!("{} is no file but a socket, a pipe or a device", place.display()));
            }
        }
        to.end()
    })
}

/// And back. The first bytes say what it is.
pub fn unpack(path: &str, folder: &str, most: u64) -> Failing<()> {
    let from = Path::new(path);
    let file = File::open(from).map_err(at(from))?;
    if !file.metadata().map_err(at(from))?.is_file() { return Err(format!("{path} is no file")) }
    let mut file = BufReader::with_capacity(64 << 10, file);
    let start = file.fill_buf().map_err(at(from))?;
    let (is_zip, is_gzip) = (start.starts_with(b"PK") || path.ends_with(".zip"), start.starts_with(&gzip::HEAD[..2]));
    let mut budget = Budget::new(most);
    let done = Folder::new(folder).and_then(|mut to| {
        if is_zip {
            read_zip(&mut file, &mut to, &mut budget)?;
        } else if is_gzip {
            read_tar(&mut Unpacks::whole(file), &mut to, &mut budget)?;
        } else {
            read_tar(&mut file, &mut to, &mut budget)?;
        }
        to.finish(&mut budget)
    });
    done.map_err(|e| format!("cannot unpack {path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: u8 = b'0';

    /// A tar with whatever somebody may write into one.
    fn tar_of(all: &[(&str, u8, &str, &[u8])]) -> Vec<u8> {
        let mut to = Tar(vec![]);
        for (name, kind, target, data) in all {
            to.head(name.as_bytes(), *kind, data.len() as u64, PLAIN, target.as_bytes()).unwrap();
            to.0.extend(*data);
            to.fill(data.len() as u64).unwrap();
        }
        to.0.extend([0; 2 * BLOCK]);
        to.0
    }

    /// The same for a zip, with links.
    fn zip_of(all: &[(&str, Kind, &[u8])]) -> Vec<u8> {
        let mut out = Cursor::new(vec![]);
        let mut to = Box::new(Zip { to: &mut out, list: vec![], count: 0 });
        for (name, kind, data) in all {
            let kind = match kind { Kind::File => Kind::File, Kind::Folder => Kind::Folder, Kind::Link => Kind::Link };
            to.add(name, kind, data.len() as u64, PLAIN, &mut &data[..]).unwrap();
        }
        to.end().unwrap();
        out.into_inner()
    }

    struct Place(PathBuf);
    impl Place {
        fn new(name: &str) -> Place {
            let path = std::env::temp_dir().join(format!("amerta-archive-{}-{name}", std::process::id()));
            fs::create_dir_all(path.join("in")).unwrap();
            fs::write(path.join("mine"), "mine").unwrap();
            Place(path)
        }
        fn unpack(&self, data: &[u8]) -> Failing<()> {
            fs::write(self.0.join("archive"), data).unwrap();
            unpack(self.0.join("archive").to_str().unwrap(), self.0.join("in").to_str().unwrap(), 1000)
        }
    }
    impl Drop for Place {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn never_leads_out() {
        let place = Place::new("out");
        let bad = [
            tar_of(&[("../mine", FILE, "", b"bad")]),
            tar_of(&[("a/../../mine", FILE, "", b"bad")]),
            tar_of(&[("/tmp/amerta-bad", FILE, "", b"bad")]),
            tar_of(&[("l", b'2', "..", b""), ("l/mine", FILE, "", b"bad")]),
            tar_of(&[("l", b'2', "/etc", b"")]),
            tar_of(&[("a/l", b'2', "b/../../..", b"")]),
            tar_of(&[("l", b'1', "../mine", b"")]),
            tar_of(&[("l", b'1', "nothing", b"")]),
            tar_of(&[("d", b'3', "", b"")]),
            tar_of(&[("", FILE, "", b"bad")]),
            zip_of(&[("../mine", Kind::File, b"bad")]),
            zip_of(&[("l", Kind::Link, b"../mine"), ("l", Kind::File, b"bad")]),
            zip_of(&[("..", Kind::Folder, b"")]),
        ];
        for (i, data) in bad.iter().enumerate() { assert!(place.unpack(data).is_err(), "number {i}") }
        // Names in memory are for programs that may use them as paths.
        for i in [0, 1, 2, 9] { assert!(untar(&bad[i], 1000).is_err(), "number {i}") }
        assert!(unzip(&bad[10], 1000).is_err());
        assert_eq!(fs::read_to_string(place.0.join("mine")).unwrap(), "mine");
        assert!(!Path::new("/tmp/amerta-bad").exists());
    }

    #[test]
    fn replaces_links_and_never_follows_them() {
        let place = Place::new("links");
        std::os::unix::fs::symlink("../mine", place.0.join("in/file")).unwrap();
        std::os::unix::fs::symlink("..", place.0.join("in/folder")).unwrap();
        assert!(place.unpack(&tar_of(&[("folder/mine", FILE, "", b"bad")])).is_err());
        place.unpack(&tar_of(&[("file", FILE, "", b"new"), ("a/up", b'2', "../file", b""), ("same", b'1', "file", b"")])).unwrap();
        let read = |name: &str| fs::read_to_string(place.0.join(name)).unwrap();
        assert_eq!([read("in/file"), read("in/a/up"), read("in/same"), read("mine")], ["new", "new", "new", "mine"]);
        assert!(!fs::symlink_metadata(place.0.join("in/file")).unwrap().is_symlink());
    }

    #[test]
    fn drops_the_right_to_run_as_somebody_else() {
        let place = Place::new("mode");
        let mut to = Tar(vec![]);
        to.head(b"a", FILE, 0, PLAIN, b"").unwrap();
        // Set by hand, as writing never does it.
        to.0[100..107].copy_from_slice(b"0006755");
        to.0[148..156].copy_from_slice(b"        ");
        let sum: u32 = to.0.iter().map(|b| *b as u32).sum();
        to.0[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        place.unpack(&to.0).unwrap();
        assert_eq!(fs::metadata(place.0.join("in/a")).unwrap().mode() & 0o7100, 0o100);
    }

    #[test]
    fn has_limits() {
        let data = vec![0; 2000];
        let files = [("a".to_string(), data)];
        let (zipped, tarred) = (zip(&files).unwrap(), tar(&files).unwrap());
        for most in [0, 1999] { assert!(unzip(&zipped, most).is_err() && untar(&tarred, most).is_err()) }
        assert!(unzip(&zipped, 2000).is_ok() && untar(&tarred, 2000).is_ok());
        // Every one of these links is a copy in memory.
        let mut all = vec![("a", FILE, "", &[0; 600][..])];
        all.push(("b", b'1', "a", b""));
        assert!(untar(&tar_of(&all), 1000).is_err() && untar(&tar_of(&all), 1200).is_ok());
        let many = vec![("a", FILE, "", &b""[..]); MOST_ENTRIES + 1];
        assert!(untar(&tar_of(&many), 1000).unwrap_err().contains("100000 files"));
        let long = "x".repeat(MOST_PATH + 1);
        assert!(zip(&[(long.clone(), vec![])]).is_err() && tar(&[(long[1..].to_string(), vec![])]).is_ok());
        // One that says it has many more bytes than there are.
        let mut to = Tar(vec![]);
        to.head(b"a", FILE, 1 << 32, PLAIN, b"").unwrap();
        assert_eq!(untar(&to.0, u64::MAX).unwrap_err(), SHORT);
    }

    #[test]
    fn no_files_on_top_of_each_other() {
        // The list has the same packed bytes twice.
        let one = zip(&[("a".into(), crate::rt::system::random_bytes(5000))]).unwrap();
        let end = one.len() - 22;
        let list = u32_at(&one, end + 16) as usize;
        let entry = &one[list..end];
        let size = (2 * entry.len()) as u32;
        let two = [&one[..list], entry, entry, &END, &[0; 4], &[2, 0, 2, 0], &size.to_le_bytes(), &(list as u32).to_le_bytes(), &[0; 2]].concat();
        assert_eq!(unzip(&two, 1 << 20).unwrap_err(), "files in this zip lie on top of each other");
    }

    #[test]
    fn notices_what_is_broken() {
        let files = [("folder/name".to_string(), b"some text, some text and more text".to_vec()), ("b\u{fc}".into(), vec![7; 700])];
        for (whole, open) in [(zip(&files).unwrap(), unzip as fn(&[u8], u64) -> _), (tar(&files).unwrap(), untar)] {
            assert_eq!(open(&whole, 10_000).unwrap().into_iter().collect::<Vec<_>>(), { let mut f = files.to_vec(); f.sort(); f });
            for n in 0..whole.len() { let _ = open(&whole[..n], 10_000); }
            for i in 0..whole.len() {
                let mut bad = whole.clone();
                bad[i] ^= 0x41;
                let _ = open(&bad, 10_000);
            }
        }
        // The data of a zip has a sum.
        let mut bad = zip_of(&[("a", Kind::File, &[1; 100])]);
        bad[33] ^= 1;
        assert!(unzip(&bad, 1000).is_err());
    }

    #[test]
    fn reads_lines_before_a_file() {
        let name = "\u{fc}/".repeat(80) + "end";
        assert_eq!(untar(&tar(&[(name.clone(), b"x".to_vec())]).unwrap(), 10).unwrap()[&name], b"x");
        for (key, value) in [("path", 5), ("path", 91), ("path", 92), ("path", 991), ("size", 1)] {
            let line = line(key, &"1".repeat(value));
            assert_eq!(line.split(' ').next().unwrap(), line.len().to_string());
        }
        for bad in ["", "9", "0 path=a\n", "99 path=a\n", "10 path\n", "3 \n", "1 1 1 1"] {
            let mut more = More::default();
            assert_eq!(more.read(bad.as_bytes()).is_ok(), bad.is_empty(), "{bad:?}");
        }
    }
}
