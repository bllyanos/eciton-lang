//! HTTP/1.1 as in RFC 9110 and RFC 9112, the side of the server: bytes in, requests out,
//! and back. This is strict on
//! purpose. What two programs could read in two ways, like a length that is said twice,
//! lets somebody hide a request in another one, so it is refused.

use std::cell::RefCell;
use std::fmt::Write;
use crate::rt::{http2, websocket};
use std::time::{SystemTime, UNIX_EPOCH};

/// What is larger is not waited for. The program gets it in pieces.
pub const SMALL_BODY: usize = 1_000_000;
const MOST_HEAD: usize = 64 * 1024;
const MOST_HEADERS: usize = 100;
/// Chunks that are there together go on as one piece, until it has so many bytes.
const MOST_GATHERED: usize = 64 << 10;
/// A chunk says how long it is, and may say more, which nobody reads.
const MOST_SIZE_LINE: usize = 1024;
const MOST_BLANK: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub method: String,
    pub target: String, // the address as it was sent
    pub path: Vec<String>,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The body is not here, and `pull` gives it.
    pub has_more: bool,
}

/// Why a request is not taken: the status, and a sentence for whoever sent it.
#[derive(Debug, PartialEq)]
pub struct Refusal(pub u16, pub &'static str);

type Res<T> = Result<T, Refusal>;

/// The next piece of a large body.
#[derive(Debug, PartialEq)]
pub enum Pulled {
    Some(Vec<u8>),
    Later,
    End,
}

enum Stage {
    Head,
    /// So many bytes are the body.
    Body(usize),
    /// The next chunk, or the end of them.
    Size,
    Chunk(usize),
    /// Lines after the last chunk. Nobody reads them.
    Trailer,
}

pub const TOO_LATE: &str = "this request has its answer, so nobody reads its body any more";

/// The number of the method, since when, and the step in a trace.
pub type Asked = (usize, std::time::Instant, Option<Box<crate::rt::traces::Open>>);

/// What came and was not read yet. Many small things in it cost no more than one large one.
#[derive(Default)]
struct Came {
    data: Vec<u8>,
    at: usize, // what is before has been read
}

impl Came {
    fn add(&mut self, more: &[u8]) {
        self.data.drain(..std::mem::take(&mut self.at));
        self.data.extend(more);
    }

    fn skip(&mut self, n: usize) {
        self.at += n;
        // Something large does not keep its memory, as the connection may be silent from here on.
        if self.at > MOST_GATHERED { self.data = self.data.split_off(std::mem::take(&mut self.at)) }
        if self.at == self.data.len() { self.data.clear(); self.at = 0; }
    }

    fn take(&mut self, n: usize) -> Vec<u8> {
        if self.at == 0 && n == self.data.len() { return std::mem::take(&mut self.data) }
        let out = self[..n].to_vec();
        self.skip(n);
        out
    }
}

impl std::ops::Deref for Came {
    type Target = [u8];
    fn deref(&self) -> &[u8] { &self.data[self.at..] }
}

/// What one connection sent so far, and what has to be known for the answer.
pub struct Reader {
    came: Came,
    blank: usize, // empty lines before a request
    trailers: usize,
    seen: usize, // where the search for the end of a line or head goes on
    stage: Stage,
    head: Option<Request>,
    body: Vec<u8>,
    small: usize,
    is_pulled: bool, // the body that comes now
    pub count: i64,  // of requests so far
    greets: bool, // it waits for a word before it sends the body
    is_head: bool, // the answer has no body
    stays: bool,
    is_old: bool, // it speaks HTTP/1.0, which knows no chunks
    has_chunks: bool, // the answer that is made now
    key: Option<String>, // it wants to go on as a WebSocket
    has_news: bool,
    checks: u32, // how often somebody looked since this request began
    /// It goes on with HTTP/2, which `http2.rs` knows.
    pub is_other: bool,
    pub is_over: bool,
    pub is_last: bool, // no request after this one, as the program is about to end
    pub peer: String, // who is on the other side
    /// What is being answered: the method, since when, and its step in a trace.
    pub asked: Option<Asked>,
}

fn bad<T>(why: &'static str) -> Res<T> {
    Err(Refusal(400, why))
}

fn find(all: &[u8], what: &[u8], from: usize) -> Option<usize> {
    all[from..].windows(what.len()).position(|w| w == what).map(|i| i + from)
}

/// The characters that names of methods and headers are made of.
pub fn is_token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

pub fn is_plain(s: &str) -> bool {
    s.bytes().all(|b| b == b'\t' || !b.is_ascii_control())
}

/// Text from bytes that are mostly ASCII. What is not UTF-8 is read as Latin-1, which is
/// what the web once used for headers.
pub fn readable(s: &[u8]) -> String {
    std::str::from_utf8(s).map_or_else(|_| s.iter().map(|b| *b as char).collect(), String::from)
}

/// Whether this can be the header `host`: a name or an address, and maybe a port.
pub fn is_host(s: &str) -> bool {
    let (name, port) = match s.strip_prefix('[').and_then(|s| s.split_once(']')) {
        Some((v6, port)) => {
            if v6.parse::<std::net::Ipv6Addr>().is_err() { return false }
            if port.is_empty() { return true }
            let Some(port) = port.strip_prefix(':') else { return false };
            ("", port)
        }
        None => s.split_once(':').unwrap_or((s, "")),
    };
    let mut digits = name.bytes();
    while let Some(b) = digits.next() {
        let is_fine = match b {
            b'%' => (0..2).all(|_| digits.next().is_some_and(|b| b.is_ascii_hexdigit())),
            b => b.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=".contains(&b),
        };
        if !is_fine { return false }
    }
    port.bytes().all(|b| b.is_ascii_digit())
}

/// Turns `%20` into what it stands for, and in a query `+` into a space.
fn decoded(s: &str, is_query: bool) -> Res<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut all = s.bytes();
    while let Some(b) = all.next() {
        out.push(match b {
            b'%' => {
                let mut digit = || all.next().and_then(|b| (b as char).to_digit(16));
                match (digit(), digit()) {
                    (Some(a), Some(b)) => (a * 16 + b) as u8,
                    _ => return bad("a % in the address needs two digits after it"),
                }
            }
            b'+' if is_query => b' ',
            b => b,
        });
    }
    String::from_utf8(out).or_else(|_| bad("the address is no text in UTF-8"))
}

