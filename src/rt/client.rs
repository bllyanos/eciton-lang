//! HTTP/1.1, and the beginning of a WebSocket, as in RFC 9110 and RFC 9112, the side of the client, with TLS
//! where the address says `https`. A connection stays open for a while after an answer, and the next request to the
//! same place goes over it. All of it waits, so it runs on a thread that no actor needs.

use crate::rt::http::{is_host, is_plain, is_token, phrase, readable};
use crate::rt::{bytes, system, websocket};
use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MOST_HEAD: u64 = 256 * 1024;
pub const MOST_BODY: u64 = 100_000_000;
const MOST_STEPS: usize = 10;

pub struct Asked {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub timeout: Duration,
    /// Whether to go where the answer sends us.
    pub follows: bool,
}

/// The answer: its status, headers and body, and where it was in the end.
pub struct Page {
    pub status: i64,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Url {
    secure: bool,
    host: String, // an IPv6 address without its brackets
    port: u16,
    target: String, // the path and the query
}

impl Url {
    fn parse(s: &str) -> Result<Url, String> {
        let (scheme, rest) = s.split_once("://").ok_or("an address starts with http:// or https://")?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "http" => false,
            "https" => true,
            _ => return Err("an address starts with http:// or https://".into()),
        };
        let rest = rest.split('#').next().unwrap();
        let (place, target) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
        if place.contains('@') { return Err("a name and a password go into the header `authorization`, not into the address".into()) }
        if !is_host(place) { return Err(format!("`{}` is no name of a host", place.escape_debug())) }
        let (host, port) = match place.strip_prefix('[').and_then(|p| p.split_once(']')) {
            Some((v6, port)) => (v6, port.strip_prefix(':').unwrap_or("")),
            None => place.split_once(':').unwrap_or((place, "")),
        };
        if host.is_empty() { return Err("the address has no host".into()) }
        let port = match port {
            "" => if secure { 443 } else { 80 },
            p => p.parse().ok().filter(|p| *p > 0).ok_or(format!("there is no port {p}"))?,
        };
        let mut url = Url { secure, host: host.to_ascii_lowercase(), port, target: String::new() };
        if !target.starts_with('/') { url.target.push('/') }
        // Letters like é and spaces go out as `%..`, and what is written so already stays.
        for b in target.bytes() {
            if b.is_ascii_graphic() { url.target.push(b as char) } else { url.target.push_str(&format!("%{b:02X}")) }
        }
        Ok(url)
    }

    /// Host and port, as in the header `host`. The usual port is left out.
    fn place(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == if self.secure { 443 } else { 80 } { host } else { format!("{host}:{}", self.port) }
    }

    fn shown(&self) -> String {
        format!("http{}://{}{}", if self.secure { "s" } else { "" }, self.place(), self.target)
    }

    /// Where a link on this page leads.
    fn join(&self, to: &str) -> Result<Url, String> {
        let to = to.split('#').next().unwrap();
        let start = to.split(['/', '?']).next().unwrap();
        if start.contains(':') { return Url::parse(to) }
        if to.starts_with("//") { return Url::parse(&format!("http{}:{to}", if self.secure { "s" } else { "" })) }
        let here = self.target.split('?').next().unwrap();
        let target = match to.chars().next() {
            None => self.target.clone(),
            Some('/') => to.into(),
            Some('?') => format!("{here}{to}"),
            Some(_) => format!("{}/{to}", here.rsplit_once('/').unwrap().0),
        };
        let (path, query) = target.split_at(target.find('?').unwrap_or(target.len()));
        let mut parts: Vec<&str> = vec![];
        for (i, part) in path.split('/').enumerate().skip(1) {
            let is_last = i == path.matches('/').count();
            match part {
                "." => if is_last { parts.push("") },
                ".." => { parts.pop(); if is_last { parts.push("") } }
                part => parts.push(part),
            }
        }
        Url::parse(&format!("http{}://{}/{}{query}", if self.secure { "s" } else { "" }, self.place(), parts.join("/")))
    }

    fn is_same_place(&self, other: &Url) -> bool {
        (self.secure, &self.host, self.port) == (other.secure, &other.host, other.port)
    }
}

/// A connection that nobody uses now, and since when.
struct Idle {
    url: Url,
    line: BufReader<Line>,
    since: Instant,
}

static IDLE: Mutex<Vec<Idle>> = Mutex::new(vec![]);
/// Servers close who is silent, many of them after 5 seconds, others after a minute.
const LONGEST_IDLE: Duration = Duration::from_secs(30);
/// What cannot be asked twice only goes where the server is still there for sure.
const SURELY_THERE: Duration = Duration::from_secs(4);
const MOST_IDLE: usize = 256;
const MOST_IDLE_THERE: usize = 32;

/// A connection from before, if there is one that still works.
fn kept(url: &Url, method: &str, until: Instant) -> Option<BufReader<Line>> {
    let most = if can_repeat(method) { LONGEST_IDLE } else { SURELY_THERE };
    loop {
        let (found, _old) = {
            let mut all = IDLE.lock().unwrap_or_else(|e| e.into_inner());
            let old: Vec<Idle> = all.extract_if(.., |i| i.since.elapsed() > LONGEST_IDLE).collect();
            // The last one was used last.
            let at = all.iter().rposition(|i| i.url.is_same_place(url) && i.since.elapsed() <= most)?;
            (all.remove(at), old) // closing takes time, and others wait for the lock
        };
        let mut line = found.line;
        if line.get_mut().is_quiet() {
            line.get_mut().timed().until = until;
            return Some(line);
        }
    }
}

