//! The way to another machine: its addresses, and which of them answers. All of it waits, so it needs a thread
//! that no actor needs.

use crate::rt::net::reason;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::os::fd::{AsRawFd, FromRawFd};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

// Programs ask with `http.is_timeout` whether an error is about time, so these texts are only made here.
pub const LATE: &str = "it took too long";
const LATE_NAME: &str = "looking up its name took too long";
const NOWHERE: &str = "there is no such host";

/// An address that does not answer gets so long before the next one is tried too, as in RFC 8305.
const HEAD_START: Duration = Duration::from_millis(250);
/// Nobody tries more addresses of one host.
const MOST_PLACES: usize = 16;

/// Without a port. An address of IPv6 can also say through which network it goes.
type Found = Option<Vec<SocketAddr>>;

/// The addresses of a host, once they are known. Only the system knows all the ways to find them (`/etc/hosts`,
/// `nsswitch.conf`, search domains), and nobody can interrupt it. So a thread asks, and whoever has no more time
/// leaves it behind.
struct Search {
    host: String,
    since: Instant,
    found: Mutex<Option<Found>>,
    is_done: Condvar,
}

/// So many can run at once, also of those that nobody waits for any more. Others wait until one is done.
const MOST_SEARCHES: usize = 256;
/// Whoever wants the same host waits for the same search, but not for one that hangs since the net was gone.
const FRESH: Duration = Duration::from_secs(5);

struct Searches {
    all: Mutex<Vec<Arc<Search>>>,
    has_room: Condvar,
}

/// Whether an error that ends in a reason says that the time was over.
pub fn is_late(error: &str) -> bool {
    [LATE, LATE_NAME].iter().any(|l| error.strip_suffix(l).is_some_and(|start| start.ends_with(": ")))
}

/// The system gives up on its own too.
fn told(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::TimedOut { LATE.into() } else { reason(e) }
}

fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn left(until: Instant) -> Option<Duration> {
    Some(until.saturating_duration_since(Instant::now())).filter(|l| !l.is_zero())
}

fn ask_system(host: &str) -> Found {
    (host, 0).to_socket_addrs().ok().map(Iterator::collect)
}

impl Searches {
    const fn new() -> Searches {
        Searches { all: Mutex::new(vec![]), has_room: Condvar::new() }
    }

    /// The addresses of a host. None if they are not known in time.
    fn find(&'static self, host: &str, until: Instant, ask: fn(&str) -> Found) -> Option<Found> {
        let search = self.join(host, until, ask)?;
        let mut found = open(&search.found);
        while found.is_none() {
            found = search.is_done.wait_timeout(found, left(until)?).unwrap_or_else(|e| e.into_inner()).0;
        }
        found.clone()
    }

    fn join(&'static self, host: &str, until: Instant, ask: fn(&str) -> Found) -> Option<Arc<Search>> {
        let mut all = open(&self.all);
        loop {
            if let Some(s) = all.iter().find(|s| s.host == host && s.since.elapsed() < FRESH) { return Some(s.clone()) }
            if all.len() < MOST_SEARCHES { break }
            all = self.has_room.wait_timeout(all, left(until)?).unwrap_or_else(|e| e.into_inner()).0;
        }
        let search = Arc::new(Search { host: host.into(), since: Instant::now(), found: Mutex::new(None), is_done: Condvar::new() });
        let mine = search.clone();
        let begun = std::thread::Builder::new().name("eciton-names".into()).spawn(move || {
            let found = ask(&mine.host);
            open(&self.all).retain(|s| !Arc::ptr_eq(s, &mine));
            // Those who want the same host can all go on, so one is not enough.
            self.has_room.notify_all();
            *open(&mine.found) = Some(found);
            mine.is_done.notify_all();
        });
        // Without a thread there is nothing to wait for.
        if begun.is_err() { *open(&search.found) = Some(None) } else { all.push(search.clone()) }
        Some(search)
    }
}

static SEARCHES: Searches = Searches::new();

/// All addresses of a host, for whoever wants each of them.
pub fn addresses(host: &str) -> Result<Vec<IpAddr>, String> {
    let found = SEARCHES.find(host, Instant::now() + Duration::from_secs(5), ask_system).ok_or(LATE)?.ok_or(NOWHERE)?;
    let mut all: Vec<IpAddr> = found.into_iter().map(|a| a.ip()).collect();
    all.sort();
    all.dedup();
    Ok(all)
}

