//! `--watch`: starts a program again when a file of it changes. This process only watches. Every program is
//! a copy of it, which checks and compiles while the one before it goes on, and then waits until that is gone.

use crate::check::Project;
use crate::fail;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Error, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Changes that come so close to each other count once.
const QUIET: Duration = Duration::from_millis(60);
/// Something that never gets quiet is looked at anyway.
const LONGEST: Duration = Duration::from_secs(1);
/// What a copy says when its program could start.
const READY: &[u8] = b"ready";

/// Something that the compiler looked at, and how it was just before.
#[derive(Clone, PartialEq, Debug)]
pub struct Seen {
    path: PathBuf,
    kind: Look,
    stamp: u64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    File,
    /// Which files are in there and below. What is in them counts on its own.
    Folder,
    /// The same, but only tests. They may write other files.
    Tests,
}

impl Seen {
    pub fn now(path: PathBuf, kind: Look) -> Seen {
        let mut hash = DefaultHasher::new();
        match kind {
            Look::File => std::fs::metadata(&path).ok().map(|m| (m.mtime(), m.mtime_nsec(), m.size(), m.ino())).hash(&mut hash),
            _ => {
                let mut names = vec![];
                each_in(&path, &mut |file, is_dir| if !is_dir && (kind == Look::Folder || file.as_os_str().as_bytes().ends_with(b"_test.terium")) { names.push(file.to_path_buf()) });
                names.sort();
                names.hash(&mut hash);
            }
        }
        Seen { path, kind, stamp: hash.finish() }
    }

    fn is_about(&self, path: &Path) -> bool {
        // A folder around it may be new.
        self.path.starts_with(path) || self.kind != Look::File && path.starts_with(&self.path)
    }
}

/// Everything in a folder that is not hidden, without going through links.
fn each_in(folder: &Path, f: &mut dyn FnMut(&Path, bool)) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        if entry.file_name().as_bytes().starts_with(b".") { continue }
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        f(&entry.path(), is_dir);
        if is_dir { each_in(&entry.path(), f) }
    }
}

// ---- the copy

/// What connects a copy to the one that watches.
pub struct Gate {
    out: File,
    go: File,
}

impl Gate {
    /// Says what has been looked at so far. That is also what has to change if there are mistakes.
    pub fn saw(&mut self, project: &Project) {
        for s in project.seen.iter().flat_map(|s| s.take()) { self.send(s) }
    }

    pub fn send(&mut self, s: Seen) {
        let mut line = format!("{} {} ", match s.kind { Look::File => 'f', Look::Folder => 'd', Look::Tests => 't' }, s.stamp).into_bytes();
        line.extend(s.path.as_os_str().as_bytes());
        line.push(0);
        let _ = self.out.write_all(&line);
    }

    /// Waits until the program before is gone. If this one is not wanted any more, it ends here.
    pub fn wait(mut self) {
        let _ = self.out.write_all(READY);
        drop(self.out);
        if !matches!(self.go.read(&mut [0]), Ok(1)) { unsafe { libc::_exit(0) } }
    }
}

fn heard(text: &[u8]) -> Vec<Seen> {
    text.split(|b| *b == 0).filter_map(|line| {
        let mut parts = line.splitn(3, |b| *b == b' ');
        let kind = match parts.next()? { b"f" => Look::File, b"d" => Look::Folder, b"t" => Look::Tests, _ => return None };
        let stamp = std::str::from_utf8(parts.next()?).ok()?.parse().ok()?;
        Some(Seen { path: std::ffi::OsString::from_vec(parts.next()?.to_vec()).into(), kind, stamp })
    }).collect()
}

// ---- the one that watches

fn say(what: &str) {
    let _ = writeln!(std::io::stderr(), "watch: {what}");
}

fn pipe(flags: i32) -> (File, File) {
    let mut ends = [0; 2];
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | flags) } != 0 { fail(format!("cannot watch: {}", Error::last_os_error())) }
    unsafe { (File::from_raw_fd(ends[0]), File::from_raw_fd(ends[1])) }
}

static BELL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
const SIGNALS: [i32; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGCHLD];

/// Only does what is allowed in the middle of anything.
extern "C" fn came(signal: i32, about: *mut libc::siginfo_t, _: *mut libc::c_void) {
    unsafe {
        let errno = *libc::__errno_location();
        // Ctrl-C goes to the program too, and a second one would end it at once.
        let is_for_all = (*about).si_code == libc::SI_KERNEL;
        libc::write(BELL.load(std::sync::atomic::Ordering::SeqCst), [signal as u8, is_for_all as u8].as_ptr().cast(), 2);
        *libc::__errno_location() = errno;
    }
}