fn keep(url: Url, line: BufReader<Line>) {
    let mut gone = vec![];
    let mut all = IDLE.lock().unwrap_or_else(|e| e.into_inner());
    if all.iter().filter(|i| i.url.is_same_place(&url)).count() >= MOST_IDLE_THERE {
        let first = all.iter().position(|i| i.url.is_same_place(&url)).unwrap();
        gone.push(all.remove(first));
    } else if all.len() >= MOST_IDLE {
        gone.push(all.remove(0));
    }
    all.push(Idle { url, line, since: Instant::now() });
    drop(all);
}

/// Whether it makes no difference if a server gets this twice.
fn can_repeat(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "PUT" | "DELETE" | "TRACE")
}

/// A connection that gives up when the time is over.
struct Timed {
    stream: TcpStream,
    until: Instant,
}

fn late() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "it took too long")
}

impl Timed {
    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(late()) } else { Ok(Some(left)) }
    }
}

/// A socket says `WouldBlock` when its time is over.
fn in_time<T>(r: io::Result<T>) -> io::Result<T> {
    r.map_err(|e| if e.kind() == io::ErrorKind::WouldBlock { late() } else { e })
}

impl Read for Timed {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(self.left()?)?;
        in_time(self.stream.read(to))
    }
}

impl Write for Timed {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(self.left()?)?;
        in_time(self.stream.write(data))
    }
    fn flush(&mut self) -> io::Result<()> { self.stream.flush() }
}

enum Line {
    Plain(Timed),
    Secure(Box<StreamOwned<ClientConnection, Timed>>),
}

impl Read for Line {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        match self { Line::Plain(s) => s.read(to), Line::Secure(s) => s.read(to) }
    }
}

impl Write for Line {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        match self { Line::Plain(s) => s.write(data), Line::Secure(s) => s.write(data) }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self { Line::Plain(s) => s.flush(), Line::Secure(s) => s.flush() }
    }
}

impl Line {
    fn timed(&mut self) -> &mut Timed {
        match self { Line::Plain(s) => s, Line::Secure(s) => &mut s.sock }
    }

    /// Whether something is there already.
    fn has_more(&mut self) -> bool {
        self.peek().is_ok_and(|n| n > 0)
    }

    /// Looks what is there, without waiting.
    fn peek(&mut self) -> io::Result<usize> {
        let stream = &self.timed().stream;
        stream.set_nonblocking(true)?;
        let found = stream.peek(&mut [0]);
        stream.set_nonblocking(false)?;
        found
    }

    /// Whether the other side is there, and has nothing to say. Whatever comes now is no answer.
    fn is_quiet(&mut self) -> bool {
        if !self.peek().is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock) { return false }
        match self {
            Line::Plain(_) => true,
            Line::Secure(s) => s.conn.process_new_packets().is_ok_and(|s| s.plaintext_bytes_to_read() == 0 && !s.peer_has_closed()),
        }
    }
}

/// Whom to trust: the certificates of the system, or those in the file `SSL_CERT_FILE`.
fn trusted() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let own = std::env::var("SSL_CERT_FILE").ok();
        let usual = ["/etc/ssl/certs/ca-certificates.crt", "/etc/pki/tls/certs/ca-bundle.crt", "/etc/ssl/ca-bundle.pem", "/etc/ssl/cert.pem"];
        let file = own.as_deref().or(usual.into_iter().find(|f| std::path::Path::new(f).exists()))
            .ok_or("this system has no certificates to trust: `SSL_CERT_FILE` can name a file with them")?;
        config(file)
    }).clone()
}

fn config(file: &str) -> Result<Arc<ClientConfig>, String> {
    let wrong = |e: &dyn std::fmt::Display| format!("cannot read the certificates in {file}: {e}");
    let mut roots = RootCertStore::empty();
    // Some systems keep old ones that nobody can use any more.
    roots.add_parsable_certificates(CertificateDer::pem_file_iter(file).map_err(|e| wrong(&e))?.filter_map(Result::ok));
    if roots.is_empty() { return Err(wrong(&"there are none")) }
    #[allow(deprecated)] // `ring` knows nothing against quantum computers, and builds everywhere
    let mut config = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions().map_err(|e| wrong(&e))?
        .with_root_certificates(roots).with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// The side of the client of TLS with this host. An empty file means the certificates that are trusted anyway.
pub fn secrets(host: &str, file: &str) -> Result<ClientConnection, String> {
    let mut config = (*if file.is_empty() { trusted() } else { config(file) }?).clone();
    config.alpn_protocols.clear(); // it is no HTTP
    let name = ServerName::try_from(host.to_string()).map_err(|_| format!("`{}` cannot have a certificate", host.escape_debug()))?;
    ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())
}

