//! Who is here: how many connections came in, and from where. Without a limit, somebody who opens more
//! and more of them would use up all files or all memory, and then nobody gets in.

use crate::rt::data::Data;
use crate::rt::{http, log, net, system};
use std::collections::HashMap;
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// About what the least connection takes, here and in the system.
const LEAST_MEMORY: usize = 8 << 10;

struct Limits {
    all: usize,
    /// From one address, and whether that also counts for those in private networks.
    each: usize,
    is_strict: bool,
}

#[derive(Default)]
struct Guests {
    limits: Option<Limits>,
    from: HashMap<String, usize>,
    here: HashMap<RawFd, String>,
    told: Option<Instant>,
}

static GUESTS: Mutex<Option<Guests>> = Mutex::new(None);
static REFUSED: AtomicU64 = AtomicU64::new(0);

fn guests() -> MutexGuard<'static, Option<Guests>> { GUESTS.lock().unwrap_or_else(|e| e.into_inner()) }

impl Limits {
    /// What the system allows, with some room left for files. An address in a private network is often that of
    /// a proxy, behind which all the others are, so without a word of the program it has no limit of its own.
    fn usual() -> Limits {
        let all = (net::most_files() * 9 / 10).min(system::memory() / LEAST_MEMORY).max(1);
        Limits { all, each: (all / 4).max(1), is_strict: false }
    }
}

fn is_private(address: &str) -> bool {
    use std::net::IpAddr;
    match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local() || ip.segments()[..4] == [0; 4],
        Err(_) => true,
    }
}

pub fn limit(all: i64, each: i64) -> Result<(), String> {
    if all < 1 || each < 1 { return Err(format!("a limit of {} connections lets nobody in", all.min(each))) }
    guests().get_or_insert_default().limits = Some(Limits { all: all as usize, each: each as usize, is_strict: true });
    Ok(())
}

/// Somebody new. False if there is no room for them.
pub fn come(fd: RawFd) -> bool {
    let from = http::visitor_of(&net::peer(fd));
    let mut guests = guests();
    let g = guests.get_or_insert_default();
    let limits = g.limits.get_or_insert_with(Limits::usual);
    let of_them = g.from.get(&from).copied().unwrap_or(0);
    let is_full = g.here.len() >= limits.all;
    if !is_full && (of_them < limits.each || !limits.is_strict && is_private(&from)) {
        *g.from.entry(from.clone()).or_default() += 1;
        g.here.insert(fd, from);
        return true;
    }
    REFUSED.fetch_add(1, Ordering::Relaxed);
    // One line a minute is enough, however many there are.
    if g.told.is_some_and(|at| at.elapsed() < Duration::from_secs(60)) { return false }
    g.told = Some(Instant::now());
    let (why, limit) = if is_full { ("there are too many", limits.all) } else { ("there are too many from one address", limits.each) };
    drop(guests);
    let mut fields = vec![("reason".into(), Data::Text(why.into())), ("limit".into(), Data::Int(limit as i64))];
    if !is_full { fields.push(("address".into(), Data::Text(from.into()))) }
    log::complain("connections are refused", fields);
    false
}

/// Before the connection is closed, as its number can be that of another one right after.
pub fn leave(fd: RawFd) {
    let mut guests = guests();
    let Some(g) = guests.as_mut() else { return };
    let Some(from) = g.here.remove(&fd) else { return };
    let Some(n) = g.from.get_mut(&from) else { return };
    *n -= 1;
    if *n == 0 { g.from.remove(&from); }
}

/// Another program begins, in a test.
pub fn forget() { *guests() = None }

pub fn refused() -> u64 { REFUSED.load(Ordering::Relaxed) }

/// What somebody hears for whom there is no room, if they want to talk about HTTP.
pub const FULL: &[u8] = b"HTTP/1.1 503 Service Unavailable\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: 19\r\nretry-after: 10\r\nconnection: close\r\n\r\nService Unavailable";

/// One port has let in so many without a break that others should have a turn.
pub const AT_ONCE: usize = 64;

/// Sends somebody away.
pub fn refuse(fd: RawFd, is_http: bool) {
    if is_http {
        let _ = net::write(fd, FULL);
        net::say_end(fd);
        // With something unread, closing it could take the answer away from them again.
        let _ = net::read(fd);
    }
    net::close(fd);
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_private_networks() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.0.7", "172.16.0.1", "::1", "::", "fd00::", "fe80::", ""] { assert!(super::is_private(a), "{a}") }
        for a in ["8.8.8.8", "172.32.0.1", "2606:4700::", "100.64.0.1"] { assert!(!super::is_private(a), "{a}") }
    }
}
