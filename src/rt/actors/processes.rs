//! Other programs. Each has pipes, which are connections like any other, and one more descriptor that says when it
//! ended. So no thread waits for it. It leads a group of its own, and whatever it started belongs to that, so all of
//! it can be ended at once.
//!
//! Its number is free for another process as soon as somebody asked how it ended. So that and every signal happen
//! with the lock of `CHILDREN`.

use super::*;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// What `processes.Command` says.
pub struct Order {
    pub program: String,
    pub args: Vec<String>,
    pub folder: Option<String>,
    pub variables: Vec<(String, String)>,
    /// Whether it also gets the variables of this program.
    pub inherits: bool,
    pub has_input: bool,
}

struct Child {
    pid: i32,
    /// It leads a group.
    leads: bool,
    /// The number may belong to somebody else.
    is_reaped: bool,
    is_owned: bool,
    code: Option<i64>,
    input: Option<OwnedFd>,
    /// What it writes, what it writes about mistakes, and its end.
    pipes: Option<[OwnedFd; 3]>,
    fds: [RawFd; 3],
    is_empty: [bool; 2],
    /// Which one had its turn last.
    turn: usize,
}

struct Children {
    all: BTreeMap<i64, Child>,
    count: i64,
    /// The program ends, so nothing new begins.
    is_over: bool,
}

static CHILDREN: Mutex<Children> = Mutex::new(Children { all: BTreeMap::new(), count: 0, is_over: false });

fn with<T>(number: i64, f: impl FnOnce(&mut Child) -> T) -> Option<T> {
    open(&CHILDREN).all.get_mut(&number).map(f)
}

impl Child {
    fn signal(&self, signal: i32) {
        if self.is_reaped { return }
        unsafe { libc::kill(if self.leads { -self.pid } else { self.pid }, signal) };
    }

    /// Asks whether it ended, and does not wait. What it left behind in its group ends with it.
    fn look(&mut self) -> Option<i64> {
        if self.is_reaped { return self.code }
        let mut about: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let found = unsafe { libc::waitid(libc::P_PID, self.pid as u32, &mut about, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) };
        if found == 0 && unsafe { about.si_pid() } == 0 { return None }
        // As long as nobody asked for real, no other group can have this number.
        if self.leads { self.signal(libc::SIGKILL) }
        let mut status = 0;
        while unsafe { libc::waitpid(self.pid, &mut status, 0) } < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {}
        self.is_reaped = true;
        // As a shell says it.
        self.code = Some(if libc::WIFSIGNALED(status) { 128 + libc::WTERMSIG(status) } else { libc::WEXITSTATUS(status) } as i64);
        self.code
    }
}

/// Whoever has this has the process, and it ends when this goes.
pub struct Owner(i64);

/// The same for whoever started it, until it belongs to an actor of its own.
struct Starter(i64);

impl Drop for Owner {
    fn drop(&mut self) { end_it(self.0) }
}

impl Drop for Starter {
    fn drop(&mut self) {
        if with(self.0, |c| !c.is_owned) == Some(true) { end_it(self.0) }
    }
}

fn end_it(number: i64) {
    let mut children = open(&CHILDREN);
    let Some(mut child) = children.all.remove(&number) else { return };
    if child.look().is_some() { return }
    child.signal(libc::SIGKILL);
    drop(children);
    // It is gone in a moment. Somebody has to ask how it ended, or it would stay in the list of the system.
    let pid = child.pid;
    aside(move || unsafe { libc::waitpid(pid, null_mut(), 0); });
}

/// The program is over, and so are all that it started.
pub fn end_all() {
    let mut children = open(&CHILDREN);
    children.is_over = true;
    children.all.values().for_each(|c| c.signal(libc::SIGKILL));
}

/// Another program begins, in a test.
pub fn forget() { open(&CHILDREN).is_over = false }

/// Can be read once the process ended.
fn end_of(pid: i32) -> std::io::Result<OwnedFd> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as RawFd;
    if fd >= 0 { return Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
    end_by_thread(pid)
}