fn connect(url: &Url, until: Instant, trust: Trust) -> Result<Line, String> {
    let places: Vec<_> = (url.host.as_str(), url.port).to_socket_addrs().map_err(|_| "there is no such host".to_string())?.collect();
    let mut why = "there is no such host".to_string();
    for (i, place) in places.iter().enumerate() {
        // One address that does not answer leaves time for the others.
        let left = until.saturating_duration_since(Instant::now()) / (places.len() - i) as u32;
        if left.is_zero() { return Err(late().to_string()) }
        let stream = match TcpStream::connect_timeout(place, left) {
            Ok(stream) => stream,
            Err(e) => { why = if e.kind() == io::ErrorKind::TimedOut { late().to_string() } else { crate::rt::net::reason(&e) }; continue }
        };
        let _ = stream.set_nodelay(true);
        let stream = Timed { stream, until };
        if !url.secure { return Ok(Line::Plain(stream)) }
        let name = ServerName::try_from(url.host.clone()).map_err(|_| format!("`{}` cannot have a certificate", url.host))?;
        let tls = ClientConnection::new(trust()?, name).map_err(|e| e.to_string())?;
        return Ok(Line::Secure(Box::new(StreamOwned::new(tls, stream))));
    }
    Err(why)
}

/// What is wrong with a request that a program made.
fn mistake(asked: &Asked) -> Option<String> {
    if !is_token(&asked.method) || asked.method == "CONNECT" { return Some(format!("`{}` is no method for a request", asked.method.escape_debug())) }
    asked.headers.iter().find_map(|(name, value)| {
        if !is_token(name) { return Some(format!("`{}` cannot be the name of a header", name.escape_debug())) }
        if ["host", "content-length", "transfer-encoding", "connection"].iter().any(|n| name.eq_ignore_ascii_case(n)) { return Some(format!("the header `{name}` is set by itself")) }
        (!is_plain(value)).then(|| format!("the header `{name}` has a character that cannot be there: `{}`", value.escape_debug()))
    })
}

fn head_of(url: &Url, method: &str, headers: &[(String, String)], body: &[u8]) -> String {
    let mut out = format!("{method} {} HTTP/1.1\r\nhost: {}\r\n", url.target, url.place());
    for (name, value) in [("user-agent", "swarm"), ("accept", "*/*")] {
        if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) { out.push_str(&format!("{name}: {value}\r\n")) }
    }
    if !body.is_empty() || matches!(method, "POST" | "PUT" | "PATCH") { out.push_str(&format!("content-length: {}\r\n", body.len())) }
    for (name, value) in headers { out.push_str(&format!("{name}: {value}\r\n")) }
    out + "\r\n"
}

fn told(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::UnexpectedEof => "the connection ended in the middle of the answer".into(),
        io::ErrorKind::InvalidData | io::ErrorKind::TimedOut => e.to_string(),
        _ => crate::rt::net::reason(&e),
    }
}

/// One line, without its end. `left` is what all of them together may still have.
fn line(from: &mut impl BufRead, left: &mut u64) -> Result<Vec<u8>, String> {
    let mut line = vec![];
    let n = from.by_ref().take(*left).read_until(b'\n', &mut line).map_err(told)?;
    *left -= n as u64;
    if line.pop() != Some(b'\n') { return Err(if *left == 0 { "the head of the answer is too long".into() } else { told(io::ErrorKind::UnexpectedEof.into()) }) }
    if line.last() == Some(&b'\r') { line.pop(); }
    Ok(line)
}

struct Head {
    status: i64,
    headers: Vec<(String, String)>,
    /// Whether the connection is there for another request.
    stays: bool,
}

impl Head {
    /// What a header says, which can have several parts and stand there several times.
    fn all(&self, name: &str) -> Vec<String> {
        self.headers.iter().filter(|(n, _)| n == name).flat_map(|(_, v)| v.split(',')).map(|v| v.trim().to_ascii_lowercase()).collect()
    }
}

fn read_head(from: &mut impl BufRead) -> Result<Head, String> {
    let mut left = MOST_HEAD;
    loop {
        let first = readable(&line(from, &mut left)?);
        let status = first.strip_prefix("HTTP/1.").and_then(|r| r.get(1..)?.strip_prefix(' ')?.get(..3)?.parse::<u16>().ok()).filter(|s| (100..=999).contains(s));
        let status = status.ok_or("the answer is no HTTP")?;
        let mut headers: Vec<(String, String)> = vec![];
        loop {
            let line = readable(&line(from, &mut left)?);
            if line.is_empty() { break }
            // Long ago, a value could go on in the next line.
            if line.starts_with([' ', '\t']) && let Some((_, value)) = headers.last_mut() {
                value.push(' ');
                value.push_str(line.trim_matches([' ', '\t']));
                continue;
            }
            let (name, value) = line.split_once(':').filter(|(n, _)| is_token(n)).ok_or("a header of the answer makes no sense")?;
            headers.push((name.to_ascii_lowercase(), value.trim_matches([' ', '\t']).into()));
        }
        // Before the answer there can be others that only say that it will come.
        match status {
            100 | 102..200 => {}
            _ => {
                let mut head = Head { status: status as i64, headers, stays: false };
                head.stays = !first.starts_with("HTTP/1.0") && !head.all("connection").iter().any(|c| c == "close");
                return Ok(head);
            }
        }
    }
}