fn path_of(s: &str) -> Res<Vec<String>> {
    let parts = s.split('/').filter(|p| !p.is_empty()).map(|p| decoded(p, false)).collect::<Res<Vec<_>>>()?;
    // Nobody has to think of these when a part becomes the name of a file.
    if parts.iter().any(|p| p.split(['/', '\\']).any(|p| p == ".." || p == ".") || p.contains('\0')) { return bad("the address leads out of itself") }
    Ok(parts)
}

/// What a browser sends for a form, with every field in its place.
pub fn form(s: &str) -> Result<Vec<(String, String)>, String> {
    query_of(s).map_err(|_| "this is no form as browsers send it".into())
}

/// Text as it can stand in any part of an address, or in a cookie.
pub fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The way back. What nobody encoded stays as it is.
pub fn plain(s: &str) -> String {
    decoded(s, false).unwrap_or_else(|_| s.into())
}

fn query_of(s: &str) -> Res<Vec<(String, String)>> {
    s.split('&').filter(|p| !p.is_empty()).map(|p| {
        let (name, value) = p.split_once('=').unwrap_or((p, ""));
        Ok((decoded(name, true)?, decoded(value, true)?))
    }).collect()
}

/// The path and the query of an address without a host.
pub fn parts_of(target: &str, method: &str) -> Res<(Vec<String>, Vec<(String, String)>)> {
    if !target.starts_with(['/', '?']) && !(target == "*" && method == "OPTIONS") { return bad("the address has to begin with a `/`") }
    if target.contains('#') || !is_plain(target) { return bad("the address has a character that cannot be there") }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Ok((if path == "*" { vec![] } else { path_of(path)? }, query_of(query)?))
}

impl Reader {
    /// Bodies with more than so many bytes are given in pieces.
    pub fn new(small: usize) -> Self {
        Reader {
            came: Came::default(), blank: 0, trailers: 0, seen: 0, stage: Stage::Head, head: None, body: vec![], small, is_pulled: false, count: 0, greets: false, is_head: false, stays: true, is_old: false, has_chunks: false, key: None,
            has_news: true, checks: 0, is_other: false, is_over: false, is_last: false, peer: String::new(), asked: None,
        }
    }

    pub fn add(&mut self, data: &[u8]) {
        self.has_news = true;
        if !self.is_over { self.came.add(data) }
    }

    /// The next request, if all of it is there.
    pub fn next(&mut self) -> Res<Option<Request>> {
        if self.is_over || self.is_pulled || self.is_other { return Ok(None) }
        let found = self.step();
        if found.is_err() { self.give_up() }
        found
    }

