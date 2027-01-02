//! HTTP/1.1, and the beginning of a WebSocket, as in RFC 9110 and RFC 9112, the side of the client, with TLS
//! where the address says `https`. A connection stays open for a while after an answer, and the next request to the
//! same place goes over it. All of it waits, so it runs on a thread that no actor needs.

use crate::rt::http::{is_plain, is_token, phrase, readable};
use crate::rt::{bytes, dial, gzip, system, url, websocket};
use rustls::pki_types::{CertificateDer, ServerName, pem::PemObject};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MOST_HEAD: u64 = 256 * 1024;
pub const MOST_BODY: u64 = 100_000_000;
const MOST_STEPS: usize = 10;

pub struct Asked {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
    pub timeout: Duration,
    /// Whether to go where the answer sends us.
    pub follows: bool,
}

pub enum Body {
    Whole(Vec<u8>),
    /// Somebody makes it, and maybe knows how large it will be. That goes through `Going`.
    Pieces(Option<u64>),
}

impl Body {
    /// What there is of it now.
    fn here(&self) -> &[u8] {
        match self { Body::Whole(data) => data, Body::Pieces(_) => b"" }
    }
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
        if rest.split(['/', '?', '#']).next().unwrap().contains('@') { return Err("a name and a password go into the header `authorization`, not into the address".into()) }
        let parts = url::split(s)?;
        let target = parts.query.map_or(parts.path.clone(), |q| format!("{}?{q}", parts.path));
        Ok(Url { secure, host: parts.host, port: parts.port.unwrap_or(if secure { 443 } else { 80 }), target })
    }

    /// Host and port, as in the header `host`. The usual port is left out.
    fn place(&self) -> String {
        url::place(&self.host, (self.port != if self.secure { 443 } else { 80 }).then_some(self.port))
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
        Url::parse(&format!("http{}://{}{}", if self.secure { "s" } else { "" }, self.place(), url::target_of(&self.target, to)))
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
    /// Otherwise it says `WouldBlock` at once.
    waits: bool,
}

fn late() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, dial::LATE)
}

impl Timed {
    fn wait(&mut self, waits: bool) -> io::Result<()> {
        if std::mem::replace(&mut self.waits, waits) == waits { return Ok(()) }
        self.stream.set_nonblocking(!waits)
    }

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
        if !self.waits { return self.stream.read(to) }
        self.stream.set_read_timeout(self.left()?)?;
        in_time(self.stream.read(to))
    }
}

impl Write for Timed {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if !self.waits { return self.stream.write(data) }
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
    if cfg!(feature = "small") { return Err(super::NO_TLS.into()) }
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

/// Why a request failed.
struct Why {
    text: String,
    /// There was no connection, so no server has seen any of it.
    is_unsent: bool,
}

impl<S: Into<String>> From<S> for Why {
    fn from(text: S) -> Why { Why { text: text.into(), is_unsent: false } }
}

fn connect(url: &Url, until: Instant, trust: Trust) -> Result<Line, Why> {
    let stream = dial::connect(&url.host, url.port, until).map_err(|text| Why { text, is_unsent: true })?;
    let _ = stream.set_nodelay(true);
    let stream = Timed { stream, until, waits: true };
    if !url.secure { return Ok(Line::Plain(stream)) }
    let name = ServerName::try_from(url.host.clone()).map_err(|_| format!("`{}` cannot have a certificate", url.host))?;
    let tls = ClientConnection::new(trust()?, name).map_err(|e| e.to_string())?;
    Ok(Line::Secure(Box::new(StreamOwned::new(tls, stream))))
}

/// What is wrong with a request that a program made.
fn mistake(asked: &Asked) -> Option<String> {
    if !is_token(&asked.method) || asked.method == "CONNECT" { return Some(format!("`{}` is no method for a request", asked.method.escape_debug())) }
    asked.headers.iter().find_map(|(name, value)| {
        if !is_token(name) { return Some(format!("`{}` cannot be the name of a header", name.escape_debug())) }
        if ["host", "content-length", "transfer-encoding", "connection", "expect"].iter().any(|n| name.eq_ignore_ascii_case(n)) { return Some(format!("the header `{name}` is set by itself")) }
        (!is_plain(value)).then(|| format!("the header `{name}` has a character that cannot be there: `{}`", value.escape_debug()))
    })
}

/// `hopes` is for a large body: the server says first whether it wants it.
fn head_of(url: &Url, asked: &Asked, hopes: bool) -> String {
    let Asked { method, headers, body, .. } = asked;
    let mut out = format!("{method} {} HTTP/1.1\r\nhost: {}\r\n", url.target, url.place());
    for (name, value) in [("user-agent", "eciton"), ("accept", "*/*")] {
        if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) { out.push_str(&format!("{name}: {value}\r\n")) }
    }
    match body {
        Body::Whole(data) => if !data.is_empty() || matches!(method.as_str(), "POST" | "PUT" | "PATCH") { out.push_str(&format!("content-length: {}\r\n", data.len())) },
        Body::Pieces(Some(size)) => out.push_str(&format!("content-length: {size}\r\n")),
        Body::Pieces(None) => out.push_str("transfer-encoding: chunked\r\n"),
    }
    if hopes { out.push_str("expect: 100-continue\r\n") }
    if unpacks(asked) { out.push_str("accept-encoding: gzip\r\n") }
    for (name, value) in headers { out.push_str(&format!("{name}: {value}\r\n")) }
    out + "\r\n"
}

/// Whether an answer may be packed, and nobody has to know. Who asks for that, or for a part of
/// something, gets what the server says.
fn unpacks(asked: &Asked) -> bool {
    asked.method != "HEAD" && !asked.headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("accept-encoding") || n.eq_ignore_ascii_case("range"))
}