fn too_much() -> String {
    format!("the answer has more than {} MB", MOST_BODY / 1_000_000)
}

/// What is still to come of an answer.
#[derive(Debug, PartialEq)]
enum Rest {
    Bytes(u64),
    /// So many bytes until the next piece says how long it is, and whether there was one before.
    Pieces(u64, bool),
    /// Everything until the connection ends.
    All,
}

impl Rest {
    fn of(method: &str, head: &Head) -> Result<Rest, String> {
        if head.status == 101 { return Err("the server wants to talk in another protocol".into()) }
        if method == "HEAD" || matches!(head.status, 204 | 304) { return Ok(Rest::Bytes(0)) }
        let codings = head.all("transfer-encoding");
        if codings == ["chunked"] { return Ok(Rest::Pieces(0, false)) }
        if !codings.is_empty() { return Err(format!("the answer is packed as `{}`, which nobody asked for", codings.join(", "))) }
        let sizes = head.all("content-length");
        let Some(size) = sizes.first() else { return Ok(Rest::All) };
        let size = Some(size).filter(|s| sizes.iter().all(|o| o == *s) && s.bytes().all(|b| b.is_ascii_digit())).and_then(|s| s.parse().ok());
        size.map(Rest::Bytes).ok_or("the answer has no clear length".into())
    }

    /// Adds what comes next, as much as is there. False is the end.
    fn next(&mut self, from: &mut impl BufRead, to: &mut Vec<u8>) -> Result<bool, String> {
        if let Rest::Pieces(left @ 0, had_one) = self {
            if *had_one && !line(from, &mut MOST_HEAD.clone())?.is_empty() { return Err("a piece of the answer is longer than it says".into()) }
            let size = readable(&line(from, &mut MOST_HEAD.clone())?);
            let size = size.split(';').next().unwrap().trim();
            *left = Some(size).filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|s| u64::from_str_radix(s, 16).ok()).ok_or("a piece of the answer has no size")?;
            *had_one = true;
            if *left == 0 {
                let mut most = MOST_HEAD;
                while !line(from, &mut most)?.is_empty() {}
                *self = Rest::Bytes(0);
            }
        }
        if *self == Rest::Bytes(0) { return Ok(false) }
        let there = loop {
            match from.fill_buf() {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(told(e)),
                Ok(_) => break from.fill_buf().map_err(told)?,
            }
        };
        let n = match self {
            Rest::All if there.is_empty() => return Ok(false),
            _ if there.is_empty() => return Err(told(io::ErrorKind::UnexpectedEof.into())),
            Rest::All => there.len(),
            Rest::Bytes(left) | Rest::Pieces(left, _) => {
                let n = there.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                *left -= n as u64;
                n
            }
        };
        to.extend(&there[..n]);
        from.consume(n);
        Ok(true)
    }

    fn all(&mut self, from: &mut impl BufRead) -> Result<Vec<u8>, String> {
        let mut body = vec![];
        loop {
            let known = match self { Rest::Bytes(n) | Rest::Pieces(n, _) => *n, Rest::All => 0 };
            if known.saturating_add(body.len() as u64) > MOST_BODY { return Err(too_much()) }
            if !self.next(from, &mut body)? { return Ok(body) }
        }
    }
}

/// Sends a request and waits for the head of the answer. With an error it says whether
/// nothing at all came back.
fn ask(line: &mut BufReader<Line>, head: &str, body: &[u8]) -> Result<Head, (bool, String)> {
    let to = line.get_mut();
    let sent = to.write_all(head.as_bytes()).and_then(|()| to.write_all(body)).and_then(|()| to.flush());
    // Whoever does not want the body may answer and hang up before all of it is there.
    let is_late = |e: &io::Error| e.kind() == io::ErrorKind::TimedOut;
    match (line.fill_buf().map(|b| b.is_empty()), sent) {
        (Ok(false), sent) => {
            let mut head = read_head(line).map_err(|why| (false, why))?;
            head.stays &= sent.is_ok();
            Ok(head)
        }
        (_, Err(e)) | (Err(e), _) => Err((!is_late(&e), told(e))),
        (Ok(true), Ok(())) => Err((true, told(io::ErrorKind::UnexpectedEof.into()))),
    }
}

/// An answer whose body is still to come.
pub struct Coming {
    page: Page,
    rest: Rest,
    line: Option<BufReader<Line>>, // until the end
    stays: bool,
    at: Url,
    /// For each piece, if they are read one by one.
    patience: Duration,
}

/// So much is given at once, if it is there.
const PIECE: usize = 256 * 1024;
/// So long more is added to a piece. A server that never stops would else keep the first one back.
const GATHERING: Duration = Duration::from_millis(10);

impl Coming {
    fn all(mut self) -> Result<Page, String> {
        if let Some(line) = &mut self.line { self.page.body = self.rest.all(line)? }
        self.end();
        Ok(self.page)
    }

    fn end(&mut self) {
        let Some(line) = self.line.take() else { return };
        // It is empty if the size was known. Otherwise nobody knows whether more would come.
        if self.stays && self.rest == Rest::Bytes(0) && line.buffer().is_empty() { keep(self.at.clone(), line) }
    }