    fn step(&mut self) -> Res<Option<Request>> {
        loop {
            match self.stage {
                Stage::Head => {
                    // Some send an empty line after a body.
                    while self.came.starts_with(b"\r\n") {
                        self.came.skip(2);
                        self.seen = 0;
                        self.blank += 1;
                        if self.blank > MOST_BLANK { return bad("there is nothing but empty lines") }
                    }
                    let end = find(&self.came, b"\r\n\r\n", self.seen);
                    if end.unwrap_or(self.came.len()) > MOST_HEAD {
                        self.is_head = false;
                        let is_target = find(&self.came[..MOST_HEAD], b"\r\n", 0).is_none();
                        return Err(if is_target { Refusal(414, "the address is too long") } else { Refusal(431, "the headers are too long") });
                    }
                    let Some(end) = end else {
                        self.seen = self.came.len().saturating_sub(3);
                        return Ok(None);
                    };
                    if self.count == 0 && http2::PREFACE.starts_with(&self.came[..end + 4]) {
                        self.is_other = true;
                        return Ok(None);
                    }
                    let head = self.came.take(end + 4);
                    (self.seen, self.blank, self.trailers) = (0, 0, 0);
                    self.begin(&head[..end])?;
                }
                Stage::Body(n) => {
                    if n > self.small { return Ok(self.give_early()) }
                    if self.came.len() < n { return Ok(None) }
                    self.body = self.came.take(n);
                    return self.done();
                }
                Stage::Size => {
                    let Some(line) = self.line()? else { return Ok(None) };
                    let digits = line.split(';').next().unwrap().trim_end_matches([' ', '\t']);
                    if digits.is_empty() || digits.len() > 15 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) { return bad("a chunk does not say how long it is") }
                    let n = usize::from_str_radix(digits, 16).unwrap();
                    self.stage = if n == 0 { Stage::Trailer } else { Stage::Chunk(n) };
                    if n > self.small.saturating_sub(self.body.len()) && !self.is_pulled { return Ok(self.give_early()) }
                }
                Stage::Chunk(n) => {
                    if self.is_pulled && n > 0 { return Ok(None) }
                    if self.came.len() < n + 2 { return Ok(None) }
                    if &self.came[n..n + 2] != b"\r\n" { return bad("a chunk is longer than it says") }
                    self.body.extend(&self.came[..n]);
                    self.came.skip(n + 2);
                    self.stage = Stage::Size;
                }
                Stage::Trailer => match self.line()? {
                    None => return Ok(None),
                    Some(line) if line.is_empty() => return self.done(),
                    Some(line) => {
                        self.trailers += 1;
                        if self.trailers > MOST_HEADERS { return Err(Refusal(431, "there are too many headers")) }
                        if !line.split_once(':').is_some_and(|(name, _)| is_token(name)) { return bad("a header after the body makes no sense") }
                    }
                },
            }
        }
    }

    /// The request, while its body is still on its way.
    fn give_early(&mut self) -> Option<Request> {
        self.is_pulled = true;
        self.count += 1;
        self.head.as_ref().map(|head| Request { has_more: true, ..head.clone() })
    }

    /// The next piece of the body of the request that was given last.
    pub fn pull(&mut self) -> Res<Pulled> {
        if !self.is_pulled { return Ok(Pulled::End) }
        if !self.body.is_empty() { return Ok(Pulled::Some(std::mem::take(&mut self.body))) }
        let found = self.gather();
        if found.is_err() { self.stays = false }
        found
    }

    /// All that is there of the body, up to a size. Somebody can send a chunk for each byte, and a message for
    /// each of them takes far longer than to read them. If one makes no sense, those before it are lost with it.
    fn gather(&mut self) -> Res<Pulled> {
        let mut all = vec![];
        while self.is_pulled && all.len() < MOST_GATHERED {
            match self.step_in_body()? {
                Pulled::Some(piece) if all.is_empty() => all = piece,
                Pulled::Some(piece) => all.extend(piece),
                // The end comes the next time, as nothing is pulled any more.
                other => return Ok(if all.is_empty() { other } else { Pulled::Some(all) }),
            }
        }
        Ok(Pulled::Some(all))
    }

    fn step_in_body(&mut self) -> Res<Pulled> {
        if let Stage::Size | Stage::Trailer | Stage::Chunk(0) = self.stage && self.step()?.is_some() { return Ok(Pulled::End) }
        let (Stage::Body(left) | Stage::Chunk(left)) = &mut self.stage else { return Ok(Pulled::Later) };
        let n = self.came.len().min(*left);
        if n == 0 { return Ok(Pulled::Later) }
        *left -= n;
        let piece = self.came.take(n);
        if let Stage::Body(0) = self.stage { self.done()?; }
        Ok(Pulled::Some(piece))
    }

    fn line(&mut self) -> Res<Option<String>> {
        let end = find(&self.came, b"\r\n", self.seen);
        // The `\r` at the end may be there already, and it does not count.
        let long = end.unwrap_or(self.came.len() - self.came.ends_with(b"\r") as usize);
        if long > MOST_SIZE_LINE { return bad("a line between the chunks is too long") }
        let Some(end) = end else {
            self.seen = self.came.len().saturating_sub(1);
            return Ok(None);
        };
        self.seen = 0;
        let line = std::str::from_utf8(&self.came[..end]).ok().filter(|l| is_plain(l)).map(String::from);
        self.came.skip(end + 2);
        // Others might see the end of a line in what this one takes for a part of it.
        line.map(Some).ok_or(Refusal(400, "a line between the chunks has a character that cannot be there"))
    }

    fn done(&mut self) -> Res<Option<Request>> {
        self.stage = Stage::Head;
        self.checks = 0;
        self.greets = false;
        if !std::mem::take(&mut self.is_pulled) { self.count += 1 }
        let body = std::mem::take(&mut self.body);
        Ok(self.head.take().map(|head| Request { body, ..head }))
    }

    /// Reads the first line and the headers.
    fn begin(&mut self, head: &[u8]) -> Res<()> {
        self.is_head = false;
        self.stays = false;
        self.key = None;
        let head: Vec<String> = head.split(|b| *b == b'\n').map(readable).collect();
        // A line that ends without a `\r` keeps its `\n`, and nothing takes that.
        let last = head.len() - 1;
        if head[..last].iter().any(|l| !l.ends_with('\r')) { return bad("a line ends in another way than the others") }
        let mut lines = head.iter().enumerate().map(|(i, l)| if i < last { &l[..l.len() - 1] } else { l.as_str() });
        let first: Vec<&str> = lines.next().unwrap().split(' ').collect();
        let [method, target, version] = first[..] else { return bad("the first line has to be like `GET / HTTP/1.1`") };
        if !is_token(method) { return bad("the first line has to be like `GET / HTTP/1.1`") }
        let is_old = match version {
            "HTTP/1.0" => true,
            v => match v.strip_prefix("HTTP/").map(str::as_bytes) {
                // Whoever speaks a newer HTTP/1 understands this one too.
                Some([b'1', b'.', b'0'..=b'9']) => false,
                Some([b'0'..=b'9', b'.', b'0'..=b'9']) => return Err(Refusal(505, "only HTTP/1.1 and HTTP/1.0 are spoken here")),
                _ => return bad("the first line has to be like `GET / HTTP/1.1`"),
            },
        };
        (self.is_head, self.is_old) = (method == "HEAD", is_old);

        let mut headers: Vec<(String, String)> = vec![];
        for (i, line) in lines.enumerate() {
            if i == MOST_HEADERS { return Err(Refusal(431, "there are too many headers")) }
            let Some((name, value)) = line.split_once(':') else { return bad("a header needs a `:`") };
            let value = value.trim_matches([' ', '\t']);
            if !is_token(name) || !is_plain(value) { return bad("a header has a character that cannot be there") }
            let name = name.to_ascii_lowercase();
            match headers.iter_mut().find(|h| h.0 == name) {
                Some(_) if ["host", "content-length", "transfer-encoding"].contains(&&*name) => return bad("a header is there twice"),
                Some((_, all)) => {
                    all.push_str(if name == "cookie" { "; " } else { ", " });
                    all.push_str(value);
                }
                None => headers.push((name, value.into())),
            }
        }
        let header = |name: &str| headers.iter().find(|h| h.0 == name).map(|h| h.1.as_str());
        let says = |name: &str, what: &str| header(name).is_some_and(|v| v.split(',').any(|v| v.trim().eq_ignore_ascii_case(what)));
        if !is_old && header("host").is_none() { return bad("the header `host` is missing") }
        if header("host").is_some_and(|h| !is_host(h)) { return bad("the header `host` names no host") }
        if method == "CONNECT" { return Err(Refusal(501, "this is no proxy")) }
        if !is_old && header("expect").is_some_and(|e| !e.eq_ignore_ascii_case("100-continue")) { return Err(Refusal(417, "only `100-continue` can be expected")) }

        let stage = match (header("transfer-encoding"), header("content-length")) {
            (Some(_), Some(_)) => return bad("the length of the body is said in two ways"),
            (Some(_), _) if is_old => return bad("HTTP/1.0 has no `transfer-encoding`"),
            (Some(how), _) if how.eq_ignore_ascii_case("chunked") => Stage::Size,
            (Some(how), _) => {
                let mut all = how.split(',').map(|x| x.trim().eq_ignore_ascii_case("chunked"));
                // Otherwise nobody can say where the body ends.
                if all.next_back() != Some(true) || all.any(|x| x) { return bad("`transfer-encoding` has to end with `chunked`, and say it once") }
                return Err(Refusal(501, "a body can only be `chunked`"));
            }
            (None, Some(n)) => {
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) { return bad("`content-length` has to be a number") }
                match n.parse() {
                    Ok(n) => Stage::Body(n),
                    _ => return Err(Refusal(413, "the body is too long")),
                }
            }
            (None, None) => Stage::Body(0),
        };

        // Proxies are sent the whole address. Then that says the host, and not the header.
        let whole = target;
        let mut host = None;
        let target = match target.split_once("://") {
            Some((how, rest)) if how.eq_ignore_ascii_case("http") || how.eq_ignore_ascii_case("https") => {
                let (name, target) = rest.find(['/', '?']).map_or((rest, "/"), |i| rest.split_at(i));
                if name.is_empty() || name.starts_with(':') || !is_host(name) { return bad("the address names no host") }
                host = Some(name.to_string());
                target
            }
            _ => target,
        };
        let (path, query) = parts_of(target, method)?;

        let wants_socket = !is_old && method == "GET" && says("upgrade", "websocket") && says("connection", "upgrade");
        let is_ours = header("sec-websocket-version") == Some("13");
        self.key = header("sec-websocket-key").filter(|k| wants_socket && is_ours && websocket::is_key(k)).map(String::from);
        self.greets = !is_old && says("expect", "100-continue") && !matches!(stage, Stage::Body(0));
        self.stays = if is_old { says("connection", "keep-alive") } else { !says("connection", "close") };
        if let Some(host) = host {
            match headers.iter_mut().find(|h| h.0 == "host") {
                Some(h) => h.1 = host,
                None => headers.push(("host".into(), host)),
            }
        }
        self.head = Some(Request { method: method.into(), target: whole.into(), path, query, headers, body: vec![], has_more: false });
        self.stage = stage;
        Ok(())
    }

    /// Whether the other side waits to hear that its body is welcome. True only once.
    pub fn take_greeting(&mut self) -> bool {
        std::mem::take(&mut self.greets) && self.came.is_empty()
    }

    /// The answer to the last request, as bytes. After it, `is_over` says whether the
    /// connection has to be closed.
    pub fn answer(&mut self, status: u16, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
        let body = if status == 205 { &[] } else { body };
        let mut out = self.head(status, headers, kind_of(body), &format!("content-length: {}\r\n", body.len()), body.len());
        if can_have_body(status) && !self.is_head { out.extend(body) }
        out
    }

    /// The beginning of an answer whose body is made piece by piece, and whether there will be one.
    pub fn begin_pieces(&mut self, status: u16, headers: &[(&str, &str)], size: Option<u64>) -> (Vec<u8>, bool) {
        let size = if status == 205 { Some(0) } else { size };
        // Otherwise only the end of the connection says where the body ends.
        self.stays &= !self.is_old || size.is_some();
        self.has_chunks = !self.is_old && size.is_none();
        let how = match size {
            Some(size) => &format!("content-length: {size}\r\n"),
            None => if self.is_old { "" } else { "transfer-encoding: chunked\r\n" },
        };
        let has_body = can_have_body(status) && status != 205 && !self.is_head;
        (self.head(status, headers, "application/octet-stream", how, 0), has_body)
    }

    /// The next piece, as it goes out.
    pub fn piece(&self, data: &[u8]) -> Vec<u8> {
        // One without anything in it would be the end.
        if !self.has_chunks || data.is_empty() { return data.into() }
        [format!("{:x}\r\n", data.len()).as_bytes(), data, b"\r\n"].concat()
    }

    /// What says that this was the last piece.
    pub fn end_pieces(&mut self) -> &'static [u8] {
        self.is_over |= self.is_last;
        self.has_news = true;
        if self.has_chunks { b"0\r\n\r\n" } else { b"" }
    }

    /// How many bytes wait here until something is complete.
    pub fn held(&self) -> usize { self.came.len() + self.body.len() }

    /// The next answer is about a request that is not complete, and never will be.
    pub fn refuse(&mut self) {
        // Without a head nobody knows what it asks for.
        self.is_head &= self.head.is_some();
        self.give_up();
    }

    /// Forgets what is here. The next answer is the last one.
    fn give_up(&mut self) {
        (self.came, self.body, self.head) = (Came::default(), vec![], None);
        self.stays = false;
    }

    /// Whether more of the next requests can wait here.
    pub fn has_room(&self) -> bool {
        self.came.len() < MOST_HEAD
    }

    fn head(&mut self, status: u16, headers: &[(&str, &str)], kind: &str, length: &str, room: usize) -> Vec<u8> {
        self.has_news = true;
        // Nobody reads the rest of a body after the answer.
        self.stays &= !self.is_pulled;
        self.is_over = !self.stays || self.is_last;
        let has = |name: &str| headers.iter().any(|h| h.0.eq_ignore_ascii_case(name));
        let mut out = String::with_capacity(256 + room);
        write!(out, "HTTP/1.1 {status} {}\r\n", phrase(status)).unwrap();
        for (name, value) in headers {
            if !is_own(name) { write!(out, "{name}: {value}\r\n").unwrap() }
        }
        if can_have_body(status) {
            if !kind.is_empty() && !has("content-type") { write!(out, "content-type: {kind}\r\n").unwrap() }
            out += length;
        }
        if !has("date") { with_date(|date| write!(out, "date: {date}\r\n").unwrap()) }
        // The old version closes unless somebody says so.
        let also = if has("upgrade") { ", upgrade" } else { "" };
        write!(out, "connection: {}{also}\r\n\r\n", if self.is_over { "close" } else { "keep-alive" }).unwrap();
        out.into_bytes()
    }

    /// Says that the connection goes on as a WebSocket, if the last request asked for that,
    /// and gives what came behind it.
    pub fn upgrade(&mut self, headers: &[(&str, &str)]) -> Option<(Vec<u8>, Vec<u8>)> {
        let key = self.key.take().filter(|_| !self.is_over)?;
        let mut out = format!("HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nconnection: Upgrade\r\nsec-websocket-accept: {}\r\n", websocket::accept(&key));
        for (name, value) in headers {
            let is_said = ["upgrade", "sec-websocket-accept", "sec-websocket-extensions"].iter().any(|n| name.eq_ignore_ascii_case(n));
            if !is_own(name) && !is_said { out += &format!("{name}: {value}\r\n") }
        }
        out += "\r\n";
        Some((out.into_bytes(), self.take_rest()))
    }

    /// What came, for whoever goes on with it.
    pub fn take_rest(&mut self) -> Vec<u8> {
        self.came.take(self.came.len())
    }

    /// Whether nothing of a request is here.
    pub fn is_idle(&self) -> bool {
        self.is_over || self.head.is_none() && self.came.is_empty()
    }

    /// Somebody looks now and then. Whether this connection only takes up room: it is
    /// silent, or a request takes ages to arrive.
    pub fn is_stale(&mut self) -> bool {
        let is_silent = !std::mem::take(&mut self.has_news);
        let has_begun = self.head.is_some() || !self.came.is_empty();
        self.checks = if has_begun || self.is_over { self.checks + 1 } else { 0 };
        is_silent || self.checks > if self.head.is_some() { 10 } else { 1 }
    }
}