fn told(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::UnexpectedEof => "the connection ended in the middle of the answer".into(),
        io::ErrorKind::TimedOut => dial::LATE.into(),
        io::ErrorKind::InvalidData => e.to_string(),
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
    /// Before the answer there can be others that only say that it will come.
    fn is_early(&self) -> bool {
        matches!(self.status, 100 | 102..200)
    }

    /// What a header says, which can have several parts and stand there several times.
    fn all(&self, name: &str) -> Vec<String> {
        self.headers.iter().filter(|(n, _)| n == name).flat_map(|(_, v)| v.split(',')).map(|v| v.trim().to_ascii_lowercase()).collect()
    }
}

fn read_head(from: &mut impl BufRead) -> Result<Head, String> {
    let mut left = MOST_HEAD;
    loop {
        let head = next_head(from, &mut left)?;
        if !head.is_early() { return Ok(head) }
    }
}

fn next_head(from: &mut impl BufRead, left: &mut u64) -> Result<Head, String> {
    let first = readable(&line(from, left)?);
    let status = first.strip_prefix("HTTP/1.").and_then(|r| r.get(1..)?.strip_prefix(' ')?.get(..3)?.parse::<u16>().ok()).filter(|s| (100..=999).contains(s));
    let status = status.ok_or("the answer is no HTTP")?;
    let mut headers: Vec<(String, String)> = vec![];
    loop {
        let line = readable(&line(from, left)?);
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
    let mut head = Head { status: status as i64, headers, stays: false };
    head.stays = !first.starts_with("HTTP/1.0") && !head.all("connection").iter().any(|c| c == "close");
    Ok(head)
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
    /// If the body is packed.
    packed: Option<Box<gzip::Unpacker>>,
    /// For each piece, if they are read one by one.
    patience: Duration,
}

/// So much is given at once, if it is there.
const PIECE: usize = 256 * 1024;
/// So long more is added to a piece. A server that never stops would else keep the first one back.
const GATHERING: Duration = Duration::from_millis(10);
/// And so long anybody waits for the rest of an answer that only leads somewhere else.
const SOON: Duration = Duration::from_millis(250);

impl Coming {
    fn new(url: &Url, asked: &Asked, line: BufReader<Line>, head: Head) -> Result<Coming, String> {
        let rest = Rest::of(&asked.method, &head)?;
        let is_packed = unpacks(asked) && rest != Rest::Bytes(0) && head.all("content-encoding") == ["gzip"];
        let mut page = Page { status: head.status, headers: head.headers, body: vec![], url: url.shown() };
        // They are about what nobody sees.
        if is_packed { page.headers.retain(|(n, _)| n != "content-encoding" && n != "content-length") }
        let packed = is_packed.then(|| Box::new(gzip::Unpacker::new()));
        Ok(Coming { page, rest, line: Some(line), stays: head.stays, at: url.clone(), packed, patience: asked.timeout })
    }

    fn all(mut self) -> Result<Page, String> {
        if self.packed.is_some() {
            let mut body = vec![];
            while let Some(piece) = self.piece()? {
                if body.len() + piece.len() > MOST_BODY as usize { return Err(too_much()) }
                body.extend(piece);
            }
            self.page.body = body;
        } else if let Some(line) = &mut self.line { self.page.body = self.rest.all(line)? }
        self.end();
        Ok(self.page)
    }

    fn end(&mut self) {
        let Some(line) = self.line.take() else { return };
        // It is empty if the size was known. Otherwise nobody knows whether more would come.
        if self.stays && self.rest == Rest::Bytes(0) && line.buffer().is_empty() { keep(self.at.clone(), line) }
    }

    /// Nobody wants this answer. Its connection can be used again if the rest of it is small and comes soon.
    fn skip(mut self) {
        let Some(line) = self.line.as_mut().filter(|_| self.stays && self.rest != Rest::All) else { return };
        let timed = line.get_mut().timed();
        timed.until = timed.until.min(Instant::now() + SOON);
        let mut seen = vec![];
        while seen.len() < PIECE && self.rest.next(line, &mut seen) == Ok(true) {}
        self.end();
    }

    /// The next piece of the body: what is there, but at least something. None is the end.
    pub fn next(&mut self) -> Result<Option<Vec<u8>>, String> {
        if let Some(line) = &mut self.line { line.get_mut().timed().until = Instant::now() + self.patience }
        self.piece()
    }

    fn piece(&mut self) -> Result<Option<Vec<u8>>, String> {
        loop {
            // A small piece can become a very large one, so it comes out in several.
            if let Some(packed) = &mut self.packed {
                let more = packed.next(PIECE)?;
                if !more.is_empty() { return Ok(Some(more)) }
            }
            let came = self.piece_as_it_is()?;
            let Some(packed) = &mut self.packed else { return Ok(came) };
            match came {
                Some(came) => packed.add(&came),
                // Some say it also about a body with nothing in it.
                None if packed.is_done() || packed.is_new() => return Ok(None),
                None => return Err(gzip::SHORT.into()),
            }
        }
    }

    fn piece_as_it_is(&mut self) -> Result<Option<Vec<u8>>, String> {
        let Some(line) = &mut self.line else { return Ok(None) };
        let start = Instant::now();
        let mut out = vec![];
        loop {
            if !self.rest.next(line, &mut out)? {
                self.end();
                return Ok(Some(out).filter(|o| !o.is_empty()));
            }
            // The end of a line belongs to the piece before it, and nothing may follow for long.
            let is_used_up = matches!(line.buffer(), b"" | b"\r" | b"\r\n");
            if out.len() >= PIECE || start.elapsed() > GATHERING || is_used_up && !line.get_mut().has_more() { return Ok(Some(out)) }
        }
    }
}

/// The head of an answer, and what gives its body piece by piece.
pub type Opened = (Page, Option<Coming>);

impl Coming {
    /// An answer about something that went wrong is read to its end, as nobody goes through that.
    fn opened(self) -> Result<Opened, String> {
        if !(200..300).contains(&self.page.status) { return Ok((self.all()?, None)) }
        let page = Page { status: self.page.status, headers: self.page.headers.clone(), body: vec![], url: self.page.url.clone() };
        Ok((page, Some(self)))
    }
}

// Programs ask with `http.is_unreachable` whether a request can be sent again, so this text is only made here.
const UNSENT: &str = "cannot connect to ";

pub fn is_unreachable(error: &str) -> bool { error.starts_with(UNSENT) }

fn failed(start: &str, why: Why) -> String {
    format!("{}{start}: {}", if why.is_unsent { UNSENT } else { "cannot fetch " }, why.text)
}

/// Sends a request, and gives the head of the answer. Its body comes piece by piece, unless it is
/// about something that went wrong.
pub fn open_answer(asked: Asked) -> Result<Opened, String> {
    let start = asked.url.clone();
    Way::new(asked).and_then(|way| Ok(way.go(&trusted, true)?.opened()?)).map_err(|why| failed(&start, why))
}

type Trust<'a> = &'a dyn Fn() -> Result<Arc<ClientConfig>, String>;

/// Asks over a connection from before or a new one. Without `keeps` it is always a new one.
fn reach(url: &Url, asked: &Asked, until: Instant, trust: Trust, keeps: bool) -> Result<Coming, Why> {
    let head = head_of(url, asked, false);
    let coming = |line, head: Head| Coming::new(url, asked, line, Head { stays: head.stays && keeps, ..head }).map_err(Why::from);
    if keeps && let Some(mut line) = kept(url, &asked.method, until) {
        match ask(&mut line, &head, asked.body.here()) {
            Ok(head) => return coming(line, head),
            // The server closed it at the same moment.
            Err((true, _)) if can_repeat(&asked.method) => {}
            Err((_, why)) => return Err(why.into()),
        }
    }
    let mut line = BufReader::with_capacity(16 * 1024, connect(url, until, trust)?);
    let head = ask(&mut line, &head, asked.body.here()).map_err(|e| e.1)?;
    coming(line, head)
}

/// Sends a request, and gives what came back. A status like 404 is an answer too.
pub fn send(asked: Asked) -> Result<Page, String> {
    send_with(asked, &trusted, true)
}

fn send_with(asked: Asked, trust: Trust, keeps: bool) -> Result<Page, String> {
    let start = asked.url.clone();
    Way::new(asked).and_then(|way| Ok(way.go(trust, keeps)?.all()?)).map_err(|why| failed(&start, why))
}

/// Whether a header can go to another server than the one that it was written for. A secret can have any name,
/// like `x-api-key`, so only those go along that say what is asked for, and in what form.
fn is_for_all(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["accept", "content-", "if-"].iter().any(|s| name.starts_with(s)) || ["user-agent", "range", "cache-control", "traceparent", "tracestate"].contains(&&*name)
}

/// A request, and where it goes next.
struct Way {
    asked: Asked,
    url: Url,
    steps: usize,
}

impl Way {
    fn new(asked: Asked) -> Result<Way, Why> {
        if let Some(why) = mistake(&asked) { return Err(why.into()) }
        Ok(Way { url: Url::parse(&asked.url)?, asked, steps: 0 })
    }

    /// The server that led here has seen the request.
    fn failed(&self, why: Why) -> Why {
        Why { is_unsent: why.is_unsent && self.steps == 0, ..why }
    }

    /// The first answer that leads nowhere else.
    fn go(mut self, trust: Trust, keeps: bool) -> Result<Coming, Why> {
        let until = Instant::now() + self.asked.timeout;
        loop {
            let coming = reach(&self.url, &self.asked, until, trust, keeps).map_err(|why| self.failed(why))?;
            if let Some(last) = self.follow(coming)? { return Ok(last) }
        }
    }

    /// Goes where an answer leads. If that is nowhere, it is given back.
    fn follow(&mut self, coming: Coming) -> Result<Option<Coming>, String> {
        let status = coming.page.status;
        let to = coming.page.headers.iter().find(|(n, _)| n == "location").filter(|_| self.asked.follows && matches!(status, 301 | 302 | 303 | 307 | 308));
        let Some((_, to)) = to else { return Ok(Some(coming)) };
        self.steps += 1;
        if self.steps > MOST_STEPS { return Err(format!("it was sent on more than {MOST_STEPS} times")) }
        let next = self.url.join(to).map_err(|e| format!("it leads to `{}`, and {e}", to.escape_debug()))?;
        coming.skip();
        let asked = &mut self.asked;
        // After a form was sent, the next page is only looked at.
        if (status == 303 && asked.method != "HEAD") || (matches!(status, 301 | 302) && asked.method == "POST") {
            asked.method = "GET".into();
            asked.body = Body::Whole(vec![]);
            asked.headers.retain(|(n, _)| !n.to_ascii_lowercase().starts_with("content-"));
        }
        if !self.url.is_same_place(&next) { asked.headers.retain(|(n, _)| is_for_all(n)) }
        self.url = next;
        Ok(None)
    }
}

/// From this size on, the server says first whether it wants a body.
const LARGE: u64 = 1_000_000;
/// Not every server knows that question. After so long without a word the body goes out.
const HOPING: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 1 }); // a busy computer is slow to answer in the tests