    /// The next piece of the body: what is there, but at least something. None is the end.
    pub fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some(line) = &mut self.line else { return Ok(None) };
        let start = Instant::now();
        line.get_mut().timed().until = start + self.patience;
        let mut out = vec![];
        loop {
            if !self.rest.next(line, &mut out)? {
                self.end();
                return Ok(Some(out).filter(|o| !o.is_empty()));
            }
            if out.len() >= PIECE || start.elapsed() > GATHERING || line.buffer().is_empty() && !line.get_mut().has_more() { return Ok(Some(out)) }
        }
    }
}

/// Sends a request, and gives the head of the answer. Its body comes piece by piece, unless it is
/// about something that went wrong.
pub fn open_answer(asked: Asked) -> Result<(Page, Option<Coming>), String> {
    let (start, patience) = (asked.url.clone(), asked.timeout);
    let failed = |why: String| format!("cannot fetch {start}: {why}");
    let coming = begin(asked, &trusted, true).map_err(failed)?;
    if !(200..300).contains(&coming.page.status) { return Ok((coming.all().map_err(failed)?, None)) }
    let page = Page { status: coming.page.status, headers: coming.page.headers.clone(), body: vec![], url: coming.page.url.clone() };
    Ok((page, Some(Coming { patience, ..coming })))
}

type Trust<'a> = &'a dyn Fn() -> Result<Arc<ClientConfig>, String>;

/// Asks over a connection from before or a new one. Without `keeps` it is always a new one.
fn reach(url: &Url, asked: &Asked, until: Instant, trust: Trust, keeps: bool) -> Result<Coming, String> {
    let head = head_of(url, &asked.method, &asked.headers, &asked.body);
    let coming = |line, head: Head| {
        let rest = Rest::of(&asked.method, &head)?;
        let page = Page { status: head.status, headers: head.headers, body: vec![], url: url.shown() };
        Ok(Coming { page, rest, line: Some(line), stays: head.stays && keeps, at: url.clone(), patience: asked.timeout })
    };
    if keeps && let Some(mut line) = kept(url, &asked.method, until) {
        match ask(&mut line, &head, &asked.body) {
            Ok(head) => return coming(line, head),
            // The server closed it at the same moment.
            Err((true, _)) if can_repeat(&asked.method) => {}
            Err((_, why)) => return Err(why),
        }
    }
    let mut line = BufReader::with_capacity(16 * 1024, connect(url, until, trust)?);
    let head = ask(&mut line, &head, &asked.body).map_err(|e| e.1)?;
    coming(line, head)
}

/// Sends a request, and gives what came back. A status like 404 is an answer too.
pub fn send(asked: Asked) -> Result<Page, String> {
    send_with(asked, &trusted, true)
}

fn send_with(asked: Asked, trust: Trust, keeps: bool) -> Result<Page, String> {
    let start = asked.url.clone();
    begin(asked, trust, keeps).and_then(Coming::all).map_err(|why| format!("cannot fetch {start}: {why}"))
}

/// The first answer that leads nowhere else.
fn begin(mut asked: Asked, trust: Trust, keeps: bool) -> Result<Coming, String> {
    if let Some(why) = mistake(&asked) { return Err(why) }
    let mut url = Url::parse(&asked.url)?;
    let until = Instant::now() + asked.timeout;
    for _ in 0..=MOST_STEPS {
        let coming = reach(&url, &asked, until, trust, keeps)?;
        let status = coming.page.status;
        let to = coming.page.headers.iter().find(|(n, _)| n == "location").filter(|_| asked.follows && matches!(status, 301 | 302 | 303 | 307 | 308));
        let Some((_, to)) = to else { return Ok(coming) };
        let next = url.join(to).map_err(|e| format!("it leads to `{}`, and {e}", to.escape_debug()))?;
        // Then the connection is free again. What stands there is for nobody.
        let _ = coming.all();
        // After a form was sent, the next page is only looked at.
        if (status == 303 && asked.method != "HEAD") || (matches!(status, 301 | 302) && asked.method == "POST") {
            asked.method = "GET".into();
            asked.body.clear();
            asked.headers.retain(|(n, _)| !n.to_ascii_lowercase().starts_with("content-"));
        }
        // What proves who we are is for one server, and not for others it knows.
        if !url.is_same_place(&next) {
            asked.headers.retain(|(n, _)| !["authorization", "cookie", "proxy-authorization"].iter().any(|s| n.eq_ignore_ascii_case(s)));
        }
        url = next;
    }
    Err(format!("it was sent on more than {MOST_STEPS} times"))
}

/// A connection that is a WebSocket from here on.
pub struct Socket {
    pub stream: OwnedFd,
    pub tls: Option<Box<ClientConnection>>,
    /// What came right behind the answer.
    pub came: Vec<u8>,
}

/// Asks a server to go on as a WebSocket, at an address like `wss://example.com/chat`.
pub fn open(asked: Asked) -> Result<Socket, String> {
    open_with(asked, &trusted)
}

