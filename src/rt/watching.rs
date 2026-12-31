//! Tells which files change, with inotify of Linux.

use crate::rt::{net, world::reason};
use std::collections::{BTreeSet, HashMap};
use std::ffi::{CString, OsStr};
use std::os::fd::RawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One for every `files.watch`. It goes with the actor that has it.
struct Watch {
    folders: HashMap<i32, PathBuf>,
    /// If it is about one file, only that one. Its folder is watched, as whoever saves by renaming puts another file there.
    only: Option<PathBuf>,
    root: PathBuf,
}

static ALL: Mutex<Option<HashMap<RawFd, Watch>>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut HashMap<RawFd, Watch>) -> T) -> T { f(ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default()) }

/// Forgets it at the end.
pub struct Hold(RawFd);

impl Drop for Hold {
    fn drop(&mut self) { with(|all| all.remove(&self.0)); }
}

/// Follows a folder and all in it, and gives every file that is there already to `found`. What is gone again by now is no mistake.
fn follow(fd: RawFd, w: &mut Watch, folder: &Path, found: &mut impl FnMut(PathBuf)) -> std::io::Result<()> {
    let mut left = vec![folder.to_path_buf()];
    while let Some(folder) = left.pop() {
        let name = CString::new(folder.as_os_str().as_bytes())?;
        let what = libc::IN_CLOSE_WRITE | libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_ONLYDIR | libc::IN_DONT_FOLLOW * (folder != w.root) as u32;
        // Before looking into it, so nothing gets lost in between.
        let id = unsafe { libc::inotify_add_watch(fd, name.as_ptr(), what) };
        if id < 0 {
            let why = std::io::Error::last_os_error();
            if why.raw_os_error() == Some(libc::ENOSPC) { return Err(std::io::Error::other("the system does not let this user watch more folders. `sysctl fs.inotify.max_user_watches` says how many it allows")) }
            if folder == w.root { return Err(why) }
            continue;
        }
        w.folders.insert(id, folder.clone());
        if w.only.is_some() { continue }
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) { left.push(entry.path()) } else { found(entry.path()) }
        }
    }
    Ok(())
}

/// Watches a file, or a folder with all that is in it.
pub fn begin(path: &str) -> Result<(RawFd, Hold), String> {
    let of = |e| reason(path, e);
    let path = Path::new(path);
    let is_folder = std::fs::metadata(path).map_err(of)?.is_dir();
    let root = if is_folder { path } else { path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")) };
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
    if fd < 0 { return Err(format!("cannot watch files: {}", net::reason(&std::io::Error::last_os_error()))) }
    let mut w = Watch { folders: HashMap::new(), only: (!is_folder).then(|| path.into()), root: root.into() };
    if let Err(e) = follow(fd, &mut w, root, &mut |_| {}) {
        unsafe { libc::close(fd) };
        return Err(of(e));
    }
    with(|all| all.insert(fd, w));
    Ok((fd, Hold(fd)))
}

/// What has changed since the last time, each path once.
pub fn changed(fd: RawFd) -> Vec<String> {
    const HEAD: usize = size_of::<libc::inotify_event>();
    let mut out = BTreeSet::new();
    let mut data = vec![0u8; 64 << 10];
    with(|all| {
        let Some(w) = all.get_mut(&fd) else { return };
        loop {
            let n = unsafe { libc::read(fd, data.as_mut_ptr().cast(), data.len()) };
            if n <= 0 { break }
            let mut at = 0;
            while at + HEAD <= n as usize {
                let e: libc::inotify_event = unsafe { std::ptr::read_unaligned(data[at..].as_ptr().cast()) };
                let name = data[at + HEAD..at + HEAD + e.len as usize].split(|b| *b == 0).next().unwrap();
                at += HEAD + e.len as usize;
                // More happened than the system keeps, so anything can be different.
                if e.mask & libc::IN_Q_OVERFLOW != 0 { out.insert(w.only.clone().unwrap_or(w.root.clone())); }
                if e.mask & libc::IN_IGNORED != 0 { w.folders.remove(&e.wd); }
                let Some(folder) = w.folders.get(&e.wd).cloned() else { continue };
                // The folder above says the same, unless this is the outermost one.
                if name.is_empty() {
                    if folder == w.root && w.only.is_none() { out.insert(folder); }
                    continue;
                }
                // `./a` for `a` would not be how anybody wrote it.
                let path = if folder == Path::new(".") && w.only.as_ref().is_some_and(|p| !p.starts_with(".")) { PathBuf::from(OsStr::from_bytes(name)) } else { folder.join(OsStr::from_bytes(name)) };
                if w.only.as_ref().is_some_and(|p| *p != path) { continue }
                let is_new_folder = e.mask & libc::IN_ISDIR != 0 && e.mask & (libc::IN_CREATE | libc::IN_MOVED_TO) != 0;
                if is_new_folder && w.only.is_none() {
                    // What was moved away can come back under another name.
                    let _ = follow(fd, w, &path, &mut |p| { out.insert(p); });
                }
                out.insert(path);
            }
        }
    });
    out.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}
