//! More about files and folders: what is known about them, whole trees of them, and those that are only there for
//! a while. Nothing here follows a link that it finds in a folder. Most of it can take long, so it runs `elsewhere`.

use crate::rt::{actors, system, world};
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata, OpenOptions, Permissions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

type Failing<T> = Result<T, String>;

/// What `files.Info` says.
pub struct Info {
    pub path: String,
    /// In the order of `files.Kind`.
    pub kind: usize,
    pub size: i64,
    pub changed: i64,
    pub mode: String,
}

fn failed(path: &Path) -> impl Fn(std::io::Error) -> String {
    move |e| world::reason(&path.to_string_lossy(), e)
}

impl Info {
    fn of(path: String, m: &Metadata) -> Info {
        let kind = if m.is_file() { 0 } else if m.is_dir() { 1 } else if m.is_symlink() { 2 } else { 3 };
        Info { path, kind, size: m.len() as i64, changed: m.mtime() * 1000 + m.mtime_nsec() / 1_000_000, mode: format!("{:o}", m.mode() & 0o7777) }
    }
}

pub fn info(path: &str, follows: bool) -> Failing<Info> {
    let found = if follows { fs::metadata(path) } else { fs::symlink_metadata(path) };
    Ok(Info::of(path.into(), &found.map_err(|e| world::reason(path, e))?))
}

/// Everything in a folder, but not what is in the folders there.
pub fn entries(folder: &str) -> Failing<Vec<Info>> {
    let mut out = vec![];
    for name in world::list(folder)? {
        let path = if folder.ends_with('/') { format!("{folder}{name}") } else { format!("{folder}/{name}") };
        match fs::symlink_metadata(&path) {
            Ok(m) => out.push(Info::of(path, &m)),
            // Somebody deleted it just now.
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(world::reason(&path, e)),
        }
    }
    Ok(out)
}

/// `x/..` and an empty variable in front of `/` are mistakes that nobody wants to pay for with all their files.
fn is_likely_a_mistake(path: &str) -> bool {
    matches!(path.trim_end_matches('/').rsplit('/').next(), None | Some("" | "." | ".."))
}

/// Deletes it with everything inside. Rust goes down by open folders and not by names, so nobody can put a link in
/// its way.
pub fn delete_all(path: &str) -> Failing<()> {
    if is_likely_a_mistake(path) { return Err(format!("`{path}` is not deleted with everything in it, as this is more likely a mistake")) }
    // With a `/` at its end, a link would be the folder that it leads to, and that would lose everything.
    let path = path.trim_end_matches('/');
    let done = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Ok(m) if m.is_dir() => fs::remove_dir_all(path),
        _ => fs::remove_file(path),
    };
    match done {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(world::reason(path, e)),
        _ => Ok(()),
    }
}

pub fn copy(from: &str, to: &str) -> Failing<()> {
    let of = fs::metadata(from).map_err(|e| world::reason(from, e))?;
    if of.is_dir() { return Err(format!("{} is a folder, and `files.copy_all` copies those", world::named(from))) }
    copy_file(Path::new(from), &of, Path::new(to))
}

fn copy_file(from: &Path, of: &Metadata, to: &Path) -> Failing<()> {
    if !of.is_file() { return Err(format!("{} is no file but a socket, a pipe or a device", world::named(&from.to_string_lossy()))) }
    match fs::metadata(to) {
        // Opening it to write would empty what is to be read.
        Ok(m) if (m.dev(), m.ino()) == (of.dev(), of.ino()) => return Err(format!("{} and {} are the same file", world::named(&from.to_string_lossy()), to.display())),
        Ok(m) if m.is_dir() => return Err(format!("{} is a folder", world::named(&to.to_string_lossy()))),
        Ok(m) if !m.is_file() => return Err(format!("{} is no file but a socket, a pipe or a device", world::named(&to.to_string_lossy()))),
        _ => {}
    }
    fs::copy(from, to).map(|_| ()).map_err(|e| if e.kind() == ErrorKind::NotFound { world::no_folder_for(&to.to_string_lossy()) } else { failed(to)(e) })
}