/// What a body is, if nobody says so.
pub fn kind_of(body: &[u8]) -> &'static str {
    match body {
        [] => "",
        b if std::str::from_utf8(b).is_ok() => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

pub fn can_have_body(status: u16) -> bool {
    !matches!(status, 204 | 304)
}

/// What is shorter goes out as it is: it fits into one packet anyway.
const WORTH_PACKING: usize = 1024;

/// Who is on the other side, without a port. Of an IPv6 address only what belongs to one place.
pub fn visitor_of(peer: &str) -> String {
    use std::net::{IpAddr, Ipv6Addr, SocketAddr};
    let ip = peer.parse::<SocketAddr>().map(|a| a.ip()).or_else(|_| peer.trim_matches(['[', ']']).parse::<IpAddr>());
    match ip.map(|ip| ip.to_canonical()) {
        Ok(IpAddr::V6(ip)) => Ipv6Addr::from_bits(ip.to_bits() >> 64 << 64).to_string(),
        Ok(ip) => ip.to_string(),
        Err(_) => peer.into(),
    }
}

/// Whether an answer gets smaller if it is packed, and nobody says that it should stay as it is. A
/// body that is made piece by piece has only a size, if that is known.
pub fn can_be_packed(status: u16, headers: &[(&str, &str)], body: Result<&[u8], Option<u64>>) -> bool {
    let size = body.map_or_else(|size| size, |b| Some(b.len() as u64));
    if size.is_some_and(|n| n < WORTH_PACKING as u64) || !can_have_body(status) || matches!(status, 205 | 206) { return false }
    let mut all = headers.iter().map(|(name, value)| (name.to_ascii_lowercase(), value.to_ascii_lowercase()));
    if all.clone().any(|(name, value)| name == "content-encoding" || name == "content-range" || name == "cache-control" && value.contains("no-transform")) { return false }
    let Some((_, kind)) = all.find(|h| h.0 == "content-type") else { return body.is_ok_and(|b| std::str::from_utf8(b).is_ok()) };
    let kind = kind.split(';').next().unwrap().trim();
    let small = ["javascript", "json", "ndjson", "x-ndjson", "xml", "yaml", "wasm", "x-www-form-urlencoded", "rtf"];
    kind.starts_with("text/") || kind.ends_with("+json") || kind.ends_with("+xml") || kind == "font/ttf" || kind == "image/x-icon"
        || kind.strip_prefix("application/").is_some_and(|k| small.contains(&k))
}

/// Whether the header `accept-encoding` has gzip in it. `gzip;q=0` says that it is not wanted.
pub fn accepts_gzip(all: &str) -> bool {
    let quality = |name: &str| all.split(',').find_map(|one| {
        let mut parts = one.split(';').map(str::trim);
        if !parts.next().unwrap().eq_ignore_ascii_case(name) { return None }
        Some(parts.find_map(|p| p.strip_prefix("q=").or(p.strip_prefix("Q="))).is_none_or(|q| q.parse::<f32>().is_ok_and(|q| q > 0.0)))
    });
    quality("gzip").or(quality("*")) == Some(true)
}

/// Headers that only the server can know. What a program says about them is left out.
pub fn is_own(name: &str) -> bool {
    ["content-length", "transfer-encoding", "connection"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// What is wrong with an answer that a program made.
pub fn mistake(status: i64, headers: &[(&str, &str)]) -> Option<String> {
    if !(200..=599).contains(&status) { return Some(format!("the status of a response goes from 200 to 599, and this is {status}")) }
    headers.iter().find_map(|(name, value)| {
        if !is_token(name) { return Some(format!("`{}` cannot be the name of a header", name.escape_debug())) }
        // A new line would begin another header, or another answer.
        (!is_plain(value)).then(|| format!("the header `{name}` has a character that cannot be there: `{}`", value.escape_debug()))
    })
}

pub fn phrase(status: u16) -> &'static str {
    match status {
        200 => "OK", 201 => "Created", 202 => "Accepted", 203 => "Non-Authoritative Information", 204 => "No Content", 205 => "Reset Content",
        206 => "Partial Content", 207 => "Multi-Status", 208 => "Already Reported", 226 => "IM Used",
        300 => "Multiple Choices", 301 => "Moved Permanently", 302 => "Found", 303 => "See Other", 304 => "Not Modified", 305 => "Use Proxy", 307 => "Temporary Redirect", 308 => "Permanent Redirect",
        400 => "Bad Request", 401 => "Unauthorized", 402 => "Payment Required", 403 => "Forbidden", 404 => "Not Found", 405 => "Method Not Allowed", 406 => "Not Acceptable",
        407 => "Proxy Authentication Required", 408 => "Request Timeout", 409 => "Conflict", 410 => "Gone", 411 => "Length Required", 412 => "Precondition Failed", 413 => "Content Too Large",
        414 => "URI Too Long", 415 => "Unsupported Media Type", 416 => "Range Not Satisfiable", 417 => "Expectation Failed", 418 => "I'm a teapot",
        421 => "Misdirected Request", 422 => "Unprocessable Content", 423 => "Locked", 424 => "Failed Dependency", 425 => "Too Early",
        426 => "Upgrade Required", 428 => "Precondition Required", 429 => "Too Many Requests", 431 => "Request Header Fields Too Large",
        451 => "Unavailable For Legal Reasons",
        500 => "Internal Server Error", 501 => "Not Implemented", 502 => "Bad Gateway", 503 => "Service Unavailable", 504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported", 506 => "Variant Also Negotiates", 507 => "Insufficient Storage", 508 => "Loop Detected",
        511 => "Network Authentication Required",
        _ => "",
    }
}

/// The time as headers have it. It is the same for a second, so each thread keeps it. Not inlined, for
/// the reason that stands at `heap::heap`.
#[inline(never)]
pub fn with_date(f: impl FnOnce(&str)) {
    thread_local! { static LAST: RefCell<(u64, String)> = const { RefCell::new((0, String::new())) } }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    LAST.with_borrow_mut(|(at, text)| {
        if *at != now || text.is_empty() { (*at, *text) = (now, date(now)) }
        f(text);
    });
}

/// Like `Sun, 06 Nov 1994 08:49:37 GMT`.
fn date(seconds: u64) -> String {
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // Years that begin in March have the odd day at their end.
    let z = days + 719468;
    let (era, day) = (z / 146097, z % 146097);
    let year = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let year = year + era * 400 + (month >= 10) as u64;
    let name = ["Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "Jan", "Feb"][month as usize];
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days as usize % 7];
    format!("{weekday}, {day:02} {name} {year} {:02}:{:02}:{:02} GMT", rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(all: &[u8], piece: usize) -> (Vec<Request>, Option<Refusal>) {
        read_small(all, piece, 1000)
    }

    fn read_small(all: &[u8], piece: usize, small: usize) -> (Vec<Request>, Option<Refusal>) {
        let mut r = Reader::new(small);
        let mut out: Vec<Request> = vec![];
        let mut is_open = false; // the body of the last one
        for p in all.chunks(piece) {
            r.add(p);
            loop {
                while is_open {
                    match r.pull() {
                        Ok(Pulled::Some(x)) => out.last_mut().unwrap().body.extend(x),
                        Ok(Pulled::Later) => break,
                        Ok(Pulled::End) => is_open = false,
                        Err(e) => return (out, Some(e)),
                    }
                }
                if is_open { break }
                match r.next() {
                    Ok(Some(x)) => { is_open = x.has_more; out.push(x) }
                    Ok(None) => break,
                    Err(e) => return (out, Some(e)),
                }
            }
        }
        (out, None)
    }

    #[test]
    fn requests_can_come_in_pieces() {
        let all = "GET /a%20b/c/?x=1+2&y=%C3%A9&z HTTP/1.1\r\nHost: h\r\nCookie: a=1\r\ncookie: b=2\r\n\r\n\
            POST http://h/p HTTP/1.1\r\nhost: h\r\ncontent-length: 3\r\n\r\né!\
            PUT / HTTP/1.1\r\nhost: h\r\ntransfer-encoding: Chunked\r\n\r\n4;x=y\r\nab\r\n\r\nA\r\n0123456789\r\n0\r\nmore: x\r\n\r\n\
            \r\nOPTIONS * HTTP/1.0\r\n\r\n".as_bytes();
        let whole = read(all, all.len());
        assert_eq!(whole.1, None);
        let seen: Vec<_> = whole.0.iter().map(|r| (r.method.as_str(), r.path.join("|"), std::str::from_utf8(&r.body).unwrap())).collect();
        assert_eq!(seen, [("GET", "a b|c".into(), ""), ("POST", "p".into(), "é!"), ("PUT", "".into(), "ab\r\n0123456789"), ("OPTIONS", "".into(), "")]);
        assert_eq!(whole.0[0].query, [("x", "1 2"), ("y", "é"), ("z", "")].map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(whole.0[0].headers[1], ("cookie".into(), "a=1; b=2".into()));
        for n in 1..all.len() { assert_eq!(read(all, n), whole, "pieces of {n}") }
        // It makes no difference if the bodies are pulled.
        for n in 1..all.len() {
            let (mut pulled, refused) = read_small(all, n, 1);
            assert_eq!((refused, pulled.iter().filter(|r| r.has_more).count()), (None, 2));
            pulled.iter_mut().for_each(|r| r.has_more = false);
            assert_eq!(pulled, whole.0);
        }
    }

    #[test]
    fn the_longest_line_can_come_in_pieces() {
        let size = format!("1;{}", "x".repeat(MOST_SIZE_LINE - 2));
        let text = format!("POST / HTTP/1.1\r\nhost: h\r\ntransfer-encoding: chunked\r\n\r\n{size}\r\na\r\n0\r\n\r\n");
        for n in [text.len(), 1, text.find(&size).unwrap() + size.len() + 1] {
            let (all, refused) = read(text.as_bytes(), n);
            assert_eq!((all.len(), refused), (1, None), "{n}");
        }
    }

    #[test]
    fn refuses_what_is_wrong() {
        let long = format!("GET / HTTP/1.1\r\nhost: h\r\nx: {}", "a".repeat(MOST_HEAD));
        let many = format!("GET / HTTP/1.1\r\nhost: h\r\n{}\r\n", "x: a\r\n".repeat(MOST_HEADERS));
        let body = |head: &str, body: &str| format!("POST / HTTP/1.1\r\nhost: h\r\n{head}\r\n\r\n{body}");
        for (status, text) in [
            (400, "hello\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\r\n\r\n".into()),
            (400, "GET  / HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET x HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET /%2 HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET /%ff HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET /a/../b HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET /..%2Fb HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (505, "GET / HTTP/2.0\r\nhost: h\r\n\r\n".into()),
            (400, body("content-length : 1", "a")),
            (400, body("content-length: 1\r\ncontent-length: 1", "a")),
            (400, body("content-length: +1", "a")),
            (400, body("content-length: 1\r\ntransfer-encoding: chunked", "0\r\n\r\n")),
            (400, body("a: b\r\n c", "")),
            (400, body("a: b\nc: d", "")),
            (501, body("transfer-encoding: gzip, chunked", "")),
            (400, body("transfer-encoding: gzip", "")),
            (400, body("transfer-encoding: chunked, chunked", "0\r\n\r\n")),
            (417, body("expect: a cake", "")),
            (501, "CONNECT h:443 HTTP/1.1\r\nhost: h:443\r\n\r\n".into()),
            (400, "GET / HTTP/1.10\r\nhost: h\r\n\r\n".into()),
            (400, "GET / http/1.1\r\nhost: h\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\nhost: h\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\r\nhost: a b\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\r\nhost: me@h\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\r\nhost: h:8o\r\n\r\n".into()),
            (400, "GET / HTTP/1.1\r\nhost: [::1\r\n\r\n".into()),
            (400, "GET http:///a HTTP/1.1\r\nhost: h\r\n\r\n".into()),
            (414, format!("GET /{}", "a".repeat(MOST_HEAD))),
            (413, body("content-length: 99999999999999999999999", "")),
            (400, body("transfer-encoding: chunked", "-1\r\n")),
            (400, body("transfer-encoding: chunked", "1\r\nab\r\n")),
            (400, body("transfer-encoding: chunked", &"1".repeat(MOST_SIZE_LINE + 2))),
            (431, long), (431, many),
        ] {
            let got = read(text.as_bytes(), text.len());
            assert_eq!(got.1.map(|r| r.0), Some(status), "{text:.200}");
            assert_eq!(got.0, []);
        }
        assert_eq!(read(b"POST / HTTP/1.1\r\nhost: h\r\ncontent-length: 1\r\n\r\n\xff", 999).0[0].body, b"\xff");
    }

    #[test]
    fn follows_the_small_print() {
        let one = |text: &[u8]| {
            let (mut all, refused) = read(text, text.len());
            assert_eq!(refused, None, "{}", text.escape_ascii());
            all.remove(0)
        };
        let host = |r: &Request| r.headers.iter().find(|h| h.0 == "host").unwrap().1.clone();
        // The address says the host, if it does.
        let r = one(b"GET http://real:81/a//b/?c HTTP/1.1\r\nhost: other\r\n\r\n");
        assert_eq!((host(&r).as_str(), r.target.as_str(), r.path.len()), ("real:81", "http://real:81/a//b/?c", 2));
        assert_eq!(host(&one(b"GET http://real HTTP/1.0\r\n\r\n")), "real");
        assert_eq!(one(b"OPTIONS * HTTP/1.1\r\nhost:\r\n\r\n").target, "*");
        for h in ["", "h", "h:", "a-b.c:80", "127.0.0.1", "[::1]", "[::1]:80", "a%20b"] { assert_eq!(host(&one(format!("GET / HTTP/1.9\r\nhost: {h}\r\n\r\n").as_bytes())), h) }
        assert_eq!(one(b"GET / HTTP/1.1\r\nhost: h\r\nx: caf\xe9\r\ny: \xc3\xa9\r\n\r\n").headers[1..], [("x", "café"), ("y", "é")].map(|(a, b)| (a.to_string(), b.to_string())));

        let mut r = Reader::new(10);
        r.add(b"GET / HTTP/1.1\r\nhost: h\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-version: 8\r\n\r\n");
        assert!(r.next().unwrap().is_some() && r.upgrade(&[]).is_none());
        let all = String::from_utf8(r.answer(426, &[("upgrade", "websocket")], b"")).unwrap();
        assert!(all.contains("\r\nconnection: keep-alive, upgrade\r\n"));
        let all = String::from_utf8(r.answer(205, &[], b"abc")).unwrap();
        assert!(all.starts_with("HTTP/1.1 205 Reset Content\r\ncontent-length: 0\r\n") && all.ends_with("\r\n\r\n"));
        // Nor does one that is made in pieces have a body, and whoever reads it has to know that.
        for size in [None, Some(5)] {
            let (head, has_body) = r.begin_pieces(205, &[], size);
            assert!(String::from_utf8(head).unwrap().contains("\r\ncontent-length: 0\r\n") && !has_body);
        }
    }

    #[test]
    fn gives_memory_back() {
        let mut r = Reader::new(SMALL_BODY);
        let body = vec![b'x'; SMALL_BODY];
        for behind in ["", "GET / HT"] {
            r.add(format!("POST / HTTP/1.1\r\nhost: h\r\ncontent-length: {SMALL_BODY}\r\n\r\n").as_bytes());
            for piece in [&body, behind.as_bytes()].concat().chunks(10_000) { r.add(piece) }
            assert!(r.next().unwrap().unwrap().body == body && r.next().unwrap().is_none());
            assert!(r.came.data.capacity() < 2 * MOST_GATHERED && &r.came[..] == behind.as_bytes());
        }
    }

    #[test]
    fn nothing_makes_it_crash() {
        let good = b"POST /a%20?x=1 HTTP/1.1\r\nhost: h\r\ntransfer-encoding: chunked\r\ncontent-length: 5\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
        let mut n = 1u64;
        let mut next = move |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        };
        for _ in 0..50_000 {
            let mut bytes = good.to_vec();
            if next(2) == 0 { bytes.drain(60..79); }
            for _ in 0..next(5) {
                let at = next(bytes.len());
                match next(3) {
                    0 => { bytes.remove(at); }
                    1 => bytes[at] = next(256) as u8,
                    _ => bytes.insert(at, b"\r\n:% f0"[next(7)]),
                }
            }
            let whole = read(&bytes, bytes.len());
            assert_eq!(read(&bytes, 1 + next(20)), whole, "{}", bytes.escape_ascii());
        }
    }

    #[test]
    fn a_body_that_nobody_reads_is_the_last() {
        let mut r = Reader::new(3);
        r.add(b"PUT / HTTP/1.1\r\nhost: h\r\nexpect: 100-continue\r\ncontent-length: 5\r\n\r\n");
        assert!(r.next().unwrap().unwrap().has_more && r.take_greeting());
        assert_eq!((r.pull(), r.next()), (Ok(Pulled::Later), Ok(None)));
        r.add(b"hell");
        assert_eq!((r.pull(), r.count), (Ok(Pulled::Some(b"hell".into())), 1));
        assert!(String::from_utf8(r.answer(200, &[], b"")).unwrap().contains("connection: close") && r.is_over);
        let mut r = Reader::new(3);
        r.add(b"PUT / HTTP/1.1\r\nhost: h\r\ntransfer-encoding: chunked\r\n\r\n2\r\nhe\r\n4\r\nllo!\r\n0\r\n\r\nGET / HTTP/1.1\r\nhost: h\r\n\r\n");
        assert!(r.next().unwrap().unwrap().has_more);
        assert_eq!([(); 4].map(|_| r.pull().unwrap()), [Pulled::Some(b"he".into()), Pulled::Some(b"llo!".into()), Pulled::End, Pulled::End]);
        assert!(!r.answer(200, &[], b"").is_empty() && !r.is_over);
        assert_eq!((r.next().unwrap().unwrap().method.as_str(), r.count), ("GET", 2));
        // Chunks that are there go on together, and what comes after them does not get lost.
        let mut r = Reader::new(4);
        r.add(b"PUT / HTTP/1.1\r\nhost: h\r\ntransfer-encoding: chunked\r\n\r\n9\r\nhello you\r\n");
        assert!(r.next().unwrap().unwrap().has_more);
        for _ in 0..40_000 { r.add(b"1\r\nx\r\n") }
        r.add(b"0\r\n\r\nGET /next HTTP/1.1\r\nhost: h\r\n\r\n");
        let Pulled::Some(piece) = r.pull().unwrap() else { panic!("nothing came") };
        assert!(piece.starts_with(b"hello youxxx") && piece.len() == 40_009);
        assert!(matches!(r.pull().unwrap(), Pulled::End));
        assert_eq!(r.next().unwrap().unwrap().path, ["next"]);
        // A chunk that is longer than it says.
        let mut r = Reader::new(1);
        r.add(b"PUT / HTTP/1.1\r\nhost: h\r\ntransfer-encoding: chunked\r\n\r\n2\r\nhello");
        assert!(r.next().unwrap().unwrap().has_more && r.pull().is_err());
        r.answer(400, &[], b"");
        assert!(r.is_over);
    }

    #[test]
    fn answers() {
        let mut r = Reader::new(10);
        let mut answer = |request: &str, status, headers: &[(&str, &str)], body: &str| {
            r.add(request.as_bytes());
            r.next().unwrap().unwrap();
            let all = String::from_utf8(r.answer(status, headers, body.as_bytes())).unwrap();
            (all.lines().filter(|l| !l.starts_with("date: ")).collect::<Vec<_>>().join("\n"), r.is_over)
        };
        let get = "GET / HTTP/1.1\r\nhost: h\r\n\r\n";
        assert_eq!(answer(get, 200, &[], "é"), ("HTTP/1.1 200 OK\ncontent-type: text/plain; charset=utf-8\ncontent-length: 2\nconnection: keep-alive\n\né".into(), false));
        assert_eq!(answer(get, 204, &[("Content-Length", "9")], "é"), ("HTTP/1.1 204 No Content\nconnection: keep-alive\n".into(), false));
        assert_eq!(answer("HEAD / HTTP/1.1\r\nhost: h\r\n\r\n", 200, &[("Content-Type", "a")], "abc"), ("HTTP/1.1 200 OK\nContent-Type: a\ncontent-length: 3\nconnection: keep-alive\n".into(), false));
        assert_eq!(answer("GET / HTTP/1.0\r\n\r\n", 200, &[], ""), ("HTTP/1.1 200 OK\ncontent-length: 0\nconnection: close\n".into(), true));
        assert_eq!(date(784111777), "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(date(951782400), "Tue, 29 Feb 2000 00:00:00 GMT");
        assert_eq!(date(1767225599), "Wed, 31 Dec 2025 23:59:59 GMT");
        assert!(mistake(200, &[("a", "b\r\nc: d")]).is_some() && mistake(101, &[]).is_some() && mistake(404, &[("a b", "")]).is_some() && mistake(599, &[("a", "é")]).is_none());
    }

    #[test]
    fn knows_what_gets_smaller() {
        let long = "a".repeat(WORTH_PACKING);
        let packs = |kind: &str, body: &str| can_be_packed(200, &[("Content-Type", kind)], Ok(body.as_bytes()));
        for kind in ["text/html; charset=utf-8", "TEXT/plain", "application/json", "application/problem+json", "image/svg+xml", "application/wasm"] { assert!(packs(kind, &long) && !packs(kind, &long[1..])) }
        for kind in ["image/png", "video/mp4", "application/zip", "application/octet-stream", "font/woff2", ""] { assert!(!packs(kind, &long)) }
        assert!(can_be_packed(200, &[], Ok(long.as_bytes())) && !can_be_packed(200, &[], Ok(&[0xff; WORTH_PACKING])));
        assert!(can_be_packed(200, &[("content-type", "text/event-stream")], Err(None)) && !can_be_packed(200, &[], Err(None)) && !can_be_packed(200, &[("content-type", "text/html")], Err(Some(1000))));
        for other in [("content-encoding", "br"), ("Content-Encoding", "identity"), ("cache-control", "private, No-Transform")] { assert!(!can_be_packed(200, &[("content-type", "text/html"), other], Ok(long.as_bytes()))) }
        assert!(!can_be_packed(206, &[("content-type", "text/html")], Err(None)));
        for all in ["gzip", "br, GZIP;q=0.5, *;q=0", "*", "deflate , gzip ; q=1.000"] { assert!(accepts_gzip(all), "{all}") }
        for all in ["", "br", "gzip;q=0", "gzip;q=0.000, *", "x-gzip", "identity", "gzip;q=x"] { assert!(!accepts_gzip(all), "{all}") }
    }

    #[test]
    fn knows_who_is_the_same() {
        for (peer, who) in [
            ("1.2.3.4:50", "1.2.3.4"), ("1.2.3.4", "1.2.3.4"), ("[2001:db8:1:2:3:4:5:6]:80", "2001:db8:1:2::"), ("2001:db8:1:2:ffff::", "2001:db8:1:2::"),
            ("[::1]", "::"), ("::ffff:1.2.3.4", "1.2.3.4"), ("unknown", "unknown"), ("", ""),
        ] { assert_eq!(visitor_of(peer), who) }
    }

    #[test]
    fn notices_who_only_takes_up_room() {
        let mut r = Reader::new(10);
        assert!(!r.is_stale() && r.is_stale()); // silent
        let mut r = Reader::new(10);
        r.add(b"GET");
        assert!(!r.is_stale());
        r.add(b" ");
        assert!(r.is_stale()); // a head in tiny pieces
        let mut r = Reader::new(100);
        for _ in 0..20 {
            r.add(b"GET / HTTP/1.1\r\nhost: h\r\n\r\n");
            assert!(r.next().unwrap().is_some() && !r.is_stale());
        }
        r.add(b"POST / HTTP/1.1\r\nhost: h\r\ncontent-length: 99\r\n\r\n");
        r.next().unwrap();
        for _ in 0..10 {
            r.add(b"a");
            assert!(!r.is_stale());
        }
        r.add(b"a");
        assert!(r.is_stale());
    }
}
