//! Connections. Nobody waits for a single one: a thread without work asks the system for
//! news about all of them, and tells the actors that have them.

use crate::rt::dial;
use std::io;
use std::net::{TcpListener, TcpStream};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long a connection may take to come about, with looking up the name.
const PATIENCE: Duration = Duration::from_secs(10);
/// So much is read at once. If less came, there was no more.
pub const PIECE: usize = 64 * 1024;

fn check(n: libc::c_int) -> io::Result<libc::c_int> {
    if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n) }
}

pub fn reason(e: &io::Error) -> String {
    e.to_string().split(" (os error").next().unwrap().to_lowercase()
}

/// What asks the system, and what rings when somebody should stop asking.
fn poll() -> (RawFd, RawFd) {
    static POLL: OnceLock<(RawFd, RawFd)> = OnceLock::new();
    *POLL.get_or_init(|| {
        let poll = check(unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) }).expect("epoll");
        let bell = check(unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) }).expect("eventfd");
        // Every connection is an open file, and the usual limit is low.
        unsafe {
            let mut limit = std::mem::zeroed();
            if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
                limit.rlim_cur = limit.rlim_max;
                libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
            }
        }
        // It is news every time it rings, so nobody has to read what is in there.
        let mut event = libc::epoll_event { events: (libc::EPOLLIN | libc::EPOLLET) as u32, u64: BELL };
        check(unsafe { libc::epoll_ctl(poll, libc::EPOLL_CTL_ADD, bell, &mut event) }).expect("epoll_ctl");
        (poll, bell)
    })
}

/// So many files the program can have open.
pub fn most_files() -> usize {
    poll(); // this made it as large as it can be
    let mut limit = libc::rlimit { rlim_cur: 1024, rlim_max: 1024 };
    unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    limit.rlim_cur.min(1 << 30) as usize
}

const BELL: u64 = u64::MAX;

/// Something happened to a connection.
pub struct News {
    pub fd: RawFd,
    /// Numbers of files are used again, so this says which connection it was.
    pub serial: u32,
    pub came: bool,
    /// Nothing more will come after what is there.
    pub ended: bool,
    pub room: bool,
}

/// From here on there is news about a connection whenever something changes, and first
/// about how it is now. That ends when it is closed.
pub fn watch(fd: RawFd, serial: u32) {
    let what = libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP | libc::EPOLLET;
    let mut event = libc::epoll_event { events: what as u32, u64: (serial as u64) << 32 | fd as u64 };
    check(unsafe { libc::epoll_ctl(poll().0, libc::EPOLL_CTL_ADD, fd, &mut event) }).expect("epoll_ctl");
}

/// Waits for news, but not longer than this.
pub fn wait(time: Option<Duration>, tell: impl FnMut(News)) {
    /// Not every system has the call that knows parts of a millisecond.
    static IS_OLD: AtomicBool = AtomicBool::new(false);
    let mut events = [libc::epoll_event { events: 0, u64: 0 }; 128];
    let (poll, room) = (poll().0, events.len() as i32);
    let mut n = -1;
    if !IS_OLD.load(Relaxed) {
        let time = time.map(|t| libc::timespec { tv_sec: t.as_secs().min(1 << 30) as _, tv_nsec: t.subsec_nanos() as _ });
        let at = time.as_ref().map_or(std::ptr::null(), |t| t as *const _);
        n = unsafe { libc::syscall(libc::SYS_epoll_pwait2, poll, events.as_mut_ptr(), room, at, std::ptr::null::<libc::sigset_t>(), 0usize) } as i32;
        if n < 0 && matches!(io::Error::last_os_error().raw_os_error(), Some(libc::ENOSYS | libc::EPERM)) { IS_OLD.store(true, Relaxed) }
    }
    if IS_OLD.load(Relaxed) {
        let ms = time.map_or(-1, |t| t.as_nanos().div_ceil(1_000_000).min(1 << 30) as i32);
        n = unsafe { libc::epoll_wait(poll, events.as_mut_ptr(), room, ms) };
    }
    events[..n.max(0) as usize].iter().filter(|e| { e.u64 } != BELL).map(|e| {
        let (what, which) = (e.events as i32, e.u64);
        let ended = what & (libc::EPOLLHUP | libc::EPOLLERR | libc::EPOLLRDHUP) != 0;
        News { fd: which as u32 as RawFd, serial: (which >> 32) as u32, came: ended || what & libc::EPOLLIN != 0, ended, room: ended || what & libc::EPOLLOUT != 0 }
    }).for_each(tell);
}

/// Whether the other side closed this connection, at least for what it sends. What is still to be read stays.
pub fn has_left(fd: RawFd) -> bool {
    let mut one = libc::pollfd { fd, events: libc::POLLRDHUP, revents: 0 };
    unsafe { libc::poll(&mut one, 1, 0) > 0 }
}

/// Whoever waits for news stops waiting.
pub fn ring() {
    let one = 1u64;
    unsafe { libc::write(poll().1, (&raw const one).cast(), 8) };
}

pub fn close(fd: RawFd) {
    drop(unsafe { OwnedFd::from_raw_fd(fd) });
}

fn borrowed(fd: RawFd) -> BorrowedFd<'static> {
    unsafe { BorrowedFd::borrow_raw(fd) }
}