pub fn copy_all(from: &str, to: &str) -> Failing<()> {
    let of = fs::symlink_metadata(from).map_err(|e| world::reason(from, e))?;
    if of.is_dir() {
        let own = fs::canonicalize(from).map_err(|e| world::reason(from, e))?;
        // The part of it that is there already says where it is.
        let there = Path::new(to).ancestors().find_map(|p| fs::canonicalize(if p.as_os_str().is_empty() { Path::new(".") } else { p }).ok());
        if there.is_some_and(|t| t.starts_with(&own)) { return Err(format!("{} is inside of {from}, so copying it would never end", world::named(to))) }
    }
    let mut todo = vec![(PathBuf::from(from), PathBuf::from(to))];
    let mut modes = vec![];
    while let Some((from, to)) = todo.pop() {
        let of = fs::symlink_metadata(&from).map_err(failed(&from))?;
        // A link that is in the way would lead somewhere else.
        let there = fs::symlink_metadata(&to).ok();
        if there.as_ref().is_some_and(|m| m.is_symlink()) { fs::remove_file(&to).map_err(failed(&to))? }
        if of.is_dir() {
            if there.is_none_or(|m| !m.is_dir()) { fs::create_dir(&to).map_err(|e| if e.kind() == ErrorKind::NotFound { world::no_folder_for(&to.to_string_lossy()) } else { failed(&to)(e) })? }
            for one in fs::read_dir(&from).map_err(failed(&from))? {
                let name = one.map_err(failed(&from))?.file_name();
                todo.push((from.join(&name), to.join(&name)));
            }
            modes.push((to, of.permissions()));
        } else if of.is_symlink() {
            if there.is_some_and(|m| m.is_file()) { fs::remove_file(&to).map_err(failed(&to))? }
            let target = fs::read_link(&from).map_err(failed(&from))?;
            std::os::unix::fs::symlink(target, &to).map_err(failed(&to))?;
        } else {
            copy_file(&from, &of, &to)?;
        }
    }
    // One that nobody may write to has to be full first.
    for (folder, mode) in modes.into_iter().rev() { fs::set_permissions(&folder, mode).map_err(failed(&folder))? }
    Ok(())
}

pub fn rename(from: &str, to: &str) -> Failing<()> {
    fs::rename(from, to).map_err(|e| match e.kind() {
        ErrorKind::NotFound if fs::symlink_metadata(from).is_ok() => world::no_folder_for(to),
        ErrorKind::CrossesDevices => format!("{} and {to} are on different file systems. Use `files.copy_all`, and then `files.delete_all`", world::named(from)),
        ErrorKind::NotFound => world::reason(from, e),
        _ => world::reason(to, e),
    })
}

fn chance() -> String { crate::rt::bytes::hex(&system::random_bytes(8)) }

/// Writes it beside the old one first, so nobody ever sees a part of it.
pub fn write_atomic(path: &str, data: &[u8]) -> Failing<()> {
    write_atomic_with(path, |file| file.write_all(data).map_err(|e| world::reason(path, e)))
}

/// The same for what is made while it is written.
pub fn write_atomic_with(path: &str, write: impl FnOnce(&mut File) -> Failing<()>) -> Failing<()> {
    // The link stays, and what it leads to changes.
    let to = fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let old = fs::metadata(&to).ok();
    if old.as_ref().is_some_and(|m| m.is_dir()) { return Err(format!("{} is a folder", world::named(path))) }
    if old.as_ref().is_some_and(|m| !m.is_file()) { return Err(format!("{} is no file but a socket, a pipe or a device", world::named(path))) }
    let folder = to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let new = folder.join(format!(".eciton-{}", chance()));
    let why = |e: std::io::Error| if e.kind() == ErrorKind::NotFound { world::no_folder_for(path) } else { world::reason(path, e) };
    let mut file = OpenOptions::new().write(true).create_new(true).open(&new).map_err(why)?;
    let done = old.map_or(Ok(()), |m| file.set_permissions(m.permissions())).map_err(why)
        .and_then(|()| write(&mut file))
        .and_then(|()| file.sync_all().and_then(|()| fs::rename(&new, &to)).map_err(why));
    if done.is_err() { let _ = fs::remove_file(&new); }
    done?;
    // The new name has to be on the disk too. Not every file system can do that.
    let _ = File::open(folder).and_then(|f| f.sync_all());
    Ok(())
}

pub fn link(path: &str, target: &str) -> Failing<()> {
    std::os::unix::fs::symlink(target, path).map_err(|e| if e.kind() == ErrorKind::NotFound { world::no_folder_for(path) } else { world::reason(path, e) })
}

pub fn link_target(path: &str) -> Failing<String> {
    fs::read_link(path).map(|p| p.to_string_lossy().into_owned()).map_err(|e| if e.kind() == ErrorKind::InvalidInput { format!("{} is no link", world::named(path)) } else { world::reason(path, e) })
}