fn open_with(asked: Asked, trust: Trust) -> Result<Socket, String> {
    let failed = |why: String| format!("cannot connect to {}: {why}", asked.url);
    if let Some(why) = mistake(&asked) { return Err(failed(why)) }
    let own = ["upgrade", "sec-websocket-key", "sec-websocket-version", "sec-websocket-extensions"];
    if let Some((name, _)) = asked.headers.iter().find(|(n, _)| own.iter().any(|o| n.eq_ignore_ascii_case(o))) { return Err(failed(format!("the header `{name}` is set by itself"))) }
    let (scheme, rest) = asked.url.split_once("://").unwrap_or_default();
    let scheme = match scheme.to_ascii_lowercase().as_str() {
        "ws" | "http" => "http",
        "wss" | "https" => "https",
        _ => return Err(failed("an address starts with ws:// or wss://".into())),
    };
    let url = Url::parse(&format!("{scheme}://{rest}")).map_err(failed)?;
    let key = bytes::base64(&system::random_bytes(16));
    let mut head = format!("GET {} HTTP/1.1\r\nhost: {}\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-version: 13\r\nsec-websocket-key: {key}\r\n", url.target, url.place());
    for (name, value) in &asked.headers { head.push_str(&format!("{name}: {value}\r\n")) }
    let mut line = BufReader::new(connect(&url, Instant::now() + asked.timeout, trust).map_err(failed)?);
    let to = line.get_mut();
    to.write_all((head + "\r\n").as_bytes()).and_then(|()| to.flush()).map_err(|e| failed(told(e)))?;
    let Head { status, headers, .. } = read_head(&mut line).map_err(failed)?;
    if status != 101 { return Err(failed(format!("the server answers {status} {}", phrase(status as u16)).trim_end().into())) }
    let all = |name: &str| headers.iter().filter(|(n, _)| n == name).flat_map(|(_, v)| v.split(',')).map(|v| v.trim().to_string()).collect::<Vec<_>>();
    let has = |name: &str, word: &str| all(name).iter().any(|v| v.eq_ignore_ascii_case(word));
    if !has("upgrade", "websocket") || !has("connection", "upgrade") || all("sec-websocket-accept") != [websocket::accept(&key)] { return Err(failed("the server does not speak WebSocket".into())) }
    if !all("sec-websocket-extensions").is_empty() { return Err(failed("the server wants an extension that nobody asked for".into())) }
    let wanted: Vec<&str> = asked.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case("sec-websocket-protocol")).flat_map(|(_, v)| v.split(',')).map(str::trim).collect();
    if let Some(other) = all("sec-websocket-protocol").iter().find(|p| !wanted.contains(&p.as_str())) { return Err(failed(format!("the server wants to speak `{}`, which nobody asked for", other.escape_debug()))) }
    let mut came = line.buffer().to_vec();
    let (stream, tls) = match line.into_inner() {
        Line::Plain(s) => (s.stream, None),
        Line::Secure(s) => {
            let (mut tls, s) = s.into_parts();
            // It can have more than it gave so far. At the end of that it says `WouldBlock`.
            let _ = tls.reader().read_to_end(&mut came);
            (s.stream, Some(Box::new(tls)))
        }
    };
    stream.set_nonblocking(true).map_err(|e| failed(told(e)))?;
    Ok(Socket { stream: stream.into(), tls, came })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn asked(method: &str, url: &str) -> Asked {
        Asked { method: method.into(), url: url.into(), headers: vec![], body: vec![], timeout: Duration::from_secs(5), follows: true }
    }

    /// Gives each connection the next answer, and then everything it was sent.
    fn server(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        let run = std::thread::spawn(move || answers.iter().map(|answer| {
            let mut from = BufReader::new(listener.accept().unwrap().0);
            let (mut all, mut size) = (String::new(), 0);
            loop {
                let mut line = String::new();
                if from.read_line(&mut line).unwrap() == 0 { break }
                if let Some(n) = line.strip_prefix("content-length: ") { size = n.trim().parse().unwrap() }
                all.push_str(&line);
                if line == "\r\n" { break }
            }
            let mut body = vec![0; size];
            from.read_exact(&mut body).unwrap();
            from.get_mut().write_all(answer.as_bytes()).unwrap();
            all + std::str::from_utf8(&body).unwrap()
        }).collect());
        (at, run)
    }

    #[test]
    fn reads_addresses() {
        let shown = |s: &str| Url::parse(s).map(|u| u.shown());
        for (from, to) in [
            ("http://a.b", "http://a.b/"), ("HTTPS://A.b:443/x?y=1#z", "https://a.b/x?y=1"), ("http://a:443?q", "http://a:443/?q"),
            ("http://[::1]:80/a b/é%20", "http://[::1]/a%20b/%C3%A9%20"),
        ] { assert_eq!(shown(from).as_deref(), Ok(to)) }
        for wrong in ["a.b", "ftp://a", "http://", "http://a:0/", "http://a:99999/", "http://me:pw@a/", "http://a b/", "http://a\r\nx: y/", "http://é.com/"] { assert!(shown(wrong).is_err(), "{wrong}") }
        let page = Url::parse("https://a.b/x/y?q=1").unwrap();
        for (to, at) in [
            ("/z", "https://a.b/z"), ("z", "https://a.b/x/z"), ("../z", "https://a.b/z"), ("../../../z/.", "https://a.b/z/"), ("?r", "https://a.b/x/y?r"), ("", "https://a.b/x/y?q=1"),
            ("//c/d", "https://c/d"), ("http://c", "http://c/"), ("z?u=http://c/../d", "https://a.b/x/z?u=http://c/../d"), ("..", "https://a.b/"),
        ] { assert_eq!(page.join(to).unwrap().shown(), at, "{to}") }
    }

    #[test]
    fn understands_answers() {
        let read = |method: &str, answer: &str| {
            let mut from = answer.as_bytes();
            let head = read_head(&mut from)?;
            Ok::<_, String>((head.status, String::from_utf8(Rest::of(method, &head)?.all(&mut from)?).unwrap()))
        };
        for (method, answer, status, body) in [
            ("GET", "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi more", 200, "hi"),
            ("GET", "HTTP/1.0 404\r\n\r\nto the end", 404, "to the end"),
            ("GET", "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 201 Made\r\nContent-Length: 1, 1\r\n\r\nx", 201, "x"),
            ("HEAD", "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n", 200, ""),
            ("GET", "HTTP/1.1 204 No\r\ncontent-length: 2\r\n\r\n", 204, ""),
            ("GET", "HTTP/1.1 200 OK\nTransfer-Encoding: Chunked\n\n2;a=b\nhe\n3\nllo\n0\nx: y\n\n", 200, "hello"),
        ] { assert_eq!(read(method, answer), Ok((status, body.into())), "{answer}") }
        for (answer, why) in [
            ("", "the connection ended"), ("hello\r\n\r\n", "the answer is no HTTP"), ("HTTP/1.1 200 OK\r\na b\r\n\r\n", "a header"),
            ("HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nhi", "the connection ended"), ("HTTP/1.1 200 OK\r\ncontent-length: 5, 6\r\n\r\nhi", "the answer has no clear length"),
            ("HTTP/1.1 200 OK\r\ncontent-length: 999999999999\r\n\r\n", "the answer has more than 100 MB"), ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n+2\r\nhi\r\n", "a piece"),
            ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\nffffffffffffffff\r\nhi\r\n", "the answer has more"), ("HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n1\r\nhi\r\n", "a piece"),
            ("HTTP/1.1 200 OK\r\ntransfer-encoding: gzip, chunked\r\n\r\n", "the answer is packed"), ("HTTP/1.1 101 Switch\r\n\r\n", "the server wants"),
        ] { assert!(read("GET", answer).is_err_and(|e| e.starts_with(why)), "{answer}") }
        assert!(read("GET", &format!("HTTP/1.1 200 OK\r\na: {}\r\n\r\n", "x".repeat(300_000))).is_err());
    }

    #[test]
    fn sends_requests_and_goes_where_they_lead() {
        let (other, there) = server(vec!["HTTP/1.1 200 OK\r\n\r\nhere".into()]);
        let (at, run) = server(vec!["HTTP/1.1 303 See\r\nlocation: /b?c\r\ncontent-length: 0\r\n\r\n".into(), format!("HTTP/1.1 302 Found\r\nlocation: {other}/d\r\n\r\n")]);
        let mut form = asked("POST", &format!("{at}/a"));
        form.headers = vec![("Authorization".into(), "secret".into()), ("content-type".into(), "text/plain".into()), ("x-one".into(), "1".into())];
        form.body = b"n=1".to_vec();
        let page = send(form).unwrap();
        assert_eq!((page.status, &page.body[..], page.url), (200, &b"here"[..], format!("{other}/d")));
        let sent = run.join().unwrap();
        let host = at.strip_prefix("http://").unwrap();
        assert_eq!(sent[0], format!("POST /a HTTP/1.1\r\nhost: {host}\r\nuser-agent: swarm\r\naccept: */*\r\ncontent-length: 3\r\nAuthorization: secret\r\ncontent-type: text/plain\r\nx-one: 1\r\n\r\nn=1"));
        assert!(sent[1].starts_with("GET /b?c HTTP/1.1\r\n") && sent[1].contains("secret") && !sent[1].contains("content-"));
        let last = &there.join().unwrap()[0];
        assert!(last.starts_with("GET /d HTTP/1.1\r\n") && last.contains("x-one") && !last.contains("secret"));
        let (at, _run) = server(vec!["HTTP/1.1 302 Found\r\nlocation: /b\r\n\r\n".into()]);
        assert_eq!(send(Asked { follows: false, ..asked("GET", &at) }).unwrap().status, 302);
    }

    #[test]
    fn says_what_is_wrong() {
        let closed = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); format!("http://{}/", l.local_addr().unwrap()) };
        assert_eq!(send(asked("GET", &closed)).err().unwrap(), format!("cannot fetch {closed}: connection refused"));
        assert!(send(asked("GET", "http://nowhere.invalid/")).err().unwrap().ends_with("there is no such host"));
        assert!(send(asked("GE T", &closed)).is_err());
        for (name, value) in [("a b", "c"), ("a", "b\r\nc: d"), ("Host", "x")] { assert!(send(Asked { headers: vec![(name.into(), value.into())], ..asked("GET", &closed) }).err().unwrap().contains("header")) }
        // A server that never says anything.
        let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
        let start = Instant::now();
        let why = send(Asked { timeout: Duration::from_millis(100), ..asked("GET", &format!("http://{}", quiet.local_addr().unwrap())) }).err().unwrap();
        assert!(why.ends_with("it took too long") && start.elapsed() < Duration::from_secs(2), "{why}");
        let (at, _run) = server(vec!["HTTP/1.1 302 Found\r\nlocation: /\r\n\r\n".into(); 11]);
        assert!(send(asked("GET", &at)).err().unwrap().ends_with("more than 10 times"));
    }

    /// Answers so many requests on every connection, and says how many connections there were.
    fn patient(each: usize, last: &'static str) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/", listener.local_addr().unwrap());
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = count.clone();
        std::thread::spawn(move || for stream in listener.incoming() {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::thread::spawn(move || {
                let mut from = BufReader::new(stream.unwrap());
                for i in 1..=each {
                    let mut size = 0;
                    loop {
                        let mut line = String::new();
                        if from.read_line(&mut line).unwrap_or(0) == 0 { return }
                        if let Some(n) = line.strip_prefix("content-length: ") { size = n.trim().parse().unwrap() }
                        if line == "\r\n" { break }
                    }
                    from.read_exact(&mut vec![0; size]).unwrap();
                    let answer = if i < each || last.is_empty() { "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n2\r\nhi\r\n0\r\n\r\n" } else { last };
                    from.get_mut().write_all(answer.as_bytes()).unwrap();
                }
            });
        });
        (at, count)
    }

    #[test]
    fn uses_connections_again() {
        // Piece by piece the connection is free after the last one.
        let (at, seen) = patient(usize::MAX, "");
        for _ in 0..3 {
            let mut coming = open_answer(asked("GET", &at)).unwrap().1.unwrap();
            let mut all = vec![];
            while let Some(piece) = coming.next().unwrap() { all.extend(piece) }
            assert_eq!((&all[..], coming.next()), (&b"hi"[..], Ok(None)));
        }
        assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1);
        let count = |c: &Arc<std::sync::atomic::AtomicUsize>| c.load(std::sync::atomic::Ordering::SeqCst);
        let (at, seen) = patient(usize::MAX, "");
        for method in ["GET", "POST", "GET", "PUT"] { assert_eq!(send(Asked { body: b"some".to_vec(), ..asked(method, &at) }).unwrap().body, b"hi") }
        assert_eq!(count(&seen), 1);
        // Two at once need two, and both stay for the next ones.
        let both = || std::thread::scope(|s| for _ in 0..2 { s.spawn(|| send(asked("GET", &at)).unwrap()); });
        both();
        both();
        assert!(count(&seen) <= 2);
        // The server hangs up without a word, or says that it will, or says more than it should.
        for last in ["", "HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: 2\r\n\r\nhi", "HTTP/1.0 200 OK\r\ncontent-length: 2\r\n\r\nhi", "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi and more", "HTTP/1.1 200 OK\r\n\r\nhi"] {
            let (at, seen) = patient(2, last);
            for _ in 0..6 { assert_eq!(send(asked("GET", &at)).unwrap().body, b"hi") }
            assert_eq!(count(&seen), 3, "{last}");
        }
        // Nobody asks for something twice that is not the same twice.
        let (at, seen) = patient(1, "");
        for _ in 0..3 {
            assert_eq!(send(asked("POST", &at)).unwrap().body, b"hi");
            std::thread::sleep(Duration::from_millis(50)); // until the end of the connection is here
        }
        assert_eq!(count(&seen), 3);
    }

    /// The certificates in `tests/tls` are made by `tests/tls/make.sh`, and are good for nothing else.
    #[test]
    fn trusts_only_good_certificates() {
        use rustls::pki_types::PrivateKeyDer;
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");
        #[allow(deprecated)]
        let server = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from_pem_file(format!("{folder}/server.pem")).unwrap()], PrivateKeyDer::from_pem_file(format!("{folder}/server.key")).unwrap()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = count.clone();
        std::thread::spawn(move || for stream in listener.incoming() {
            seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut stream = StreamOwned::new(rustls::ServerConnection::new(Arc::new(server.clone())).unwrap(), stream.unwrap());
            std::thread::spawn(move || {
                let mut some = [0; 1000];
                while stream.read(&mut some).is_ok_and(|n| n > 0) {
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\nsafe");
                    let _ = stream.flush();
                }
            });
        });
        let own = || config(&format!("{folder}/ca.pem"));
        assert_eq!(send_with(asked("GET", &format!("https://localhost:{port}/")), &own, false).unwrap().body, b"safe");
        for _ in 0..5 { assert_eq!(send_with(asked("GET", &format!("https://localhost:{port}/")), &own, true).unwrap().body, b"safe") }
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 2);
        // The right certificate for another name, and one that nobody knows.
        let other = send_with(asked("GET", &format!("https://127.0.0.1:{port}/")), &own, false).err().unwrap();
        assert!(other.contains("certificate"), "{other}");
        let stranger = send_with(asked("GET", &format!("https://localhost:{port}/")), &|| config(&format!("{folder}/other.pem")), false).err().unwrap();
        assert!(stranger.contains("certificate"), "{stranger}");
    }
}
