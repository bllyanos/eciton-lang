//! More than TCP at a port: one address of the machine, sockets in the file system, single packets (UDP), and lines.

use super::*;
use crate::rt::{dial, folders};
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, TcpListener, UdpSocket};
use std::os::fd::FromRawFd;
use std::os::unix::net::{UnixListener, UnixStream};

type Failing<T> = Result<T, String>;

/// The largest line. Whoever sends a longer one means something else, or no good.
pub const MOST_LINE: usize = 64 << 10;

fn address(text: &str) -> Failing<IpAddr> {
    text.parse().map_err(|_| format!("`{text}` is no address. They look like `127.0.0.1` or `::1`"))
}

fn place(at: &str, port: i64) -> Failing<SocketAddr> { Ok(SocketAddr::new(address(at)?, net::port_number(port)?)) }

/// Listens for TCP at one address of this machine only.
pub fn bind_at(at: &str, port: i64) -> Failing<RawFd> {
    let place = place(at, port)?;
    let failed = |e: std::io::Error| format!("cannot listen at {place}: {}", net::reason(&e));
    let listener = TcpListener::bind(place).map_err(failed)?;
    listener.set_nonblocking(true).map_err(failed)?;
    Ok(listener.into_raw_fd())
}

/// Listens at a path. The file goes with the actor.
pub fn bind_unix(path: &str) -> Failing<RawFd> {
    let failed = |e: std::io::Error| format!("cannot listen at {path}: {}", net::reason(&e));
    let listener = folders::socket_at(path, || match UnixListener::bind(path) {
        // A program that crashed left it there if nobody answers.
        Err(e) if e.kind() == ErrorKind::AddrInUse && is_left_behind(path) => {
            std::fs::remove_file(path)?;
            UnixListener::bind(path)
        }
        found => found,
    }).map_err(failed)?;
    listener.set_nonblocking(true).map_err(failed)?;
    Ok(listener.into_raw_fd())
}

fn is_left_behind(path: &str) -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_socket()) && matches!(connect_now(path), Err(e) if e.kind() == ErrorKind::ConnectionRefused)
}

/// A server that has no time for others says so at once, so this never waits.
fn connect_now(path: &str) -> std::io::Result<UnixStream> {
    let at = std::os::unix::net::SocketAddr::from_pathname(path)?;
    let name = at.as_pathname().unwrap().as_os_str().as_encoded_bytes();
    let mut to: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    to.sun_family = libc::AF_UNIX as _;
    for (a, b) in to.sun_path.iter_mut().zip(name) { *a = *b as _ }
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 { return Err(std::io::Error::last_os_error()) }
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    if unsafe { libc::connect(fd, (&raw const to).cast(), size_of_val(&to) as u32) } < 0 { return Err(std::io::Error::last_os_error()) }
    Ok(stream)
}

pub fn dial_unix(path: &str) -> Failing<RawFd> {
    connect_now(path).map(IntoRawFd::into_raw_fd).map_err(|e| format!("cannot connect to {path}: {}", match e.kind() {
        ErrorKind::WouldBlock => "the server has too much to do".into(),
        ErrorKind::NotFound => "there is no such socket".into(),
        _ => net::reason(&e),
    }))
}

/// Waits for the next line of a connection that is read by asking.
pub fn pull_line(fd: RawFd, limit: i64) -> Failing<Option<String>> {
    let until = moment(limit);
    let mut looked = 0;
    loop {
        let before = early(fd);
        if let Some(n) = before[looked..].iter().position(|b| *b == b'\n').map(|n| looked + n) {
            let mut line: Vec<u8> = before.drain(..=n).collect();
            line.pop();
            if line.last() == Some(&b'\r') { line.pop(); }
            return String::from_utf8(line).map(Some).map_err(|_| "this line is no text in UTF-8".into());
        }
        looked = before.len();
        if looked > MOST_LINE { return Err(format!("a line is longer than {MOST_LINE} bytes")) }
        match read_piece(fd).map_err(|e| net::reason(&e))? {
            net::Read::Some(data) => early(fd).extend(data),
            net::Read::End => {
                may_be_more(fd);
                return if looked == 0 { Ok(None) } else { Err("the connection ended in the middle of a line".into()) };
            }
            net::Read::Later => if !wait_for_more(fd, until) { return Err(format!("no line came for {limit} ms")) },
        }
    }
}