fn hear_signals() -> File {
    let (from, to) = pipe(libc::O_NONBLOCK);
    BELL.store(std::os::fd::IntoRawFd::into_raw_fd(to), std::sync::atomic::Ordering::SeqCst);
    for signal in SIGNALS {
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut action);
            if action.sa_sigaction == libc::SIG_IGN && signal != libc::SIGCHLD { continue }
            action.sa_sigaction = came as *const () as usize;
            action.sa_flags = libc::SA_RESTART | libc::SA_SIGINFO;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
    from
}

/// A copy of this process, in which `begin` comes back.
struct Copy {
    pid: i32,
    from: File,
    go: File,
    said: Vec<u8>,
    is_done: bool, // it has said everything
    is_ready: bool,
}

fn copy() -> Result<Copy, Gate> {
    let ((from, out), (wait, go)) = (pipe(0), pipe(0));
    unsafe {
        let mut all: libc::sigset_t = std::mem::zeroed();
        let mut old = all;
        libc::sigfillset(&mut all);
        libc::pthread_sigmask(libc::SIG_BLOCK, &all, &mut old);
        let own = libc::getpid();
        let pid = libc::fork();
        if pid == 0 {
            for signal in SIGNALS {
                let mut action: libc::sigaction = std::mem::zeroed();
                libc::sigaction(signal, std::ptr::null(), &mut action);
                if action.sa_sigaction != libc::SIG_IGN { libc::signal(signal, libc::SIG_DFL); }
            }
            // It must not stay behind alone.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            if libc::getppid() != own { libc::_exit(0) }
        }
        libc::pthread_sigmask(libc::SIG_SETMASK, &old, std::ptr::null_mut());
        match pid {
            ..0 => fail(format!("cannot start the program: {}", Error::last_os_error())),
            0 => Err(Gate { out, go: wait }),
            _ => Ok(Copy { pid, from, go, said: vec![], is_done: false, is_ready: false }),
        }
    }
}

struct Watcher {
    news: File,
    folders: HashMap<i32, Vec<PathBuf>>,
    seen: Vec<Seen>,
}

impl Watcher {
    fn new() -> Watcher {
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if fd < 0 { fail(format!("cannot watch files: {}", Error::last_os_error())) }
        Watcher { news: File::from(unsafe { OwnedFd::from_raw_fd(fd) }), folders: HashMap::new(), seen: vec![] }
    }

    /// Folders are watched, and not files: whoever saves by renaming puts another file there.
    fn follow(&mut self) {
        let mut folders = std::collections::BTreeSet::new();
        for s in &self.seen {
            if s.kind != Look::File {
                folders.insert(s.path.clone());
                each_in(&s.path, &mut |path, is_dir| if is_dir { folders.insert(path.into()); });
            }
            // What a link leads to can change too.
            for path in [Some(s.path.clone()), s.path.canonicalize().ok()].into_iter().flatten() {
                folders.extend(path.ancestors().skip(1).find(|p| p.is_dir()).map(Path::to_path_buf));
            }
        }
        let mut now: HashMap<i32, Vec<PathBuf>> = HashMap::new();
        for folder in folders {
            let Ok(name) = std::ffi::CString::new(folder.as_os_str().as_bytes()) else { continue };
            let what = libc::IN_CLOSE_WRITE | libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVE | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_ONLYDIR;
            let id = unsafe { libc::inotify_add_watch(self.news.as_raw_fd(), name.as_ptr(), what) };
            if id >= 0 { now.entry(id).or_default().push(folder) } else {
                let why = Error::last_os_error();
                if why.raw_os_error() == Some(libc::ENOSPC) { fail("the system does not let this user watch more folders. `sysctl fs.inotify.max_user_watches` says how many it allows") }
            }
        }
        for id in self.folders.keys().filter(|id| !now.contains_key(id)) { unsafe { libc::inotify_rm_watch(self.news.as_raw_fd(), *id) }; }
        self.folders = now;
    }

    /// Takes what has happened, and says whether it may be about the program.
    fn hear(&mut self) -> bool {
        const HEAD: usize = size_of::<libc::inotify_event>();
        let mut is_ours = false;
        let mut all = vec![0u8; 64 << 10];
        while let Ok(n @ 1..) = self.news.read(&mut all) {
            let mut at = 0;
            while at + HEAD <= n {
                let e: libc::inotify_event = unsafe { std::ptr::read_unaligned(all[at..].as_ptr().cast()) };
                let name = all[at + HEAD..at + HEAD + e.len as usize].split(|b| *b == 0).next().unwrap();
                at += HEAD + e.len as usize;
                if e.mask & libc::IN_Q_OVERFLOW != 0 { is_ours = true }
                for folder in self.folders.get(&e.wd).into_iter().flatten() {
                    let path = if name.is_empty() { folder.clone() } else { folder.join(std::ffi::OsStr::from_bytes(name)) };
                    is_ours |= self.seen.iter().any(|s| s.is_about(&path) || s.path.canonicalize().is_ok_and(|p| p == path));
                }
            }
        }
        is_ours
    }

