//! Connections. Nothing here waits: a thread of its own asks the system what is ready,
//! and tells the actor that has the connection.

use crate::rt::actors;
use std::io;
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use std::sync::OnceLock;
use std::time::Duration;

/// How long a connection may take to come about.
const PATIENCE: Duration = Duration::from_secs(10);
const PIECE: usize = 64 * 1024;

fn check(n: libc::c_int) -> io::Result<libc::c_int> {
    if n < 0 { Err(io::Error::last_os_error()) } else { Ok(n) }
}

pub fn reason(e: &io::Error) -> String {
    e.to_string().split(" (os error").next().unwrap().to_lowercase()
}

/// What asks the system. The thread starts with the first connection.
fn poll() -> RawFd {
    static POLL: OnceLock<RawFd> = OnceLock::new();
    *POLL.get_or_init(|| {
        let poll = check(unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) }).expect("epoll");
        // Every connection is an open file, and the usual limit is low.
        unsafe {
            let mut limit = std::mem::zeroed();
            if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
                limit.rlim_cur = limit.rlim_max;
                libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
            }
        }
        std::thread::spawn(move || {
            let mut events = [libc::epoll_event { events: 0, u64: 0 }; 64];
            loop {
                let n = unsafe { libc::epoll_wait(poll, events.as_mut_ptr(), events.len() as i32, -1) };
                if n <= 0 { continue }
                let ends = (libc::EPOLLHUP | libc::EPOLLERR | libc::EPOLLRDHUP) as u32;
                let ready = events[..n as usize].iter().map(|e| {
                    let (what, fd) = (e.events, e.u64 as RawFd);
                    (fd, what & (libc::EPOLLIN as u32 | ends) != 0, what & (libc::EPOLLOUT as u32 | ends) != 0)
                });
                actors::are_ready(ready);
            }
        });
        poll
    })
}

/// Asks once for news about a connection. It has to be open.
pub fn ask(fd: RawFd, is_new: bool, reads: bool, writes: bool) {
    let mut what = libc::EPOLLONESHOT;
    if reads { what |= libc::EPOLLIN | libc::EPOLLRDHUP }
    if writes { what |= libc::EPOLLOUT }
    // Without a wish it would still hear about errors, once.
    let mut event = libc::epoll_event { events: what as u32, u64: fd as u64 };
    let how = if is_new { libc::EPOLL_CTL_ADD } else { libc::EPOLL_CTL_MOD };
    check(unsafe { libc::epoll_ctl(poll(), how, fd, &mut event) }).expect("epoll_ctl");
}

pub fn close(fd: RawFd) {
    drop(unsafe { OwnedFd::from_raw_fd(fd) });
}

fn borrowed(fd: RawFd) -> BorrowedFd<'static> {
    unsafe { BorrowedFd::borrow_raw(fd) }
}

fn port_number(port: i64) -> Result<u16, String> {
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
    let all = (host, n).to_socket_addrs().map_err(|_| failed("nobody knows this name".into()))?;
    let mut why = "nobody knows this name".to_string();
    for at in all {
        match TcpStream::connect_timeout(&at, PATIENCE) {
            Ok(stream) => {
                stream.set_nodelay(true).ok();
                stream.set_nonblocking(true).map_err(|e| failed(reason(&e)))?;
                return Ok(stream.into());
            }
            Err(e) => why = reason(&e),
        }
    }
    Err(failed(why))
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

pub fn read(fd: RawFd) -> io::Result<Read> {
    let mut data: Vec<u8> = Vec::with_capacity(PIECE);
    loop {
        let n = unsafe { libc::recv(fd, data.as_mut_ptr().cast(), PIECE, 0) };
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
        let n = unsafe { libc::send(fd, rest.as_ptr().cast(), rest.len(), libc::MSG_NOSIGNAL) };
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

/// Takes the text at the front. The start of a letter whose rest did not come yet
/// stays, and what can never be text turns into `\u{fffd}`.
pub fn text_of(bytes: &mut Vec<u8>, is_all: bool) -> String {
    let mut out = String::new();
    let mut at = 0;
    loop {
        match std::str::from_utf8(&bytes[at..]) {
            Ok(s) => {
                out.push_str(s);
                bytes.clear();
                return out;
            }
            Err(e) => {
                let good = at + e.valid_up_to();
                out.push_str(unsafe { std::str::from_utf8_unchecked(&bytes[at..good]) });
                at = good;
                match e.error_len() {
                    None if !is_all => {
                        bytes.drain(..at);
                        return out;
                    }
                    bad => {
                        out.push('\u{fffd}');
                        at += bad.unwrap_or(bytes.len() - at);
                    }
                }
            }
        }
    }
}

#[test]
fn letters_can_come_in_pieces() {
    let whole = "aé€😀z";
    for cut in 0..=whole.len() {
        let mut rest = whole.as_bytes()[..cut].to_vec();
        let first = text_of(&mut rest, false);
        rest.extend(&whole.as_bytes()[cut..]);
        assert_eq!(first + &text_of(&mut rest, false), whole);
        assert!(rest.is_empty());
    }
    assert_eq!(text_of(&mut b"a\xffb\xe2\x82".to_vec(), true), "a\u{fffd}b\u{fffd}");
    assert_eq!(text_of(&mut b"\xe2(".to_vec(), false), "\u{fffd}(");
}