/// A request whose body goes out while somebody makes it. What the system takes at once needs no waiting,
/// and only the rest of it a thread.
pub struct Going {
    way: Way,
    line: BufReader<Line>,
    /// What still has to go out, and how much of that did.
    out: Vec<u8>,
    done: usize,
    sent: u64,
    stage: Stage,
    /// The answer, if it came before the end of the body.
    head: Option<Head>,
}

#[derive(PartialEq)]
enum Stage {
    /// More of the body has to come.
    Open,
    /// All of it is there.
    Complete,
    /// The server does not want the rest, and said so in its answer.
    Refused,
    Failed(String),
}

/// What comes after the body.
pub enum Next {
    /// The same body has to go somewhere else.
    Again(Box<Going>),
    Answer(Opened),
}

impl Going {
    /// Connects and says what is coming.
    pub fn begin(asked: Asked) -> Result<Going, String> {
        Going::begin_with(asked, &trusted)
    }

    fn begin_with(asked: Asked, trust: Trust) -> Result<Going, String> {
        let start = asked.url.clone();
        let is_body = !matches!(asked.method.as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE");
        let way = if is_body { Way::new(asked) } else { Err(format!("a body in pieces needs a method like `PUT` or `POST`, and this is `{}`", asked.method.escape_debug()).into()) };
        way.and_then(|way| Going::set_out(way, trust)).map_err(|why| failed(&start, why))
    }

    fn size(&self) -> Option<u64> {
        match self.way.asked.body { Body::Pieces(size) => size, Body::Whole(_) => None }
    }

    fn set_out(way: Way, trust: Trust) -> Result<Going, Why> {
        let until = Instant::now() + way.asked.timeout;
        let hopes = !matches!(way.asked.body, Body::Pieces(Some(size)) if size < LARGE);
        // Nobody can make the pieces again if the server hangs up meanwhile, so this is like a `POST`.
        let line = kept(&way.url, "POST", until);
        let is_kept = line.is_some();
        let on = |line: BufReader<Line>, way: Way| Going { way, line, out: vec![], done: 0, sent: 0, stage: Stage::Open, head: None };
        let new = |way: &Way| Ok::<_, Why>(BufReader::with_capacity(16 * 1024, connect(&way.url, until, trust).map_err(|why| way.failed(why))?));
        let mut going = on(match line { Some(line) => line, None => new(&way)? }, way);
        match going.greet(hopes) {
            // The server closed it at the same moment.
            Err(_) if is_kept && can_repeat(&going.way.asked.method) => {
                going = on(new(&going.way)?, going.way);
                going.greet(hopes)?;
            }
            greeted => greeted?,
        }
        if going.head.as_ref().is_some_and(|h| h.status == 417) {
            // It knows the question and does not like it.
            going = on(new(&going.way)?, going.way);
            going.greet(false)?;
        }
        Ok(going)
    }

    /// Sends the head. If it `hopes`, then the server has a moment to say that it does not want the body.
    fn greet(&mut self, hopes: bool) -> Result<(), String> {
        let head = head_of(&self.way.url, &self.way.asked, hopes);
        let to = self.line.get_mut();
        to.write_all(head.as_bytes()).and_then(|()| to.flush()).map_err(told)?;
        if !hopes { return Ok(()) }
        let until = to.timed().until;
        let soon = until.min(Instant::now() + HOPING);
        loop {
            if self.hears()? {
                if self.hear(until)? { return Ok(()) }
                if self.head.is_some() {
                    self.stage = Stage::Refused;
                    return Ok(());
                }
            } else if !self.wait(false, soon) { return Ok(()) }
        }
    }

    /// Whether the body is still wanted.
    pub fn is_open(&self) -> bool {
        self.stage == Stage::Open
    }

    /// Adds a piece. Without one it only looks whether the server has something to say. False means that
    /// this takes longer, and `go_on` has to follow, on a thread that can wait.
    pub fn add(&mut self, piece: &[u8]) -> bool {
        if !self.is_open() { return true }
        if !piece.is_empty() {
            self.sent += piece.len() as u64;
            if let Some(size) = self.size().filter(|s| *s < self.sent) {
                self.stage = Stage::Failed(format!("the body has more than the {size} bytes that it should have"));
                return true;
            }
            (self.out, self.done) = (vec![], 0);
            if self.size().is_some() { self.out.extend(piece) } else {
                self.out.reserve(piece.len() + 20);
                self.out.extend(format!("{:x}\r\n", piece.len()).bytes());
                self.out.extend(piece);
                self.out.extend(b"\r\n");
            }
        }
        self.push(None)
    }

    /// Sends what did not go out at once.
    pub fn go_on(&mut self) {
        self.push(Some(Instant::now() + self.way.asked.timeout));
    }

    /// The body has its end, and the server may go on.
    pub fn end(&mut self) {
        if !self.is_open() { return }
        if let Some(size) = self.size().filter(|s| *s != self.sent) {
            self.stage = Stage::Failed(format!("the body has only {} of its {size} bytes", self.sent));
            return;
        }
        if self.size().is_none() { (self.out, self.done) = (b"0\r\n\r\n".to_vec(), 0) }
        self.go_on();
        if self.is_open() { self.stage = Stage::Complete }
    }

    fn push(&mut self, until: Option<Instant>) -> bool {
        self.try_push(until).unwrap_or_else(|why| {
            self.stage = Stage::Failed(why);
            true
        })
    }

    fn try_push(&mut self, mut until: Option<Instant>) -> Result<bool, String> {
        let mut start = self.done;
        loop {
            // Whoever does not want the body may answer before all of it is there.
            if self.head.is_none() && self.hears()? {
                let Some(until) = until else { return Ok(false) };
                self.hear(until)?;
                if self.is_refused() { return Ok(true) }
                continue;
            }
            match self.write() {
                Ok(()) => return Ok(true),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    let Some(until) = &mut until else { return Ok(false) };
                    // The time is for so much of it, as a piece can have any size.
                    if self.done >= start + PIECE { (start, *until) = (self.done, Instant::now() + self.way.asked.timeout) }
                    if !self.wait(true, *until) { return Err(late().to_string()) }
                }
                Err(e) => {
                    // It hung up, and maybe said why before.
                    if self.head.is_none() && self.hears().unwrap_or(false) { self.hear(Instant::now() + self.way.asked.timeout)?; }
                    if self.head.is_some() {
                        self.stage = Stage::Refused;
                        return Ok(true);
                    }
                    return Err(told(e));
                }
            }
        }
    }