/// Connects to one of the addresses of a host, whichever answers first.
pub fn connect(host: &str, port: u16, until: Instant) -> Result<TcpStream, String> {
    let mut all = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, 0)],
        Err(_) => match SEARCHES.find(host, until, ask_system) {
            Some(found) => found.unwrap_or_default(),
            None => return Err(LATE_NAME.into()),
        }
    };
    all.iter_mut().for_each(|a| a.set_port(port));
    race(&in_turns(all), until)
}

/// The system says which addresses are best. But if one kind of them leads nowhere, all of that kind do.
fn in_turns(all: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let is_v6 = all.first().is_some_and(|a| a.is_ipv6());
    let (first, second): (Vec<SocketAddr>, Vec<SocketAddr>) = all.into_iter().partition(|a| a.is_ipv6() == is_v6);
    let (mut first, mut second) = (first.into_iter(), second.into_iter());
    let mut out = vec![];
    while out.len() < MOST_PLACES {
        let next = [first.next(), second.next()];
        if next == [None, None] { break }
        out.extend(next.into_iter().flatten());
    }
    out
}

/// Tries one address after the other, and does not wait long for one before the next begins.
fn race(places: &[SocketAddr], until: Instant) -> Result<TcpStream, String> {
    let mut why = NOWHERE.to_string();
    let mut open: Vec<TcpStream> = vec![];
    let mut rest = places.iter();
    let mut next = Instant::now();
    loop {
        if open.is_empty() || next <= Instant::now() {
            match rest.next().map(begin) {
                Some(Ok(stream)) => {
                    open.push(stream);
                    next = Instant::now() + HEAD_START;
                }
                Some(Err(e)) => {
                    why = told(&e);
                    continue;
                }
                None if open.is_empty() => return Err(why),
                None => next = until,
            }
        }
        let time = left(until).ok_or(LATE)?.min(next.saturating_duration_since(Instant::now()));
        let mut news: Vec<_> = open.iter().map(|s| libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLOUT, revents: 0 }).collect();
        // A little more than that, as it only knows whole milliseconds.
        unsafe { libc::poll(news.as_mut_ptr(), news.len() as _, time.as_millis().min(1 << 30) as i32 + 1) };
        for i in (0..open.len()).rev().filter(|i| news[*i].revents != 0) {
            let stream = open.remove(i);
            match stream.take_error().and_then(|e| e.map_or(Ok(()), Err)).and_then(|()| stream.set_nonblocking(false)) {
                Ok(()) => return Ok(stream),
                Err(e) => why = told(&e),
            }
            next = Instant::now();
        }
    }
}