/// The same for Linux before 5.3, where a thread has to wait.
fn end_by_thread(pid: i32) -> std::io::Result<OwnedFd> {
    let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if fd < 0 { return Err(std::io::Error::last_os_error()) }
    let bell = unsafe { OwnedFd::from_raw_fd(fd) };
    let theirs = bell.try_clone()?;
    std::thread::Builder::new().name("terium-child".into()).spawn(move || {
        let mut about: libc::siginfo_t = unsafe { std::mem::zeroed() };
        while unsafe { libc::waitid(libc::P_PID, pid as u32, &mut about, libc::WEXITED | libc::WNOWAIT) } < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {}
        let one = 1u64;
        unsafe { libc::write(theirs.as_raw_fd(), (&raw const one).cast(), 8) };
    })?;
    Ok(bell)
}

fn never_waits(fd: &OwnedFd) {
    unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) | libc::O_NONBLOCK) };
}

/// Starts a program, which can wait for the disk.
fn begin(order: Order, is_attached: bool) -> Result<i64, String> {
    let name = &order.program;
    let failed = |why: String| format!("cannot run {name}: {why}");
    if name.is_empty() { return Err("there is no name of a program to run".into()) }
    if let Some((k, _)) = order.variables.iter().find(|(k, _)| k.is_empty() || k.contains('=')) { return Err(failed(format!("`{k}` cannot be the name of a variable"))) }
    if let Some(f) = &order.folder && !std::fs::metadata(f).is_ok_and(|m| m.is_dir()) { return Err(failed(format!("there is no folder {f}"))) }
    // Whoever started this program may not have cared how others ended, and then nobody could ask.
    static HEARS: std::sync::Once = std::sync::Once::new();
    HEARS.call_once(|| unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut action);
        if action.sa_sigaction == libc::SIG_IGN { libc::signal(libc::SIGCHLD, libc::SIG_DFL); }
    });
    let mut command = Command::new(name);
    command.args(&order.args);
    if !order.inherits { command.env_clear(); }
    command.envs(order.variables);
    if let Some(folder) = &order.folder { command.current_dir(folder); }
    // Whatever uses the terminal has to stay in its group.
    if !is_attached {
        command.process_group(0).stdin(if order.has_input { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    let mut started = command.spawn().map_err(|e| failed(match e.kind() {
        std::io::ErrorKind::NotFound => "there is no such program".into(),
        _ => net::reason(&e),
    }))?;
    let pid = started.id() as i32;
    let mut child = Child { pid, leads: !is_attached, is_reaped: false, is_owned: false, code: None, input: started.stdin.take().map(OwnedFd::from), pipes: None, fds: [-1; 3], is_empty: [false; 2], turn: 0 };
    let ready = if is_attached { Ok(()) } else {
        end_of(pid).map(|end| {
            let all = [started.stdout.take().unwrap().into(), started.stderr.take().unwrap().into(), end];
            all[..2].iter().chain(&child.input).for_each(never_waits);
            child.fds = all.each_ref().map(|p| p.as_raw_fd());
            child.pipes = Some(all);
        })
    };
    let mut children = open(&CHILDREN);
    children.count += 1;
    let number = children.count;
    if children.is_over { child.signal(libc::SIGKILL) }
    children.all.insert(number, child);
    drop(children);
    if let Err(e) = ready {
        end_it(number);
        return Err(failed(net::reason(&e)));
    }
    Ok(number)
}

/// Starts a program for whoever will `own` it.
pub fn launch(order: Order) -> Result<i64, String> {
    // Those from before have actors of their own by now.
    forget_held(|s: &Starter| with(s.0, |c| c.is_owned) != Some(false));
    let started = elsewhere("a program to start", move || begin(order, false).map(Starter))?;
    let number = started.0;
    hold_on(started);
    Ok(number)
}

/// It belongs to another actor from here on, which will `own` it as soon as it runs.
pub fn hand_over(number: i64) { with(number, |c| c.is_owned = true); }

/// From here on it ends with the running actor.
pub fn own(number: i64) {
    let Some(pipes) = with(number, |c| {
        c.is_owned = true;
        c.pipes.take()
    }) else { crash("this program is already over") };
    hold_on(Owner(number));
    pipes.into_iter().flatten().for_each(|p| own_connection(p.into_raw_fd()));
}

/// Runs a program that has the terminal of this one, and waits for its end.
pub fn attach(order: Order) -> Result<i64, String> {
    flush();
    // Once it is over, what is held of it does nothing.
    forget_held(|o: &Owner| with(o.0, |_| ()).is_none());
    let started = elsewhere("a program to start", move || begin(order, true).map(Owner))?;
    let number = started.0;
    hold_on(started);
    let pid = with(number, |c| c.pid).unwrap();
    elsewhere("a program to end", move || unsafe {
        let mut about: libc::siginfo_t = std::mem::zeroed();
        while libc::waitid(libc::P_PID, pid as u32, &mut about, libc::WEXITED | libc::WNOWAIT) < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {}
    });
    let code = with(number, |c| c.look()).flatten();
    end_it(number);
    code.ok_or("nobody knows how this program ended".into())
}

pub enum Heard {
    Output(Vec<u8>),
    Errors(Vec<u8>),
    End(i64),
}

/// What came from it. None if there is nothing now, and then `Ready` comes when there is more. The end comes last.
pub fn next(number: i64) -> Option<Heard> {
    let (fds, mut is_empty, turn, was_over) = with(number, |c| (c.fds, c.is_empty, c.turn, c.is_reaped))?;
    let mut code = None;
    let mut knows = was_over;
    loop {
        // Whoever writes without an end should not hide the other one.
        for i in [1 - turn, turn] {
            while !is_empty[i] {
                match read_piece(fds[i]) {
                    Ok(net::Read::Some(data)) => {
                        with(number, |c| (c.is_empty, c.turn) = (is_empty, i));
                        return Some(if i == 0 { Heard::Output(data) } else { Heard::Errors(data) });
                    }
                    Ok(net::Read::Later) => break,
                    Ok(net::Read::End) | Err(_) => is_empty[i] = true,
                }
            }
        }
        if knows { break }
        may_come(fds[2]);
        code = with(number, |c| c.look()).flatten();
        if code.is_none() { break }
        // All that it wrote is in the pipes, even if nobody told us yet. Somebody else may still have them open, and
        // that is not waited for.
        knows = true;
        fds[..2].iter().for_each(|fd| may_be_more(*fd));
    }
    with(number, |c| c.is_empty = is_empty);
    if knows { return code.or(with(number, |c| c.code).flatten()).map(Heard::End) }
    (0..2).filter(|i| !is_empty[*i]).chain([2]).for_each(|i| await_connection(fds[i]));
    None
}

/// Sends a signal to it and to what it started.
pub fn signal(number: i64, signal: i64) {
    if !(1..=64).contains(&signal) { crash(format!("there is no signal {signal}")) }
    with(number, |c| c.signal(signal as i32));
}

pub fn id(number: i64) -> i64 { with(number, |c| c.pid as i64).unwrap_or(0) }

/// What it reads. It belongs to the running actor from here on, and is closed with it. This is -1 if the program has
/// ended already, which can be before anybody comes to ask.
pub fn take_input(number: i64) -> i64 {
    let Some(input) = with(number, |c| c.input.take()) else { return -1 };
    let Some(input) = input else { crash("this program has no input that is open") };
    let fd = input.into_raw_fd();
    own_connection(fd);
    fd as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hears_the_end_on_an_old_system() {
        let mut child = Command::new("sleep").arg("0.05").spawn().unwrap();
        let bell = end_by_thread(child.id() as i32).unwrap();
        let mut one = libc::pollfd { fd: bell.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut one, 1, 60_000) }, 1);
        // Somebody else can still ask how it ended.
        assert!(child.wait().unwrap().success());
    }
}