    /// An answer like 200 can begin while the body is still on its way, and any other means that the rest
    /// is for nobody.
    fn is_refused(&mut self) -> bool {
        let is_refused = self.head.as_ref().is_some_and(|h| h.status >= 300);
        if is_refused { self.stage = Stage::Refused }
        is_refused
    }

    /// Writes as much as the system takes at once.
    fn write(&mut self) -> io::Result<()> {
        let to = self.line.get_mut();
        to.timed().wait(false)?;
        while self.done < self.out.len() {
            self.done += match to.write(&self.out[self.done..])? { 0 => return Err(io::ErrorKind::WouldBlock.into()), n => n };
        }
        to.flush()
    }

    /// Whether the server says something now. What belongs to TLS alone does not count.
    fn hears(&mut self) -> Result<bool, String> {
        self.line.get_mut().timed().wait(false).map_err(told)?;
        match self.line.fill_buf() {
            Ok([]) => Err("the server hung up before it had the whole body".into()),
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(e) => Err(told(e)),
        }
    }

    /// Reads one head. True if the server wants the body to come.
    fn hear(&mut self, until: Instant) -> Result<bool, String> {
        self.listen(until)?;
        let head = next_head(&mut self.line, &mut MOST_HEAD.clone())?;
        let goes_on = head.status == 100;
        if !head.is_early() { self.head = Some(head) }
        Ok(goes_on)
    }