pub fn port_number(port: i64) -> Result<u16, String> {
    port.try_into().map_err(|_| format!("a port goes from 0 to 65535, and this is {port}"))
}

pub fn bind(port: i64) -> Result<RawFd, String> {
    let n = port_number(port)?;
    // Whoever listens for IPv6 hears IPv4 too, but not every system has it.
    let listener = TcpListener::bind(("::", n)).or_else(|e| if e.kind() == io::ErrorKind::AddrInUse { Err(e) } else { TcpListener::bind(("0.0.0.0", n)) });
    let listener = listener.map_err(|e| format!("cannot listen at port {port}: {}", reason(&e)))?;
    listener.set_nonblocking(true).map_err(|e| reason(&e))?;
    Ok(listener.into_raw_fd())
}

/// The next connection. None if there is none now.
pub fn accept(fd: RawFd) -> io::Result<Option<RawFd>> {
    loop {
        let got = check(unsafe { libc::accept4(fd, std::ptr::null_mut(), std::ptr::null_mut(), libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC) });
        match got {
            Ok(fd) => {
                let stream = unsafe { TcpStream::from_raw_fd(fd) };
                stream.set_nodelay(true).ok();
                return Ok(Some(stream.into_raw_fd()));
            }
            Err(e) => match e.raw_os_error() {
                Some(libc::EAGAIN) => return Ok(None),
                Some(libc::EMFILE | libc::ENFILE | libc::ENOBUFS | libc::ENOMEM) => return Err(e),
                Some(libc::EBADF | libc::EINVAL | libc::ENOTSOCK) => return Err(e),
                _ => {} // that one was over before it began
            },
        }
    }
}

/// Connects. This waits, so it needs a thread of its own.
pub fn dial(host: &str, port: i64) -> Result<OwnedFd, String> {
    let n = port_number(port)?;
    let failed = |why: String| format!("cannot connect to {host}:{port}: {why}");
    let stream = dial::connect(host, n, Instant::now() + PATIENCE).map_err(failed)?;
    stream.set_nodelay(true).ok();
    stream.set_nonblocking(true).map_err(|e| failed(reason(&e)))?;
    Ok(stream.into())
}

fn stream<T>(fd: RawFd, f: impl FnOnce(&TcpStream) -> T) -> T {
    let s = std::mem::ManuallyDrop::new(unsafe { TcpStream::from_raw_fd(borrowed(fd).as_raw_fd()) });
    f(&s)
}

pub fn port(fd: RawFd) -> i64 {
    stream(fd, |s| s.local_addr().map_or(0, |a| a.port() as i64))
}

/// The other side. Empty if it is gone.
pub fn peer(fd: RawFd) -> String {
    stream(fd, |s| s.peer_addr().map_or(String::new(), |a| std::net::SocketAddr::new(a.ip().to_canonical(), a.port()).to_string()))
}

/// Says that nothing more will be sent.
pub fn say_end(fd: RawFd) {
    stream(fd, |s| s.shutdown(std::net::Shutdown::Write).ok());
}

/// Whoever does not take what is sent to them for a minute is gone.
pub fn give_up_on_silence(fd: RawFd) {
    let ms: libc::c_int = 60_000;
    unsafe { libc::setsockopt(fd, libc::IPPROTO_TCP, libc::TCP_USER_TIMEOUT, (&raw const ms).cast(), size_of_val(&ms) as u32) };
}

pub enum Read {
    Some(Vec<u8>),
    Later,
    End,
}

/// Whether the last call did not work because this is a pipe of another program. Then it takes a second one, so
/// connections pay nothing for that.
fn is_pipe() -> bool { io::Error::last_os_error().raw_os_error() == Some(libc::ENOTSOCK) }

pub fn read(fd: RawFd) -> io::Result<Read> {
    let mut data: Vec<u8> = Vec::with_capacity(PIECE);
    loop {
        let mut n = unsafe { libc::recv(fd, data.as_mut_ptr().cast(), PIECE, 0) };
        if n < 0 && is_pipe() { n = unsafe { libc::read(fd, data.as_mut_ptr().cast(), PIECE) } }
        if n > 0 {
            unsafe { data.set_len(n as usize) }
            return Ok(Read::Some(data));
        }
        if n == 0 { return Ok(Read::End) }
        let e = io::Error::last_os_error();
        match e.kind() {
            io::ErrorKind::WouldBlock => return Ok(Read::Later),
            io::ErrorKind::Interrupted => {}
            _ => return Err(e),
        }
    }
}

/// Gives how much of it went out.
pub fn write(fd: RawFd, data: &[u8]) -> io::Result<usize> {
    let mut done = 0;
    while done < data.len() {
        let rest = &data[done..];
        let mut n = unsafe { libc::send(fd, rest.as_ptr().cast(), rest.len(), libc::MSG_NOSIGNAL) };
        if n < 0 && is_pipe() { n = unsafe { libc::write(fd, rest.as_ptr().cast(), rest.len()) } }
        if n >= 0 {
            done += n as usize;
            continue;
        }
        let e = io::Error::last_os_error();
        match e.kind() {
            io::ErrorKind::WouldBlock => break,
            io::ErrorKind::Interrupted => {}
            _ => return Err(e),
        }
    }
    Ok(done)
}