pub fn resolve(path: &str) -> Failing<String> {
    let found = fs::canonicalize(path).map_err(|e| world::reason(path, e))?;
    found.into_os_string().into_string().map_err(|_| format!("{} leads to a name that is no text in UTF-8", world::named(path)))
}

pub fn set_mode(path: &str, mode: &str) -> Failing<()> {
    let bits = u32::from_str_radix(mode, 8).ok().filter(|m| *m <= 0o7777 && !mode.starts_with('+'));
    let bits = bits.ok_or_else(|| format!("`{mode}` is no mode. Three digits from 0 to 7 say what the owner, the group and all others may do, like `644`"))?;
    fs::set_permissions(path, Permissions::from_mode(bits)).map_err(|e| world::reason(path, e))
}

// ---- only for a while

/// Which file it was, where another one can come to the same place.
type Which = Option<(u64, u64)>;

/// All that has to go before the program ends.
static TEMPORARY: Mutex<BTreeMap<PathBuf, Which>> = Mutex::new(BTreeMap::new());

fn temporary() -> MutexGuard<'static, BTreeMap<PathBuf, Which>> { TEMPORARY.lock().unwrap_or_else(|e| e.into_inner()) }

/// Goes along with the actor that has it.
struct Temporary(PathBuf, Which);

impl Drop for Temporary {
    fn drop(&mut self) {
        let path = std::mem::take(&mut self.0);
        let mut all = temporary();
        if all.get(&path) != Some(&self.1) { return }
        if self.1.is_some() {
            // The next one for this path waits for the lock.
            remove_socket(&path, self.1);
            all.remove(&path);
            return;
        }
        // Somebody may have the whole world for itself now, so it happens in another thread.
        actors::aside(move || {
            remove(&path);
            temporary().remove(&path);
        })
    }
}

fn which(path: &Path) -> Which { fs::symlink_metadata(path).ok().map(|m| (m.dev(), m.ino())) }

fn remove_socket(path: &Path, own: Which) {
    if which(path) == own { let _ = fs::remove_file(path); }
}

fn remove(path: &Path) {
    let is_folder = fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
    // Another actor may still be at writing something into it.
    for _ in 0..3 {
        let done = if is_folder { fs::remove_dir_all(path) } else { fs::remove_file(path) };
        if done.is_ok() || fs::symlink_metadata(path).is_err() { break }
    }
}

/// Makes a socket in the file system, which goes with the running actor.
pub fn socket_at<T>(path: &str, make: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    let made = {
        let mut all = temporary();
        let made = make()?;
        let path = PathBuf::from(path);
        let own = which(&path);
        all.insert(path.clone(), own);
        (made, Temporary(path, own))
    };
    actors::hold_on(made.1);
    Ok(made.0)
}

/// Makes a folder or a file that is there as long as the running actor.
pub fn temp(is_folder: bool) -> Failing<String> {
    let path = std::env::temp_dir().join(format!("eciton-{}", chance()));
    let name = path.to_str().ok_or("the folder for temporary files has a name that is no text in UTF-8")?.to_string();
    let made = if is_folder { fs::DirBuilder::new().mode(0o700).create(&path) } else { OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map(|_| ()) };
    made.map_err(|e| if e.kind() == ErrorKind::NotFound { world::no_folder(&std::env::temp_dir().to_string_lossy()) } else { world::reason(&name, e) })?;
    temporary().insert(path.clone(), None);
    // Whoever lives for long and deletes them itself does not have to remember them all.
    actors::forget_held(|t: &Temporary| fs::symlink_metadata(&t.0).is_err());
    actors::hold_on(Temporary(path, None));
    Ok(name)
}

/// The program is over.
pub fn forget_all() {
    let all = std::mem::take(&mut *temporary());
    for (path, own) in &all { if own.is_some() { remove_socket(path, *own) } else { remove(path) } }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only this asks about such paths, as it deletes nothing.
    #[test]
    fn knows_what_nobody_wants_to_delete() {
        for path in ["", "/", "//", ".", "./", "..", "../", "a/..", "a/../", "/a/.", "/.."] { assert!(is_likely_a_mistake(path), "{path}") }
        for path in ["a", "/a", "a/", "../a", ".a", "..a", "a/...", "/a/b//"] { assert!(!is_likely_a_mistake(path), "{path}") }
    }
}