    fn listen(&mut self, until: Instant) -> Result<(), String> {
        let timed = self.line.get_mut().timed();
        timed.until = until;
        timed.wait(true).map_err(told)
    }

    /// Waits until something can be read, or written if it `writes`. False if nothing happens in time.
    fn wait(&mut self, writes: bool, until: Instant) -> bool {
        // An answer that is there already can wait until the body is complete.
        let events = if writes { libc::POLLOUT } else { 0 } | if self.head.is_none() { libc::POLLIN } else { 0 };
        let mut one = libc::pollfd { fd: self.line.get_mut().timed().stream.as_raw_fd(), events, revents: 0 };
        let left = until.saturating_duration_since(Instant::now());
        // A little more than that, as it only knows whole milliseconds.
        !left.is_zero() && unsafe { libc::poll(&mut one, 1, left.as_millis().min(1 << 30) as i32 + 1) } != 0
    }

    /// What comes of it. `is_whole` reads all of the answer.
    pub fn finish(self, is_whole: bool) -> Result<Next, String> {
        self.finish_with(is_whole, &trusted)
    }

    fn finish_with(mut self, is_whole: bool, trust: Trust) -> Result<Next, String> {
        let start = self.way.asked.url.clone();
        self.end();
        let next = move || {
            if let Stage::Failed(why) = self.stage { return Err(Why::from(why)) }
            self.listen(Instant::now() + self.way.asked.timeout)?;
            let mut head = match self.head.take() { Some(head) => head, None => read_head(&mut self.line)? };
            head.stays &= self.stage == Stage::Complete;
            let coming = Coming::new(&self.way.url, &self.way.asked, self.line, head)?;
            let coming = match self.way.follow(coming)? {
                Some(coming) => coming,
                None if matches!(self.way.asked.body, Body::Pieces(_)) => return Ok(Next::Again(Box::new(Going::set_out(self.way, trust)?))),
                None => self.way.go(trust, true)?,
            };
            Ok(Next::Answer(if is_whole { (coming.all()?, None) } else { coming.opened()? }))
        };
        next().map_err(|why| failed(&start, why))
    }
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
    let failed = |why: String| format!("cannot open a WebSocket at {}: {why}", asked.url);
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
    let mut line = BufReader::new(connect(&url, Instant::now() + asked.timeout, trust).map_err(|why| if why.is_unsent { self::failed(&asked.url, why) } else { failed(why.text) })?);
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

/// The first line is an address and what a page there leads to, or it is an answer.
#[cfg(feature = "fuzz")]
pub fn fuzz(data: &[u8]) {
    let Some((how, data)) = data.split_first() else { return };
    let text = readable(data);
    if let Some((from, to)) = text.split_once('\n') && let Ok(url) = Url::parse(from) {
        assert_eq!(Url::parse(&url.shown()).as_ref(), Ok(&url));
        if let Ok(next) = url.join(to) { assert!(!next.target.contains([' ', '\r', '\n'])) }
    }
    let base = Url::parse("http://a.b/c/d").unwrap();
    let read = |room: usize| {
        let mut from = BufReader::with_capacity(room, data);
        let head = read_head(&mut from)?;
        if let Some((_, to)) = head.headers.iter().find(|h| h.0 == "location") { base.join(to).ok(); }
        let body = Rest::of("GET", &head)?.all(&mut from)?;
        Ok::<_, String>((head.status, head.headers, head.stays, body))
    };
    assert_eq!(read(8192), read(1 + *how as usize));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn asked(method: &str, url: &str) -> Asked {
        Asked { method: method.into(), url: url.into(), headers: vec![], body: Body::Whole(vec![]), timeout: Duration::from_secs(5), follows: true }
    }

    /// The real errors, also for addresses that try to look like others.
    #[test]
    fn tells_errors_apart() {
        let closed = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); format!("http://{}/", l.local_addr().unwrap()) };
        let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
        let silent = format!("http://{}/", quiet.local_addr().unwrap());
        let soon = |method: &str, url: &str| Asked { timeout: Duration::from_millis(100), ..asked(method, url) };
        let kinds = |why: &str| (dial::is_late(why), is_unreachable(why));
        for url in [&closed, "http://nowhere.invalid/"] {
            let why = send(asked("POST", url)).err().unwrap();
            assert_eq!(kinds(&why), (false, true), "{why}");
            let why = Going::begin(Asked { body: Body::Pieces(None), ..asked("POST", url) }).err().unwrap();
            assert_eq!(kinds(&why), (false, true), "{why}");
            let why = open(asked("GET", url)).err().unwrap();
            assert_eq!(kinds(&why), (false, true), "{why}");
        }
        // It is connected, and has sent something.
        let why = send(soon("POST", &silent)).err().unwrap();
        assert_eq!(kinds(&why), (true, false), "{why}");
        let why = open(soon("GET", &silent)).err().unwrap();
        assert_eq!(kinds(&why), (true, false), "{why}");
        // No time at all to connect, or to find the name.
        let why = failed(&silent, connect(&Url::parse(&silent).unwrap(), Instant::now(), &trusted).err().unwrap());
        assert_eq!(kinds(&why), (true, true), "{why}");
        let why = failed(&silent, connect(&Url::parse("http://nowhere.invalid").unwrap(), Instant::now(), &trusted).err().unwrap());
        // Whoever knows all names can also answer at once.
        assert!(is_unreachable(&why) && (dial::is_late(&why) || why.ends_with("there is no such host")), "{why}");
        assert_eq!(kinds(&failed("a", told(io::Error::from_raw_os_error(libc::ETIMEDOUT)).into())), (true, false));
        // The first server has seen the request.
        let (at, run) = server(vec![format!("HTTP/1.1 307 Go\r\nlocation: {closed}\r\ncontent-length: 0\r\n\r\n")]);
        let why = send(asked("POST", &at)).err().unwrap();
        assert_eq!(kinds(&why), (false, false), "{why}");
        run.join().unwrap();
        for url in ["cannot connect to a: it took too long", "http://: it took too long", "ftp://a/: it took too long"] {
            for why in [send(asked("GET", url)).err().unwrap(), open(asked("GET", url)).err().unwrap()] { assert_eq!(kinds(&why), (false, false), "{why}") }
        }
        let why = send(asked("it took too long", &silent)).err().unwrap();
        assert_eq!(kinds(&why), (false, false), "{why}");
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
        form.headers = vec![("Authorization".into(), "secret".into()), ("content-type".into(), "text/plain".into()), ("x-api-key".into(), "secret too".into()), ("accept".into(), "a/b".into())];
        form.body = Body::Whole(b"n=1".to_vec());
        let page = send(form).unwrap();
        assert_eq!((page.status, &page.body[..], page.url), (200, &b"here"[..], format!("{other}/d")));
        let sent = run.join().unwrap();
        let host = at.strip_prefix("http://").unwrap();
        assert_eq!(sent[0], format!("POST /a HTTP/1.1\r\nhost: {host}\r\nuser-agent: eciton\r\ncontent-length: 3\r\naccept-encoding: gzip\r\nAuthorization: secret\r\ncontent-type: text/plain\r\nx-api-key: secret too\r\naccept: a/b\r\n\r\nn=1"));
        assert!(sent[1].starts_with("GET /b?c HTTP/1.1\r\n") && sent[1].contains(": secret\r\n") && sent[1].contains("secret too") && !sent[1].contains("content-"));
        let last = &there.join().unwrap()[0];
        assert!(last.starts_with("GET /d HTTP/1.1\r\n") && last.contains("accept: a/b") && !last.contains("secret"));
        let (at, _run) = server(vec!["HTTP/1.1 302 Found\r\nlocation: /b\r\n\r\n".into()]);
        assert_eq!(send(Asked { follows: false, ..asked("GET", &at) }).unwrap().status, 302);
    }

    #[test]
    fn says_what_is_wrong() {
        let closed = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); format!("http://{}/", l.local_addr().unwrap()) };
        assert_eq!(send(asked("GET", &closed)).err().unwrap(), format!("cannot connect to {closed}: connection refused"));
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
        for method in ["GET", "POST", "GET", "PUT"] { assert_eq!(send(Asked { body: Body::Whole(b"some".to_vec()), ..asked(method, &at) }).unwrap().body, b"hi") }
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

    /// Does something with every connection, and gets its number.
    fn each<F: Fn(usize, TcpStream) + Send + Sync + 'static>(f: F) -> (String, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let f = Arc::new(f);
        std::thread::spawn(move || for (i, stream) in listener.incoming().enumerate() {
            let f = f.clone();
            std::thread::spawn(move || f(i, stream.unwrap()));
        });
        (format!("http://127.0.0.1:{port}/"), port)
    }

    fn head(from: &mut impl BufRead) -> String {
        let mut all = String::new();
        while !all.ends_with("\r\n\r\n") { if from.read_line(&mut all).unwrap_or(0) == 0 { return all } }
        all
    }

    /// Everything in chunks, as it stands there.
    fn chunks(from: &mut impl BufRead) -> String {
        let mut all = String::new();
        while !all.ends_with("\r\n0\r\n\r\n") { assert!(from.read_line(&mut all).unwrap() > 0) }
        all
    }

    fn put(url: &str, size: Option<u64>) -> Asked {
        Asked { body: Body::Pieces(size), timeout: Duration::from_secs(30), ..asked("PUT", url) }
    }

    fn add(going: &mut Going, piece: &[u8]) {
        if !going.add(piece) { going.go_on() }
    }

    fn page(going: Going) -> Result<(i64, String), String> {
        match going.finish(true)? {
            Next::Answer((page, _)) => Ok((page.status, String::from_utf8(page.body).unwrap())),
            Next::Again(_) => Err("again".into()),
        }
    }

    const OK: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
    const MB: usize = 1_000_000;

    #[test]
    fn sends_a_body_in_pieces() {
        // Everything over one connection. The server says what it got.
        let (at, _) = each(|i, stream| {
            let mut from = BufReader::new(stream);
            loop {
                let head = head(&mut from);
                if head.is_empty() { return }
                if head.contains("expect: 100-continue\r\n") { from.get_mut().write_all(b"HTTP/1.1 103 Soon\r\nx: y\r\n\r\nHTTP/1.1 100 Continue\r\n\r\n").unwrap() }
                let body = match head.lines().find_map(|l| l.strip_prefix("content-length: ")) {
                    Some(size) => {
                        let mut body = vec![0; size.parse().unwrap()];
                        from.read_exact(&mut body).unwrap();
                        format!("{} known", body.len())
                    }
                    None => chunks(&mut from).replace("\r\n", "|"),
                };
                let body = format!("{i} {body}");
                write!(from.get_mut(), "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        let mut going = Going::begin(put(&at, None)).unwrap();
        for piece in ["one", "", "and two more"] { add(&mut going, piece.as_bytes()) }
        assert_eq!(page(going), Ok((200, "0 3|one|c|and two more|0||".into())));
        let mut going = Going::begin(put(&at, Some(5))).unwrap();
        for piece in ["a", "bcde"] { add(&mut going, piece.as_bytes()) }
        assert_eq!(page(going), Ok((200, "0 5 known".into())));
        // Far more than the system takes at once.
        let mut going = Going::begin(put(&at, Some(20 * MB as u64))).unwrap();
        for _ in 0..2 { add(&mut going, &vec![b'x'; 10 * MB]) }
        assert_eq!(page(going), Ok((200, "0 20000000 known".into())));
        assert_eq!(page(Going::begin(put(&at, Some(0))).unwrap()), Ok((200, "0 0 known".into())));
        // Then the connection cannot be used any more.
        for (size, why) in [(1, "the body has more than the 1 bytes that it should have"), (3, "the body has only 2 of its 3 bytes")] {
            let mut going = Going::begin(put(&at, Some(size))).unwrap();
            add(&mut going, b"hi");
            assert_eq!(page(going), Err(format!("cannot fetch {at}: {why}")));
        }
        assert_eq!(page(Going::begin(put(&at, Some(0))).unwrap()), Ok((200, "2 0 known".into())));
    }

    #[test]
    fn does_not_wait_for_what_leads_elsewhere() {
        // Nobody says where the first one ends, the next one is too large, and the last one stops in the middle.
        for start in ["\r\n", "content-length: 99999999999\r\n\r\n", "transfer-encoding: chunked\r\n\r\n5\r\nhi"] {
            let (at, _) = each(move |i, mut stream| {
                let what = head(&mut BufReader::new(&stream));
                if what.starts_with("GET /there") { return stream.write_all(OK).unwrap() }
                assert_eq!(i, 0);
                write!(stream, "HTTP/1.1 302 There\r\nlocation: /there\r\n{start}").unwrap();
                let _ = stream.read(&mut [0]); // until the other side hangs up
            });
            let got = send(Asked { timeout: Duration::from_secs(60), ..asked("GET", &at) }).unwrap();
            assert_eq!((got.status, &got.body[..]), (200, &b"ok"[..]));
        }
    }

    #[test]
    fn asks_whether_a_large_body_is_wanted() {
        // One that does not know the question, and one that does not like it.
        let (at, _) = each(|_, stream| {
            let mut from = BufReader::new(stream);
            assert!(head(&mut from).contains("\r\nexpect: 100-continue\r\n"));
            chunks(&mut from);
            from.get_mut().write_all(OK).unwrap();
        });
        let mut going = Going::begin(put(&at, None)).unwrap();
        add(&mut going, b"hello");
        assert_eq!(page(going), Ok((200, "ok".into())));
        let (at, _) = each(|_, stream| {
            let mut from = BufReader::new(stream);
            if head(&mut from).contains("expect") { return from.get_mut().write_all(b"HTTP/1.1 417 No\r\ncontent-length: 0\r\n\r\n").unwrap() }
            chunks(&mut from);
            from.get_mut().write_all(OK).unwrap();
        });
        let mut going = Going::begin(put(&at, None)).unwrap();
        assert!(going.is_open());
        add(&mut going, b"hello");
        assert_eq!(page(going), Ok((200, "ok".into())));
        // It leads to the last one, which gets the whole body.
        let (first, _) = each(move |_, stream| {
            head(&mut BufReader::new(&stream));
            write!(&stream, "HTTP/1.1 307 There\r\nlocation: {at}\r\ncontent-length: 0\r\n\r\n").unwrap();
        });
        let going = Going::begin(put(&first, None)).unwrap();
        assert!(!going.is_open());
        let Ok(Next::Again(mut going)) = going.finish(true) else { panic!("it leads somewhere") };
        add(&mut going, b"hello");
        assert_eq!(page(*going), Ok((200, "ok".into())));
    }

    #[test]
    fn asks_again_after_a_connection_that_is_gone() {
        // The first connection ends when it is used again. The next one does not like the question.
        let (at, _) = each(|i, stream| {
            let mut from = BufReader::new(stream);
            let head = head(&mut from);
            match i {
                0 => {
                    from.get_mut().write_all(OK).unwrap();
                    from.read_line(&mut String::new()).unwrap();
                }
                1 => {
                    assert!(head.contains("expect"));
                    from.get_mut().write_all(b"HTTP/1.1 417 No\r\ncontent-length: 0\r\n\r\n").unwrap();
                }
                _ => {
                    chunks(&mut from);
                    from.get_mut().write_all(OK).unwrap();
                }
            }
        });
        assert_eq!(send(asked("GET", &at)).unwrap().status, 200);
        let mut going = Going::begin(put(&at, None)).unwrap();
        assert!(going.is_open());
        add(&mut going, b"hello");
        assert_eq!(page(going), Ok((200, "ok".into())));
    }

    #[test]
    fn hears_an_answer_before_the_end() {
        let small = |at: &str| Going::begin(put(at, Some(MB as u64 - 1))).unwrap();
        // Until the server has had enough, or `most` pieces are out.
        let fill = |going: &mut Going, most: usize| for _ in 0..most { if going.is_open() { add(going, b"some more") } };
        for (answer, status) in [("HTTP/1.1 413 No\r\ncontent-length: 4\r\n\r\nstop", 413), ("HTTP/1.1 401 Who\r\n\r\nstop", 401)] {
            let (at, _) = each(move |_, mut stream| {
                let _ = stream.read(&mut [0; 10]);
                stream.write_all(answer.as_bytes()).unwrap();
                let _ = stream.shutdown(std::net::Shutdown::Write);
                let _ = io::copy(&mut stream, &mut io::sink());
            });
            let mut going = small(&at);
            while going.is_open() {
                fill(&mut going, 1);
                std::thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(page(going), Ok((status, "stop".into())));
        }
        // With a 200 it still wants the rest, and the connection stays.
        let (at, _) = each(|i, stream| {
            let mut from = BufReader::new(stream);
            for _ in 0..2 {
                head(&mut from);
                from.get_mut().write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 1\r\n\r\n").unwrap();
                from.read_exact(&mut vec![0; MB - 1]).unwrap();
                write!(from.get_mut(), "{i}").unwrap();
            }
        });
        for _ in 0..2 {
            let mut going = small(&at);
            while going.head.is_none() {
                assert!(going.add(b"") || { going.go_on(); true });
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(going.is_open());
            add(&mut going, &[0; MB - 1]);
            assert_eq!(page(going), Ok((200, "0".into())));
        }
        // It hangs up, or never reads.
        let (at, _) = each(|_, stream| { head(&mut BufReader::new(stream)); });
        let mut going = small(&at);
        while going.is_open() {
            add(&mut going, b"");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(page(going), Err(format!("cannot fetch {at}: the server hung up before it had the whole body")));
        let quiet = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}/", quiet.local_addr().unwrap());
        let mut going = Going::begin(put(&at, Some(MB as u64 * 1000))).unwrap();
        going.way.asked.timeout = Duration::from_millis(100);
        while going.is_open() { add(&mut going, &vec![0; MB]) }
        assert_eq!(page(going), Err(format!("cannot fetch {at}: it took too long")));
        assert!(Going::begin(put("http://a b", None)).is_err() && Going::begin(Asked { method: "GET".into(), ..put(&at, None) }).is_err());
    }

    /// The certificates in `tests/tls` are made by `tests/tls/make.sh`, and are good for nothing else.
    const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/tls");

    fn secrets_of_server() -> rustls::ServerConfig {
        use rustls::pki_types::PrivateKeyDer;
        #[allow(deprecated)]
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from_pem_file(format!("{FOLDER}/server.pem")).unwrap()], PrivateKeyDer::from_pem_file(format!("{FOLDER}/server.key")).unwrap()).unwrap()
    }

    #[test]
    fn sends_pieces_in_secret() {
        let secrets = Arc::new(secrets_of_server());
        let (_, port) = each(move |i, stream| {
            let mut from = BufReader::new(StreamOwned::new(rustls::ServerConnection::new(secrets.clone()).unwrap(), stream));
            loop {
                if head(&mut from).is_empty() { return }
                from.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
                let mut body = vec![0; 20 * MB];
                from.read_exact(&mut body).unwrap();
                assert!(body.iter().enumerate().all(|(i, b)| *b == (i % 251) as u8));
                write!(from.get_mut(), "HTTP/1.1 200 OK\r\ncontent-length: 1\r\n\r\n{i}").unwrap();
                from.get_mut().flush().unwrap();
            }
        });
        let own = || config(&format!("{FOLDER}/ca.pem"));
        let body: Vec<u8> = (0..20 * MB).map(|i| (i % 251) as u8).collect();
        for _ in 0..2 {
            let mut going = Going::begin_with(put(&format!("https://localhost:{port}/"), Some(body.len() as u64)), &own).unwrap();
            for piece in body.chunks(3 * MB) { add(&mut going, piece) }
            assert_eq!(page(going), Ok((200, "0".into())));
        }
    }

    #[test]
    fn trusts_only_good_certificates() {
        let (folder, server) = (FOLDER, secrets_of_server());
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