    /// What is not as it was when the compiler looked at it.
    fn changed(&self, root: &Path) -> Option<String> {
        let mut names: Vec<String> = self.seen.iter().filter(|s| Seen::now(s.path.clone(), s.kind) != **s).map(|s| crate::packages::relative(root, &s.path)).collect();
        names.dedup();
        match &names[..] {
            [] => None,
            [one] => Some(one.clone()),
            [one, rest @ ..] => Some(format!("{one} and {} more", rest.len())),
        }
    }
}

/// Never comes back in the process that watches. In each of its copies it does, once.
pub fn begin(root: &Path, is_test: bool) -> Gate {
    let mut signals = hear_signals();
    let mut w = Watcher::new();
    let (mut now, mut next): (Option<i32>, Option<Copy>) = (None, None);
    let mut why: Option<String> = None; // what changed, but at the first start
    let (mut is_wanted, mut is_asked, mut is_ending) = (true, false, false);
    let mut due: Option<(Instant, Instant)> = None; // when to look, and when it began
    loop {
        if is_ending && now.is_none() && next.is_none() { std::process::exit(0) }
        if is_wanted && next.is_none() && !is_ending {
            is_wanted = false;
            match copy() {
                Ok(c) => next = Some(c),
                Err(gate) => return gate,
            }
        }
        // It takes the place of the one before, as soon as that is gone.
        if now.is_none() && let Some(c) = next.as_mut().filter(|c| c.is_ready) {
            let _ = c.go.write_all(b"!");
            now = next.take().map(|c| c.pid);
            is_asked = false;
        }

        let mut ears = [signals.as_raw_fd(), w.news.as_raw_fd(), next.as_ref().filter(|c| !c.is_done).map_or(-1, |c| c.from.as_raw_fd())].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
        let time = due.map_or(-1, |(at, _)| at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        unsafe { libc::poll(ears.as_mut_ptr(), 3, time) };

        if ears[1].revents != 0 && w.hear() {
            let first = due.map_or(Instant::now(), |d| d.1);
            due = Some(((Instant::now() + QUIET).min(first + LONGEST), first));
        }
        let mut is_new = false;
        if ears[2].revents != 0 && let Some(c) = &mut next {
            let mut part = [0; 4096];
            match c.from.read(&mut part) {
                Ok(n @ 1..) => c.said.extend(&part[..n]),
                _ => {
                    c.is_done = true;
                    is_new = true;
                    w.seen = heard(&c.said);
                    w.follow();
                    c.is_ready = c.said.ends_with(READY);
                }
            }
        }
        // While one is being checked nobody knows yet what belongs to it. It gets looked at right after.
        let is_checking = next.as_ref().is_some_and(|c| !c.is_done);
        if !is_ending && !is_checking && (is_new || due.is_some_and(|d| d.0 <= Instant::now())) {
            if !is_new { w.follow() }
            due = None;
            if let Some(name) = w.changed(root) {
                why = Some(name);
                is_wanted = true;
                next = None; // it hears that nobody waits for it
            } else if is_new {
                let what = if is_test { "tests" } else { "program" };
                let is_ready = next.as_ref().is_some_and(|c| c.is_ready);
                match &why {
                    Some(name) if is_ready => say(&format!("{name} has changed, so the {what} {} again", if is_test { "run" } else { "starts" })),
                    Some(name) if now.is_some() => say(&format!("{name} has changed, but there are mistakes. The {what} from before {} on", if is_test { "go" } else { "goes" })),
                    _ if !is_ready => say("this has mistakes, and starts when a file changes"),
                    _ => {}
                }
                if !is_ready { next = None }
                else if let Some(pid) = now && !std::mem::replace(&mut is_asked, true) { unsafe { libc::kill(pid, libc::SIGTERM) }; }
            }
        }

        let mut some = [0; 2];
        while signals.read_exact(&mut some).is_ok() {
            if some[0] as i32 == libc::SIGCHLD { continue }
            is_ending = true;
            if let Some(pid) = now && some[1] == 0 { unsafe { libc::kill(pid, some[0] as i32) }; }
            next = None;
        }
        let mut status = 0;
        while let pid @ 1.. = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) } {
            if now == Some(pid) {
                now = None;
                if is_ending || next.as_ref().is_some_and(|c| c.is_ready) { continue }
                match libc::WEXITSTATUS(status) {
                    _ if is_test => say("the tests run again when a file changes"),
                    _ if libc::WIFSIGNALED(status) => say(&format!("the program was ended by signal {}, and starts again when a file changes", libc::WTERMSIG(status))),
                    code => say(&format!("the program ended with {code}, and starts again when a file changes")),
                }
            } else if next.as_ref().is_some_and(|c| c.pid == pid && c.is_ready) {
                next = None;
            }
        }
    }
}