// ---- single packets

/// Nothing is larger.
const PACKET: usize = 65_535;

fn udp<T>(fd: RawFd, f: impl FnOnce(&UdpSocket) -> T) -> T {
    f(&std::mem::ManuallyDrop::new(unsafe { UdpSocket::from_raw_fd(fd) }))
}

pub fn bind_udp(at: &str, port: i64) -> Failing<RawFd> {
    let mut place = place(at, port)?;
    // Not every system has IPv6.
    let found = UdpSocket::bind(place).or_else(|e| {
        if !place.ip().is_unspecified() || e.kind() == ErrorKind::AddrInUse { return Err(e) }
        place = SocketAddr::new([0, 0, 0, 0].into(), place.port());
        UdpSocket::bind(place)
    });
    let failed = |e: std::io::Error| format!("cannot listen at {place}: {}", net::reason(&e));
    let socket = found.map_err(failed)?;
    socket.set_nonblocking(true).map_err(failed)?;
    Ok(socket.into_raw_fd())
}

pub fn udp_port(fd: RawFd) -> i64 { udp(fd, |s| s.local_addr().map_or(0, |a| a.port() as i64)) }

/// The next packet, and from where it came. None if there is none now.
pub fn receive_packet(fd: RawFd) -> Option<(Vec<u8>, String, i64)> {
    if !may_come(fd) { return None }
    let mut data = vec![0; PACKET];
    loop {
        match udp(fd, |s| s.recv_from(&mut data)) {
            Ok((n, from)) => {
                may_be_more(fd);
                return Some((data[..n].to_vec(), from.ip().to_canonical().to_string(), from.port() as i64));
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => return None,
            // About a packet from before, which did not get there.
            Err(_) => {}
        }
    }
}

pub fn send_packet(fd: RawFd, data: &[u8], to: &str, port: i64) -> Failing<()> {
    let mut to = place(to, port)?;
    let is_v6 = udp(fd, |s| s.local_addr().is_ok_and(|a| a.is_ipv6()));
    if let (true, IpAddr::V4(ip)) = (is_v6, to.ip()) { to.set_ip(ip.to_ipv6_mapped().into()) }
    loop {
        match udp(fd, |s| s.send_to(data, to)) {
            Ok(_) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::WouldBlock => wait_for_room(fd),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(net::reason(&e)),
        }
    }
}

/// One packet there and one back.
pub fn ask_packet(host: &str, port: i64, data: &[u8], limit: i64) -> Failing<Vec<u8>> {
    let port = net::port_number(port)?;
    if limit < 1 { return Err(format!("no answer comes within {limit} ms")) }
    let (host, data) = (host.to_string(), data.to_vec());
    elsewhere("an answer", move || {
        let until = moment(limit);
        let to = match host.parse() { Ok(ip) => vec![ip], Err(_) => dial::addresses(&host).map_err(|e| format!("{host}: {e}"))? };
        let failed = |e: std::io::Error| match e.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut => format!("no answer from {host}:{port} within {limit} ms"),
            _ => format!("no answer from {host}:{port}: {}", net::reason(&e)),
        };
        let to = SocketAddr::new(to.into_iter().next().ok_or("there is no such host")?, port);
        let here: IpAddr = if to.is_ipv6() { Ipv6Addr::UNSPECIFIED.into() } else { [0, 0, 0, 0].into() };
        let socket = UdpSocket::bind((here, 0)).map_err(failed)?;
        // From here on the system drops what others send.
        socket.connect(to).map_err(failed)?;
        socket.send(&data).map_err(failed)?;
        let mut found = vec![0; PACKET];
        let left = until.map(|u| u.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)));
        socket.set_read_timeout(left).map_err(failed)?;
        let n = socket.recv(&mut found).map_err(failed)?;
        found.truncate(n);
        Ok(found)
    })
}

/// All addresses of a host, as the system finds them.
pub fn addresses(host: &str) -> Failing<Vec<String>> {
    let host = host.to_string();
    let found = elsewhere("the addresses of a host", move || dial::addresses(&host).map_err(|e| format!("{host}: {e}")))?;
    Ok(found.into_iter().map(|a| a.to_string()).collect())
}