/// Begins to connect, and does not wait.
fn begin(place: &SocketAddr) -> io::Result<TcpStream> {
    let mut at: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
    let (family, size) = match place {
        SocketAddr::V4(p) => {
            let to = unsafe { &mut *(&raw mut at).cast::<libc::sockaddr_in>() };
            (to.sin_family, to.sin_port, to.sin_addr.s_addr) = (libc::AF_INET as _, p.port().to_be(), u32::from_ne_bytes(p.ip().octets()));
            (libc::AF_INET, size_of::<libc::sockaddr_in>())
        }
        SocketAddr::V6(p) => {
            let to = unsafe { &mut *(&raw mut at).cast::<libc::sockaddr_in6>() };
            (to.sin6_family, to.sin6_port, to.sin6_addr.s6_addr, to.sin6_scope_id) = (libc::AF_INET6 as _, p.port().to_be(), p.ip().octets(), p.scope_id());
            (libc::AF_INET6, size_of::<libc::sockaddr_in6>())
        }
    };
    let fd = unsafe { libc::socket(family, libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 { return Err(io::Error::last_os_error()) }
    let stream = unsafe { TcpStream::from_raw_fd(fd) };
    if unsafe { libc::connect(fd, (&raw const at).cast(), size as _) } < 0 {
        let e = io::Error::last_os_error();
        if !matches!(e.raw_os_error(), Some(libc::EINPROGRESS | libc::EINTR)) { return Err(e) }
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    fn at(s: &str) -> SocketAddr {
        format!("{s}:0").parse().unwrap()
    }

    const LONG: u64 = 60_000;

    #[test]
    fn a_name_can_take_too_long() {
        static SEARCHES: Searches = Searches::new();
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static MAY_END: Mutex<bool> = Mutex::new(false);
        static ENDS: Condvar = Condvar::new();
        fn hangs(_: &str) -> Found {
            ASKED.fetch_add(1, Ordering::SeqCst);
            drop(ENDS.wait_while(MAY_END.lock().unwrap(), |may| !*may).unwrap());
            Some(vec![at("127.0.0.1")])
        }
        // Everybody gives up in time, and only one asked.
        for _ in 0..3 { assert_eq!(SEARCHES.find("a", soon(20), hangs), None) }
        assert_eq!(open(&SEARCHES.all).len(), 1);
        // There is an end to how many hang.
        for i in 1..MOST_SEARCHES { assert_eq!(SEARCHES.find(&format!("{i}"), soon(0), hangs), None) }
        assert_eq!(SEARCHES.find("one more", soon(20), hangs), None);
        assert_eq!(open(&SEARCHES.all).len(), MOST_SEARCHES);
        // And then everybody goes on.
        let waits = ["a", "one more"].map(|host| std::thread::spawn(move || SEARCHES.find(host, soon(LONG), hangs)));
        *MAY_END.lock().unwrap() = true;
        ENDS.notify_all();
        for w in waits { assert_eq!(w.join().unwrap(), Some(Some(vec![at("127.0.0.1")]))) }
        assert!(ASKED.load(Ordering::SeqCst) <= MOST_SEARCHES + 2);
        assert_eq!(SEARCHES.find("b", soon(LONG), |_| None), Some(None));
    }

    #[test]
    fn asks_the_system() {
        assert!(ask_system("localhost").unwrap().iter().all(|a| a.ip().is_loopback()));
        assert_eq!(ask_system("nowhere.invalid"), None);
        assert_eq!(ask_system("a\0b"), None);
    }

    #[test]
    fn takes_turns() {
        let all = |l: &[&str]| l.iter().map(|s| at(s)).collect::<Vec<_>>();
        assert_eq!(in_turns(all(&["[::1]", "[::2]", "[::3]", "1.1.1.1", "2.2.2.2"])), all(&["[::1]", "1.1.1.1", "[::2]", "2.2.2.2", "[::3]"]));
        assert_eq!(in_turns(all(&["1.1.1.1", "[::1]"])), all(&["1.1.1.1", "[::1]"]));
        assert_eq!(in_turns(vec![at("1.1.1.1"); 100]).len(), MOST_PLACES);
        assert_eq!(in_turns(vec![]), []);
    }

    /// A port that does not answer: nobody takes the connections that wait there, and there is no room for more.
    fn silent() -> (TcpListener, SocketAddr, Vec<TcpStream>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        unsafe { libc::listen(listener.as_raw_fd(), 0) };
        let place = listener.local_addr().unwrap();
        let mut full = vec![];
        while let Ok(s) = TcpStream::connect_timeout(&place, Duration::from_millis(300)) { full.push(s) }
        (listener, place, full)
    }

    #[test]
    fn tries_the_next_address_soon() {
        let (_quiet, silent, _full) = silent();
        let good = TcpListener::bind("127.0.0.1:0").unwrap();
        let there = good.local_addr().unwrap();
        let closed = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap() };
        for places in [&[there][..], &[closed, there], &[silent, there], &[silent, closed, silent, there]] {
            assert_eq!(race(places, soon(LONG)).unwrap().peer_addr().unwrap(), there);
        }
        assert_eq!(race(&[silent, closed], soon(400)).unwrap_err(), LATE);
        assert_eq!(race(&[closed, closed], soon(LONG)).unwrap_err(), "connection refused");
        assert_eq!(race(&[], soon(LONG)).unwrap_err(), NOWHERE);
        // Nobody has to have IPv6.
        if let Ok(six) = TcpListener::bind("[::1]:0") {
            let there = six.local_addr().unwrap();
            assert_eq!(race(&[there], soon(LONG)).unwrap().peer_addr().unwrap(), there);
        }
    }
}
