//! HTTP/2 as in RFC 9113, the side of the server: bytes in, requests out, and back. Many requests share a
//! connection here, each in a stream of its own. Like `http.rs` this knows nothing about actors.
//!
//! Whoever is on the other side decides when something moves, and can ask for much with a few bytes.
//! So everything that takes memory or work has a limit, which stands below.

use crate::rt::hpack::{Decoder, Encoder};
use crate::rt::http::{self, Asked, Pulled, Refusal, Request, TOO_LATE};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::Instant;

/// How a connection begins. HTTP/1.1 would take the first part of it for a request.
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

/// The largest frame, in both directions. It is what everybody has to understand.
const FRAME: usize = 16 * 1024;
/// So many requests at once. One that the other side gave up counts while a route is still at it.
const MOST_STREAMS: usize = 100;
/// So much of a body can wait here: of one request, and of all together.
const STREAM_WINDOW: usize = 1 << 20;
const WINDOW: usize = 2 << 20;
/// What everybody has at the start.
const FIRST_WINDOW: usize = 65_535;
const LARGEST_WINDOW: i64 = (1 << 31) - 1;
/// All headers of a request, before and after they are unpacked.
const MOST_HEAD: usize = 64 * 1024;
const MOST_HEADERS: usize = 100;
/// And in so many frames.
const MOST_PARTS: usize = 32;
/// So much is made ready to go out at once.
pub const OUT: usize = 64 * 1024;
/// If so much of answers waits for the other side, no other request begins.
const MOST_WAITING: usize = 16 << 20;
/// Whoever makes a body in pieces waits while so much of it is here.
const PIECES: usize = 64 * 1024;
/// So much of a body has to come between two looks, or of an answer to go out.
const LEAST: usize = 1024;
/// So many looks something may stand still.
const LOOKS: u32 = 2;
/// And so many a small body may take to arrive.
const LOOKS_FOR_BODY: u32 = 10;
/// Streams that ended before the other side knew it. What still comes for them is no mistake.
const REMEMBERED: usize = 100;

const NO_ERROR: u32 = 0;
const PROTOCOL: u32 = 1;
const INTERNAL: u32 = 2;
const FLOW: u32 = 3;
const CLOSED: u32 = 5;
const SIZE: u32 = 6;
const REFUSED: u32 = 7;
const CANCEL: u32 = 8;
const COMPRESSION: u32 = 9;
const CALM: u32 = 11;

mod kind {
    pub const DATA: u8 = 0;
    pub const HEADERS: u8 = 1;
    pub const PRIORITY: u8 = 2;
    pub const RESET: u8 = 3;
    pub const SETTINGS: u8 = 4;
    pub const PUSH: u8 = 5;
    pub const PING: u8 = 6;
    pub const GOAWAY: u8 = 7;
    pub const WINDOW: u8 = 8;
    pub const CONTINUATION: u8 = 9;
}

const END_STREAM: u8 = 1; // also says that a frame is an answer to another
const ACK: u8 = 1;
const END_HEADERS: u8 = 4;
const PADDED: u8 = 8;
const PRIORITIZED: u8 = 32;

/// After this nothing on the connection makes sense any more: the code, and why.
#[derive(Debug, PartialEq)]
struct Fatal(u32, &'static str);

type Res<T> = Result<T, Fatal>;

/// Something that is fine now and then: `most` at once, and so many more in a second.
struct Patience {
    left: f64,
    at: Instant,
    most: f64,
    each_second: f64,
}

impl Patience {
    fn new(most: f64, each_second: f64) -> Patience { Patience { left: most, at: Instant::now(), most, each_second } }

    fn ends(&mut self) -> bool {
        if self.left < 1.0 {
            let now = Instant::now();
            self.left = (self.left + now.duration_since(self.at).as_secs_f64() * self.each_second).min(self.most);
            self.at = now;
        }
        self.left -= 1.0;
        self.left < 0.0
    }
}

#[derive(Default)]
struct Stream {
    /// Until somebody takes it.
    head: Option<Request>,
    is_ready: bool, // it waits for that
    is_given: bool,

    // What comes in.
    body: Vec<u8>,
    length: Option<u64>, // as the headers say
    got: u64,
    fresh: usize, // since it was looked at with patience
    is_whole: bool,
    room: usize, // so much more may come
    owed: usize, // and so much was used up, but the other side does not know yet

    // What goes out.
    window: i64,
    out: Vec<u8>,
    sent: usize, // so much of it
    is_answered: bool,
    is_made: bool, // nothing more is added
    is_done: bool, // everything is out
    is_lost: bool, // somebody gave it up
    is_head: bool,
    moved: usize, // since the last look
    checks: u32,

    /// So many actors work on it.
    actors: usize,
    /// What makes the body, and has to stop if nobody wants it any more.
    maker: Option<usize>,
    asked: Option<Asked>,
}

impl Stream {
    fn waiting(&self) -> usize { self.out.len() - self.sent }
}

/// A block of headers that is not whole yet.
struct Block {
    stream: u32,
    data: Vec<u8>,
    ends: bool, // the stream
    parts: usize,
    depends_on_itself: bool,
}

/// What one connection sent so far, and what is known about its requests.
pub struct Session {
    came: Vec<u8>,
    has_begun: bool, // the preface was there
    is_set: bool,    // and the first settings
    decoder: Decoder,
    encoder: Encoder,
    block: Option<Block>,
    streams: BTreeMap<u32, Stream>,
    /// Who works on which stream, and whether it is what makes the body.
    actors: HashMap<usize, (u32, bool)>,
    ready: VecDeque<u32>,
    last: u32,             // the newest stream that was taken
    forgotten: VecDeque<u32>, // they ended early
    room: usize,
    owed: usize,
    window: i64,
    stream_window: i64, // of a new stream
    next: u32,          // the stream after this one sends next
    out: Vec<u8>,
    resets: Patience,
    noise: Patience,
    has_news: bool,
    checks: u32,
    stuck: u32,
    farewells: u32,
    /// Nothing is read any more, and nothing goes out but what is made already.
    pub is_over: bool,
    /// The other side is gone.
    pub is_gone: bool,
    /// It was told that nothing more comes.
    pub is_closed: bool,
    pub peer: String,
    /// The makers of bodies that nobody wants any more. Whoever uses this ends them.
    pub unwanted: Vec<usize>,
    /// What was answered without asking a route.
    pub refused: Vec<u16>,
    small: usize,
}

impl Session {
    /// `small` is as for a `Reader`.
    pub fn new(small: usize, peer: String) -> Session {
        let mut s = Session {
            came: vec![], has_begun: false, is_set: false, decoder: Decoder::new(), encoder: Encoder::new(), block: None, streams: BTreeMap::new(), actors: HashMap::new(),
            ready: VecDeque::new(), last: 0, forgotten: VecDeque::new(), room: WINDOW, owed: 0, window: FIRST_WINDOW as i64, stream_window: FIRST_WINDOW as i64, next: 0, out: vec![],
            resets: Patience::new(1000.0, 33.0), noise: Patience::new(10_000.0, 1000.0),
            has_news: true, checks: 0, stuck: 0, farewells: 0, is_over: false, is_gone: false, is_closed: false, peer, unwanted: vec![], refused: vec![], small,
        };
        let settings = [(3u16, MOST_STREAMS), (4, STREAM_WINDOW), (6, MOST_HEAD)];
        s.frame(kind::SETTINGS, 0, 0, &settings.iter().flat_map(|(k, v)| [&k.to_be_bytes()[..], &(*v as u32).to_be_bytes()].concat()).collect::<Vec<_>>());
        s.frame(kind::WINDOW, 0, 0, &((WINDOW - FIRST_WINDOW) as u32).to_be_bytes());
        s
    }

    fn frame(&mut self, kind: u8, flags: u8, stream: u32, data: &[u8]) {
        frame(&mut self.out, kind, flags, stream, data);
    }

    // ---- what comes in

    pub fn add(&mut self, data: &[u8]) {
        if self.is_over || self.is_gone { return }
        self.came.extend(data);
        let came = std::mem::take(&mut self.came);
        let mut rest = &came[..];
        if let Err(Fatal(code, why)) = self.read(&mut rest) { return self.break_off(code, why) }
        self.came = rest.into();
    }

    /// Says goodbye because of a mistake.
    fn break_off(&mut self, code: u32, why: &str) {
        self.farewell(self.last, code, why);
        self.is_over = true;
        self.lose();
    }

    fn farewell(&mut self, last: u32, code: u32, why: &str) {
        self.frame(kind::GOAWAY, 0, 0, &[&last.to_be_bytes(), &code.to_be_bytes(), why.as_bytes()].concat());
    }

    /// How many bytes wait here, in both directions.
    pub fn held(&self) -> usize {
        self.came.len() + self.block.as_ref().map_or(0, |b| b.data.len()) + self.streams.values().map(|s| s.body.len() + s.waiting()).sum::<usize>()
    }

    /// There is no room for all of that.
    pub fn give_up(&mut self) { if !self.is_over { self.break_off(CALM, "there is no room for this now") } }

    /// Nobody wants the answers any more.
    fn lose(&mut self) {
        self.came = vec![];
        for id in self.streams.keys().copied().collect::<Vec<_>>() { self.drop_stream(id) }
    }

    /// The connection is gone.
    pub fn hang_up(&mut self) {
        self.is_gone = true;
        self.out = vec![];
        self.lose();
    }

    fn read(&mut self, from: &mut &[u8]) -> Res<()> {
        if !self.has_begun {
            let n = from.len().min(PREFACE.len());
            if from[..n] != PREFACE[..n] { return Err(Fatal(PROTOCOL, "this is no HTTP/2")) }
            if n < PREFACE.len() { return Ok(()) }
            *from = &from[n..];
            self.has_begun = true;
        }
        while let Some((head, rest)) = from.split_at_checked(9) {
            let size = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
            let (kind, flags, stream) = (head[3], head[4], number(&head[5..]) & !(1 << 31));
            if size > FRAME { return Err(Fatal(SIZE, "a frame is too long")) }
            let Some((data, rest)) = rest.split_at_checked(size) else { return Ok(()) };
            *from = rest;
            self.has_news = true;
            if !self.is_set && (kind != kind::SETTINGS || flags & ACK != 0) { return Err(Fatal(PROTOCOL, "the settings come first")) }
            if let Some(b) = &self.block && (kind != kind::CONTINUATION || stream != b.stream) { return Err(Fatal(PROTOCOL, "something is between the headers of a request")) }
            self.take(kind, flags, stream, data)?;
        }
        Ok(())
    }

    fn take(&mut self, kind: u8, flags: u8, stream: u32, data: &[u8]) -> Res<()> {
        let is_empty = kind == kind::DATA && data.is_empty() && flags & END_STREAM == 0;
        // All of these cost the other side nothing, and bring nobody further.
        if (is_empty || !matches!(kind, kind::DATA | kind::HEADERS | kind::CONTINUATION | kind::WINDOW)) && self.noise.ends() { return Err(Fatal(CALM, "too many frames that bring nothing")) }
        let belongs = |to_stream: bool| if (stream != 0) == to_stream { Ok(()) } else { Err(Fatal(PROTOCOL, "a frame belongs to the wrong stream")) };
        let has = |n: usize| if data.len() == n { Ok(()) } else { Err(Fatal(SIZE, "a frame has the wrong length")) };
        match kind {
            kind::DATA => {
                belongs(true)?;
                self.take_data(flags, stream, data)?;
            }
            kind::HEADERS => {
                belongs(true)?;
                let mut data = unpadded(flags, data)?;
                let mut depends_on_itself = false;
                if flags & PRIORITIZED != 0 {
                    let Some((first, rest)) = data.split_at_checked(5) else { return Err(Fatal(SIZE, "a frame has the wrong length")) };
                    depends_on_itself = number(first) & !(1 << 31) == stream;
                    data = rest;
                }
                if stream % 2 == 0 { return Err(Fatal(PROTOCOL, "a request has the number of an answer")) }
                self.block = Some(Block { stream, data: vec![], ends: flags & END_STREAM != 0, parts: 0, depends_on_itself });
                self.take_headers(flags, data)?;
            }
            kind::CONTINUATION => {
                if self.block.is_none() { return Err(Fatal(PROTOCOL, "headers go on that never began")) }
                self.take_headers(flags, data)?;
            }
            kind::PRIORITY => {
                belongs(true)?;
                // Nobody uses it, as it was taken out of the protocol again.
                if data.len() != 5 { self.reset(stream, SIZE)? } else if number(data) & !(1 << 31) == stream { self.reset(stream, PROTOCOL)? }
            }
            kind::RESET => {
                belongs(true)?;
                has(4)?;
                self.is_known(stream)?;
                if self.streams.contains_key(&stream) {
                    if self.resets.ends() { return Err(Fatal(CALM, "too many requests are given up")) }
                    self.drop_stream(stream);
                }
            }
            kind::SETTINGS => {
                belongs(false)?;
                if flags & ACK != 0 { return has(0) }
                if data.len() % 6 != 0 { return Err(Fatal(SIZE, "a frame has the wrong length")) }
                for one in data.as_chunks::<6>().0 { self.set(u16::from_be_bytes([one[0], one[1]]), number(&one[2..]))? }
                self.is_set = true;
                self.frame(kind::SETTINGS, ACK, 0, &[]);
            }
            kind::PING => {
                belongs(false)?;
                has(8)?;
                if flags & ACK == 0 { self.frame(kind::PING, ACK, 0, data) }
            }
            kind::GOAWAY => belongs(false)?,
            kind::WINDOW => {
                has(4)?;
                let more = (number(data) & !(1 << 31)) as i64;
                if stream == 0 {
                    if more == 0 { return Err(Fatal(PROTOCOL, "a window grows by nothing")) }
                    self.window += more;
                    if self.window > LARGEST_WINDOW { return Err(Fatal(FLOW, "a window is too large")) }
                    return Ok(());
                }
                self.is_known(stream)?;
                let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.is_done) else { return Ok(()) };
                s.window += more;
                if more == 0 { self.reset(stream, PROTOCOL)? } else if s.window > LARGEST_WINDOW { self.reset(stream, FLOW)? }
            }
            kind::PUSH => return Err(Fatal(PROTOCOL, "only a server can push")),
            _ => {}
        }
        Ok(())
    }

    /// A stream that never began can only have headers.
    fn is_known(&self, stream: u32) -> Res<()> {
        if stream > self.last && !self.is_leaving() || stream % 2 == 0 { Err(Fatal(PROTOCOL, "a frame is for a request that never began")) } else { Ok(()) }
    }

    /// Whether the other side was told that no more requests are taken.
    fn is_leaving(&self) -> bool { self.farewells > 1 }

    fn set(&mut self, what: u16, value: u32) -> Res<()> {
        match what {
            1 => self.encoder.limit(value as usize),
            2 if value > 1 => return Err(Fatal(PROTOCOL, "a setting makes no sense")),
            4 => {
                if value as i64 > LARGEST_WINDOW { return Err(Fatal(FLOW, "a window is too large")) }
                let more = value as i64 - std::mem::replace(&mut self.stream_window, value as i64);
                for s in self.streams.values_mut() {
                    s.window += more;
                    if s.window > LARGEST_WINDOW { return Err(Fatal(FLOW, "a window is too large")) }
                }
            }
            5 if !(FRAME..1 << 24).contains(&(value as usize)) => return Err(Fatal(PROTOCOL, "a setting makes no sense")),
            _ => {}
        }
        Ok(())
    }

    fn take_data(&mut self, flags: u8, stream: u32, data: &[u8]) -> Res<()> {
        let size = data.len();
        let data = unpadded(flags, data)?;
        self.is_known(stream)?;
        if size > self.room { return Err(Fatal(FLOW, "there is more data than was asked for")) }
        self.room -= size;
        let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.is_whole) else {
            self.use_up(size);
            // It may not know yet that nobody reads this.
            return if self.forgotten.contains(&stream) || stream > self.last { Ok(()) } else { self.reset(stream, CLOSED) };
        };
        if size > s.room {
            self.use_up(size);
            return self.reset(stream, FLOW);
        }
        s.room -= size;
        s.got += data.len() as u64;
        s.fresh += size;
        // Byte by byte it would never come to its end.
        // But who reads one that is small and never ends may want just that.
        if s.fresh >= LEAST || s.is_given { (s.fresh, s.checks) = (0, 0) }
        let ends = flags & END_STREAM != 0;
        if s.length.is_some_and(|n| s.got > n || ends && s.got < n) {
            self.use_up(size);
            return self.reset(stream, PROTOCOL);
        }
        // Nobody reads the rest of a body after the answer.
        let is_read = !s.is_answered;
        if is_read { s.body.extend(data) }
        s.is_whole = ends;
        let left = if is_read { size - data.len() } else { size };
        if !ends { s.owed += left }
        let is_large = s.body.len() > self.small;
        self.use_up(left);
        if ends || is_large { self.offer(stream) }
        // Many small ones together could fill the window, and none of them would ever be whole. So
        // their routes begin, and read them in pieces.
        if self.room + self.owed < WINDOW / 2 {
            for id in self.streams.keys().copied().collect::<Vec<_>>() { self.offer(id) }
        }
        self.tidy(stream);
        Ok(())
    }

    /// So much of the window of the connection is free again.
    fn use_up(&mut self, n: usize) {
        self.owed += n;
        if self.owed < WINDOW / 4 { return }
        let more = std::mem::take(&mut self.owed);
        self.room += more;
        self.frame(kind::WINDOW, 0, 0, &(more as u32).to_be_bytes());
    }

    /// Somebody can have the request.
    fn offer(&mut self, stream: u32) {
        let Some(s) = self.streams.get_mut(&stream).filter(|s| s.head.is_some() && !s.is_ready) else { return };
        s.is_ready = true;
        self.ready.push_back(stream);
    }

    fn take_headers(&mut self, flags: u8, data: &[u8]) -> Res<()> {
        let b = self.block.as_mut().unwrap();
        b.data.extend(data);
        b.parts += 1;
        // The table would not be right any more if the rest was left out.
        if b.data.len() > MOST_HEAD || b.parts > MOST_PARTS { return Err(Fatal(CALM, "the headers are too long")) }
        if flags & END_HEADERS == 0 { return Ok(()) }
        let Block { stream, data, ends, depends_on_itself, .. } = self.block.take().unwrap();
        let mut head = Head::default();
        self.decoder.read(&data, |name, value| head.add(name, value)).map_err(|_| Fatal(COMPRESSION, "the headers make no sense"))?;
        if stream <= self.last { return self.end_with_trailer(stream, ends, head) }
        if self.is_leaving() { return Ok(()) }
        self.last = stream;
        if depends_on_itself || head.is_malformed { return self.reset(stream, PROTOCOL) }
        if self.streams.len() >= MOST_STREAMS { return self.reset(stream, REFUSED) }

        let is_head = head.method.as_deref() == Some("HEAD");
        let mut s = Stream { is_head, is_whole: ends, room: STREAM_WINDOW, window: self.stream_window, ..Stream::default() };
        let refusal = match head.request() {
            Err(None) => return self.reset(stream, PROTOCOL),
            Err(Some(why)) => Some(why),
            Ok((request, length)) => {
                if ends && length.is_some_and(|n| n > 0) { return self.reset(stream, PROTOCOL) }
                let expects = request.headers.iter().find(|h| h.0 == "expect").map(|h| h.1.eq_ignore_ascii_case("100-continue"));
                (s.head, s.length) = (Some(request), length);
                if expects == Some(true) && !ends {
                    let mut block = vec![];
                    self.encoder.write(":status", "100", &mut block);
                    self.frame(kind::HEADERS, END_HEADERS, stream, &block);
                }
                (expects == Some(false)).then_some(Refusal(417, "only `100-continue` can be expected"))
            }
        };
        let is_large = s.length.is_some_and(|n| n > self.small as u64);
        self.streams.insert(stream, s);
        if let Some(Refusal(status, why)) = refusal {
            if self.resets.ends() { return Err(Fatal(CALM, "too many requests make no sense")) }
            self.streams.get_mut(&stream).unwrap().head = None;
            self.refused.push(status);
            self.answer(stream, status, &[], why.as_bytes());
        } else if ends || is_large { self.offer(stream) }
        Ok(())
    }

    /// Headers after a body. Nobody reads them.
    fn end_with_trailer(&mut self, stream: u32, ends: bool, head: Head) -> Res<()> {
        // Somebody can still work on one that ended early, and the other side may not know yet that it did.
        if self.forgotten.contains(&stream) { return Ok(()) }
        let Some(s) = self.streams.get_mut(&stream) else { return Err(Fatal(CLOSED, "a request goes on after its end")) };
        if s.is_whole { return Err(Fatal(CLOSED, "a request goes on after its end")) }
        if !ends || head.has_pseudo || head.is_malformed || s.length.is_some_and(|n| n != s.got) { return self.reset(stream, PROTOCOL) }
        s.is_whole = true;
        self.offer(stream);
        self.tidy(stream);
        Ok(())
    }

    /// Ends one stream because of a mistake. Who makes this happen too often has to go.
    fn reset(&mut self, stream: u32, code: u32) -> Res<()> {
        if self.resets.ends() { return Err(Fatal(CALM, "too many requests make no sense")) }
        self.end_early(stream, code);
        Ok(())
    }

    fn end_early(&mut self, stream: u32, code: u32) {
        self.frame(kind::RESET, 0, stream, &code.to_be_bytes());
        self.drop_stream(stream);
        self.forget(stream);
    }

    fn forget(&mut self, stream: u32) {
        if self.forgotten.len() == REMEMBERED { self.forgotten.pop_front(); }
        self.forgotten.push_back(stream);
    }

    /// Nothing goes in or out there any more. It is still there while somebody works on it, and counts, or
    /// whoever begins requests and gives them up at once could have any number of them.
    fn drop_stream(&mut self, stream: u32) {
        let Some(s) = self.streams.get_mut(&stream) else { return };
        if s.is_ready { self.ready.retain(|id| *id != stream) }
        self.unwanted.extend(s.maker.take());
        let held = s.body.len();
        (s.head, s.is_ready, s.body, s.out, s.sent) = (None, false, vec![], vec![], 0);
        (s.is_whole, s.is_answered, s.is_made, s.is_done, s.is_lost) = (true, true, true, true, true);
        self.use_up(held);
        self.tidy(stream);
    }

    fn tidy(&mut self, stream: u32) {
        if self.streams.get(&stream).is_some_and(|s| s.is_done && s.is_whole && !(s.is_lost && s.actors > 0)) { self.streams.remove(&stream); }
    }

    // ---- what the program does with it

    /// The next request with the number of its stream. Its body is there, or `pull` gives it.
    pub fn next(&mut self) -> Option<(u32, Request)> {
        if self.is_full() { return None }
        let id = self.ready.pop_front()?;
        let s = self.streams.get_mut(&id)?;
        let mut request = s.head.take()?;
        (s.is_ready, s.is_given, request.has_more) = (false, true, !s.is_whole);
        if s.is_whole {
            request.body = std::mem::take(&mut s.body);
            self.use_up(request.body.len());
        }
        Some((id, request))
    }

    fn is_full(&self) -> bool { self.streams.values().map(Stream::waiting).sum::<usize>() > MOST_WAITING }

    /// Whether `next` has something.
    pub fn has_next(&self) -> bool { !self.ready.is_empty() && !self.is_full() }

    /// What has to be known for the answer.
    pub fn asks(&mut self, stream: u32, asked: Asked) {
        if let Some(s) = self.streams.get_mut(&stream) { s.asked = Some(asked) }
    }

    pub fn asked(&mut self, stream: u32) -> Option<Asked> {
        self.streams.get_mut(&stream)?.asked.take()
    }

    /// The next piece of a body.
    pub fn pull(&mut self, stream: u32) -> Result<Pulled, &'static str> {
        let Some(s) = self.streams.get_mut(&stream) else { return Err(TOO_LATE) };
        if s.is_lost { return Err("the other side went away in the middle of the body") }
        if s.is_answered { return Err(TOO_LATE) }
        if s.body.is_empty() {
            return if s.is_whole { Ok(Pulled::End) } else if s.checks >= LOOKS { Err("nothing more of the body came for a minute") } else { Ok(Pulled::Later) };
        }
        let piece = std::mem::take(&mut s.body);
        s.checks = 0;
        s.owed += piece.len();
        if !s.is_whole && s.owed >= STREAM_WINDOW / 4 {
            let more = std::mem::take(&mut s.owed);
            s.room += more;
            self.frame(kind::WINDOW, 0, stream, &(more as u32).to_be_bytes());
        }
        self.use_up(piece.len());
        Ok(Pulled::Some(piece))
    }

    /// An answer whose body is there.
    pub fn answer(&mut self, stream: u32, status: u16, headers: &[(&str, &str)], body: &[u8]) {
        let body = if status == 205 { &[] } else { body };
        self.begin(stream, status, headers, http::kind_of(body), Some(body.len() as u64));
        self.piece(stream, body);
        self.end_pieces(stream);
    }

    /// The beginning of an answer whose body is made piece by piece, and whether there will be one.
    pub fn begin_pieces(&mut self, stream: u32, status: u16, headers: &[(&str, &str)], size: Option<u64>) -> bool {
        self.begin(stream, status, headers, "application/octet-stream", if status == 205 { Some(0) } else { size });
        let has_body = self.streams.get(&stream).is_some_and(|s| !s.is_made);
        if !has_body { self.tidy(stream) }
        has_body
    }

    fn begin(&mut self, stream: u32, status: u16, headers: &[(&str, &str)], kind: &str, length: Option<u64>) {
        let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.is_answered) else { return };
        let is_empty = s.is_head || !http::can_have_body(status) || length == Some(0);
        s.is_answered = true;
        // What was not read by now never is.
        let held = std::mem::take(&mut s.body).len();
        (s.is_made, s.is_done) = (is_empty, is_empty);
        let is_whole = s.is_whole;

        let mut block = vec![];
        let mut put = |name: &str, value: &str| self.encoder.write(name, value, &mut block);
        put(":status", &status.to_string());
        let has = |name: &str| headers.iter().any(|h| h.0.eq_ignore_ascii_case(name));
        for (name, value) in headers {
            // The names are written small here, and those about the connection do not exist.
            if !http::is_own(name) && !OLD.iter().any(|o| name.eq_ignore_ascii_case(o)) { put(&name.to_ascii_lowercase(), value.trim_matches([' ', '\t'])) }
        }
        if http::can_have_body(status) {
            if !kind.is_empty() && !has("content-type") { put("content-type", kind) }
            if let Some(n) = length { put("content-length", &n.to_string()) }
        }
        if !has("date") { http::with_date(|date| put("date", date)) }

        let parts: Vec<&[u8]> = block.chunks(FRAME).collect();
        for (i, part) in parts.iter().enumerate() {
            let end = if i + 1 == parts.len() { END_HEADERS } else { 0 };
            if i > 0 { self.frame(kind::CONTINUATION, end, stream, part) } else { self.frame(kind::HEADERS, end | if is_empty { END_STREAM } else { 0 }, stream, part) }
        }
        self.use_up(held);
        if is_empty && !is_whole { self.end_early(stream, NO_ERROR) } else { self.tidy(stream) }
    }

    /// More of a body. `has_room` says when there should be more.
    pub fn piece(&mut self, stream: u32, data: &[u8]) {
        let Some(s) = self.streams.get_mut(&stream).filter(|s| !s.is_made) else { return };
        // What is out already has had its time.
        if s.sent == s.out.len() || s.sent > PIECES {
            s.out.drain(..s.sent);
            s.sent = 0;
        }
        s.out.extend(data);
    }

    pub fn end_pieces(&mut self, stream: u32) {
        let Some(s) = self.streams.get_mut(&stream) else { return };
        s.is_made = true;
        self.unwanted.extend(s.maker.take());
    }

    /// Whether the next piece can come. None is later, and false is never.
    pub fn has_room(&self, stream: u32) -> Option<bool> {
        match self.streams.get(&stream) {
            Some(s) if !s.is_made => (s.waiting() < PIECES).then_some(true),
            _ => Some(false),
        }
    }

    /// An actor works on a stream. `makes` is said of the one that hands on what a maker makes.
    pub fn works_on(&mut self, stream: u32, actor: usize, makes: bool) {
        if let Some(s) = self.streams.get_mut(&stream) {
            s.actors += 1;
            self.actors.insert(actor, (stream, makes));
        }
    }

    pub fn has_maker(&mut self, stream: u32, maker: usize) {
        match self.streams.get_mut(&stream).filter(|s| !s.is_made) {
            Some(s) => s.maker = Some(maker),
            None => self.unwanted.push(maker),
        }
    }

    /// An actor is gone. Gives the stream if that has no answer yet.
    pub fn ended(&mut self, actor: usize) -> Option<u32> {
        let (stream, makes) = self.actors.remove(&actor)?;
        let s = self.streams.get_mut(&stream)?;
        s.actors -= 1;
        if !s.is_answered { return Some(stream) }
        // Half of a body is never taken for all of it.
        if makes && !s.is_made { self.end_early(stream, INTERNAL) } else { self.tidy(stream) }
        None
    }

    pub fn is_busy(&self) -> bool { !self.actors.is_empty() }

    /// Those that hand on the pieces of a body.
    pub fn makers(&self) -> Vec<usize> { self.actors.iter().filter(|a| a.1.1).map(|a| *a.0).collect() }

    // ---- what goes out

    /// So much is ready, and waits for its turn.
    pub fn ready_to_go(&self) -> usize { self.out.len() }

    /// What can go out now, but not much more than `OUT`. Every stream gets its turn.
    pub fn take_out(&mut self) -> Vec<u8> {
        while self.out.len() < OUT {
            let can_send = |s: &Stream| !s.is_done && (s.waiting() > 0 && s.window > 0 && self.window > 0 || s.is_made && s.waiting() == 0);
            let after = self.streams.range(self.next + 1..).chain(self.streams.range(..=self.next));
            let Some(id) = after.filter(|(_, s)| can_send(s)).map(|(id, _)| *id).next() else { break };
            self.next = id;
            let s = self.streams.get_mut(&id).unwrap();
            let n = s.waiting().min(FRAME).min(s.window.min(self.window).max(0) as usize);
            s.is_done = s.is_made && n == s.waiting();
            frame(&mut self.out, kind::DATA, if s.is_done { END_STREAM } else { 0 }, id, &s.out[s.sent..s.sent + n]);
            s.sent += n;
            s.moved += n;
            s.window -= n as i64;
            self.window -= n as i64;
            if !s.is_done { continue }
            s.out = vec![];
            s.sent = 0;
            // The rest of the request is for nobody.
            if s.is_whole { self.tidy(id) } else { self.end_early(id, NO_ERROR) }
        }
        std::mem::take(&mut self.out)
    }

    // ---- the end

    /// The program is about to end. First the other side hears that it should ask nothing more here, and
    /// the second time which request was the last. After it, the connection ends with the last answer.
    pub fn drain(&mut self) {
        // It had its last answer, and could have left by now.
        if self.is_closed { return self.hang_up() }
        self.farewells += 1;
        match self.farewells {
            1 => self.farewell(LARGEST_WINDOW as u32, NO_ERROR, ""),
            2 => self.farewell(self.last, NO_ERROR, ""),
            _ => {}
        }
        self.is_over = self.is_leaving() && self.streams.is_empty();
    }

    /// Somebody looks now and then, for what only takes up room. `is_stuck` says that nothing of what goes
    /// out was taken since the last time. After it, `is_over` or `is_gone` may be so.
    pub fn look(&mut self, is_stuck: bool) {
        self.stuck = if is_stuck { self.stuck + 1 } else { 0 };
        // It was told to go, and did not.
        if self.is_closed || self.stuck >= LOOKS { return self.hang_up() }
        if self.is_over { return }
        let is_silent = !std::mem::take(&mut self.has_news);
        let waits = self.block.is_some() || !self.came.is_empty() || !self.is_set;
        self.checks = if waits { self.checks + 1 } else { 0 };
        if self.checks >= LOOKS { return self.break_off(PROTOCOL, "a request takes too long to arrive") }
        if is_silent && self.streams.is_empty() {
            self.farewell(self.last, NO_ERROR, "");
            self.is_over = true;
            return;
        }
        let mut stuck = vec![];
        for (id, s) in &mut self.streams {
            let is_slow = !s.is_done && s.waiting() > 0 && s.window.min(self.window) <= 0 && s.moved < LEAST;
            let is_awaited = !s.is_whole && !s.is_answered;
            s.moved = 0;
            s.checks = if is_slow || is_awaited { s.checks + 1 } else { 0 };
            // Whoever reads a large body hears it from `pull`.
            if is_slow && s.checks >= LOOKS || !s.is_given && s.checks >= LOOKS_FOR_BODY { stuck.push(*id) }
        }
        for id in stuck { self.end_early(id, CANCEL) }
    }
}

/// Headers of HTTP/1.1 about the connection, which has other means here.
const OLD: [&str; 5] = ["keep-alive", "proxy-connection", "upgrade", "te", "transfer-encoding"];

fn number(data: &[u8]) -> u32 {
    u32::from_be_bytes([data[0], data[1], data[2], data[3]])
}

fn frame(out: &mut Vec<u8>, kind: u8, flags: u8, stream: u32, data: &[u8]) {
    out.extend(&(data.len() as u32).to_be_bytes()[1..]);
    out.extend([kind, flags]);
    out.extend(stream.to_be_bytes());
    out.extend(data);
}

fn unpadded(flags: u8, data: &[u8]) -> Res<&[u8]> {
    if flags & PADDED == 0 { return Ok(data) }
    let (n, data) = data.split_first().ok_or(Fatal(SIZE, "a frame has the wrong length"))?;
    data.len().checked_sub(*n as usize).map(|n| &data[..n]).ok_or(Fatal(PROTOCOL, "a frame is filled with more than it has"))
}

/// The headers of a request while they come in.
#[derive(Default)]
struct Head {
    method: Option<String>,
    scheme: Option<String>,
    path: Option<String>,
    authority: Option<String>,
    headers: Vec<(String, String)>,
    size: usize,
    count: usize,
    has_pseudo: bool,
    is_malformed: bool,
    refusal: Option<Refusal>,
}

impl Head {
    fn add(&mut self, name: &[u8], value: &[u8]) {
        self.size += name.len() + value.len() + 32;
        // Browsers send every cookie by itself.
        self.count += (name != b"cookie") as usize;
        if self.size > MOST_HEAD || self.count > MOST_HEADERS {
            self.refusal.get_or_insert(Refusal(431, "the headers are too long"));
            return;
        }
        let (name, value) = (http::readable(name), http::readable(value));
        if !http::is_plain(&value) || value.contains('\u{7f}') { return self.is_malformed = true }
        if let Some(pseudo) = name.strip_prefix(':') {
            self.has_pseudo = true;
            let place = match pseudo {
                "method" => &mut self.method,
                "scheme" => &mut self.scheme,
                "path" => &mut self.path,
                "authority" => &mut self.authority,
                _ => return self.is_malformed = true,
            };
            self.is_malformed |= place.replace(value).is_some() || !self.headers.is_empty();
            return;
        }
        let value = value.trim_matches([' ', '\t']);
        self.is_malformed |= !http::is_token(&name) || name.bytes().any(|b| b.is_ascii_uppercase()) || name == "connection" || OLD.contains(&&*name) && !(name == "te" && value == "trailers");
        match self.headers.iter_mut().find(|h| h.0 == name) {
            Some(_) if name == "host" || name == "content-length" => self.is_malformed = true,
            Some((_, all)) => {
                all.push_str(if name == "cookie" { "; " } else { ", " });
                all.push_str(value);
            }
            None => self.headers.push((name, value.into())),
        }
    }

    /// The request, and how long its body says it is. An error without a reason is no HTTP at all.
    fn request(self) -> Result<(Request, Option<u64>), Option<Refusal>> {
        if let Some(why) = self.refusal { return Err(Some(why)) }
        let method = self.method.filter(|m| http::is_token(m)).ok_or(None)?;
        if method == "CONNECT" { return Err(Some(Refusal(501, "this is no proxy"))) }
        let (Some(_), Some(target)) = (self.scheme, self.path.filter(|p| !p.is_empty())) else { return Err(None) };
        let mut headers = self.headers;
        let length = match headers.iter().find(|h| h.0 == "content-length") {
            Some((_, n)) if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) => return Err(None),
            Some((_, n)) => Some(n.parse().map_err(|_| Refusal(413, "the body is too long"))?),
            None => None,
        };
        let host = headers.iter().find(|h| h.0 == "host").map(|h| h.1.as_str());
        let bad = |why| Err(Some(Refusal(400, why)));
        match (self.authority.as_deref(), host) {
            (None, None) => return bad("the header `:authority` is missing"),
            (Some(a), Some(b)) if !a.eq_ignore_ascii_case(b) => return bad("the host is said in two ways"),
            (Some(h), _) | (_, Some(h)) if !http::is_host(h) => return bad("the header `:authority` names no host"),
            _ => {}
        }
        if host.is_none() && let Some(a) = self.authority { headers.insert(0, ("host".into(), a)) }
        let (path, query) = http::parts_of(&target, &method)?;
        Ok((Request { method, target, path, query, headers, body: vec![], has_more: false }, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The other side.
    struct Client {
        s: Session,
        encoder: Encoder,
        decoder: Decoder,
    }

    type Frame = (u8, u8, u32, Vec<u8>);

    impl Client {
        fn new() -> Client {
            let mut c = Client { s: Session::new(1000, "me".into()), encoder: Encoder::new(), decoder: Decoder::new() };
            c.s.add(PREFACE);
            c.send(kind::SETTINGS, 0, 0, &[]);
            let kinds: Vec<u8> = c.frames().iter().map(|f| f.0).collect();
            assert_eq!(kinds, [kind::SETTINGS, kind::WINDOW, kind::SETTINGS]);
            c
        }

        fn send(&mut self, kind: u8, flags: u8, stream: u32, data: &[u8]) {
            let mut out = vec![];
            frame(&mut out, kind, flags, stream, data);
            self.s.add(&out);
        }

        fn block(&mut self, headers: &[(&str, &str)]) -> Vec<u8> {
            let mut block = vec![];
            for (name, value) in headers { self.encoder.write(name, value, &mut block) }
            block
        }

        fn ask(&mut self, stream: u32, ends: bool, more: &[(&str, &str)]) {
            let method = if ends { "GET" } else { "POST" };
            let block = self.block(&[&[(":method", method), (":scheme", "http"), (":path", "/a?b=c"), (":authority", "x")], more].concat());
            self.send(kind::HEADERS, END_HEADERS | ends as u8, stream, &block);
        }

        fn frames(&mut self) -> Vec<Frame> {
            let out = self.s.take_out();
            let (mut all, mut rest) = (vec![], &out[..]);
            while !rest.is_empty() {
                let n = u32::from_be_bytes([0, rest[0], rest[1], rest[2]]) as usize;
                all.push((rest[3], rest[4], number(&rest[5..]), rest[9..9 + n].to_vec()));
                rest = &rest[9 + n..];
            }
            all
        }

        /// The headers of an answer as text, without the time.
        fn head(&mut self, block: &[u8]) -> String {
            let mut out = vec![];
            let read = self.decoder.read(block, |name, value| if name != b"date" { out.push(format!("{}={}", String::from_utf8_lossy(name), String::from_utf8_lossy(value))) });
            assert!(read.is_ok());
            out.join(" ")
        }

        /// With which error the whole connection ended.
        fn end(&mut self) -> Option<u32> {
            let last = self.frames().into_iter().find(|f| f.0 == kind::GOAWAY).map(|f| number(&f.3[4..]));
            assert_eq!(last.is_some(), self.s.is_over);
            last
        }

        fn resets(&mut self) -> Vec<(u32, u32)> {
            self.frames().into_iter().filter(|f| f.0 == kind::RESET).map(|f| (f.2, number(&f.3))).collect()
        }
    }

    #[test]
    fn answers_requests() {
        let mut c = Client::new();
        c.ask(1, true, &[("cookie", "a=1"), ("cookie", "b=2"), ("accept", "x"), ("accept", "y")]);
        c.ask(3, false, &[("content-length", "5")]);
        let (one, request) = c.s.next().unwrap();
        assert_eq!((one, &*request.method, &request.path[..], &request.query[..]), (1, "GET", &["a".to_string()][..], &[("b".to_string(), "c".to_string())][..]));
        let headers: Vec<String> = request.headers.iter().map(|(n, v)| format!("{n}: {v}")).collect();
        assert_eq!(headers, ["host: x", "cookie: a=1; b=2", "accept: x, y"]);
        // The other one is small, so it comes when it is whole.
        assert!(c.s.next().is_none());
        c.send(kind::DATA, 0, 3, b"he");
        assert!(c.s.next().is_none());
        c.send(kind::DATA, END_STREAM | PADDED, 3, b"\x02llo..");
        let (three, request) = c.s.next().unwrap();
        assert_eq!((three, &request.body[..], request.has_more), (3, &b"hello"[..], false));

        c.s.answer(3, 201, &[("X-A", "1"), ("connection", "close"), ("content-length", "77")], b"made");
        c.s.answer(1, 204, &[], b"");
        let out = c.frames();
        assert_eq!(c.head(&out[0].3), ":status=201 x-a=1 content-type=text/plain; charset=utf-8 content-length=4");
        assert_eq!((out[1].0, out[1].1, out[1].2), (kind::HEADERS, END_HEADERS | END_STREAM, 1));
        assert_eq!(c.head(&out[1].3), ":status=204");
        assert_eq!(out[2], (kind::DATA, END_STREAM, 3, b"made".to_vec()));
        assert!(out.len() == 3 && c.s.streams.is_empty());
    }

    #[test]
    fn reads_it_in_any_pieces() {
        let mut c = Client::new();
        let block = c.block(&[(":method", "POST"), (":scheme", "http"), (":path", "/"), (":authority", "x")]);
        let mut all = PREFACE.to_vec();
        frame(&mut all, kind::SETTINGS, 0, 0, &[]);
        frame(&mut all, kind::HEADERS, 0, 1, &block[..3]);
        frame(&mut all, kind::CONTINUATION, 0, 1, &block[3..5]);
        frame(&mut all, kind::CONTINUATION, END_HEADERS, 1, &block[5..]);
        frame(&mut all, kind::DATA, 0, 1, b"one");
        let trailer = c.block(&[("x-sum", "1")]);
        frame(&mut all, kind::HEADERS, END_HEADERS | END_STREAM, 1, &trailer);
        for size in [1, 2, 7, 1000] {
            let mut s = Session::new(1000, String::new());
            for piece in all.chunks(size) { s.add(piece) }
            let (stream, request) = s.next().unwrap();
            assert_eq!((stream, &request.body[..], s.is_over), (1, &b"one"[..], false));
        }
    }

    #[test]
    fn sends_what_the_window_lets_through() {
        let mut c = Client::new();
        c.send(kind::SETTINGS, 0, 0, &[0, 4, 0, 0, 0, 10]);
        c.ask(1, true, &[]);
        c.ask(3, true, &[]);
        while c.s.next().is_some() {}
        assert!(c.s.begin_pieces(1, 200, &[], None));
        c.s.answer(3, 200, &[], &[3; 12]);
        c.s.piece(1, &[1; 25]);
        let data = |c: &mut Client| -> Vec<(u32, usize, u8)> { c.frames().into_iter().filter(|f| f.0 == kind::DATA).map(|f| (f.2, f.3.len(), f.1)).collect() };
        // One does not stand in the way of the other.
        assert_eq!(data(&mut c), [(1, 10, 0), (3, 10, 0)]);
        c.send(kind::WINDOW, 0, 3, &[0, 0, 0, 100]);
        c.send(kind::WINDOW, 0, 1, &[0, 0, 0, 5]);
        assert_eq!(data(&mut c), [(1, 5, 0), (3, 2, 1)]);
        // The window can become smaller than what is out.
        c.send(kind::SETTINGS, 0, 0, &[0, 4, 0, 0, 0, 0]);
        c.send(kind::WINDOW, 0, 1, &[0, 0, 0, 10]);
        assert_eq!((data(&mut c), c.s.has_room(1)), (vec![], Some(true)));
        c.s.piece(1, &[1; PIECES]);
        assert_eq!(c.s.has_room(1), None);
        c.s.end_pieces(1);
        c.send(kind::WINDOW, 0, 1, &[0, 1, 0, 10]);
        let sent: usize = std::iter::from_fn(|| Some(data(&mut c)).filter(|d| !d.is_empty())).flatten().map(|d| d.1).sum();
        // Everybody shares what the whole connection has.
        assert_eq!(sent, FIRST_WINDOW - 27);
        c.send(kind::WINDOW, 0, 0, &[0, 1, 0, 0]);
        assert_eq!(data(&mut c).last().unwrap().2, END_STREAM);
        assert!(c.s.streams.is_empty() && c.s.has_room(1) == Some(false));
    }

    #[test]
    fn takes_large_bodies_in_pieces() {
        let mut c = Client::new();
        c.ask(1, false, &[]);
        let piece = vec![7; FRAME];
        let (mut sent, mut got, mut room) = (0, 0, STREAM_WINDOW);
        while sent < 5 * STREAM_WINDOW {
            while room >= FRAME {
                c.send(kind::DATA, 0, 1, &piece);
                (sent, room) = (sent + FRAME, room - FRAME);
            }
            if let Some((_, request)) = c.s.next() { assert!(request.has_more && request.body.is_empty()) }
            let Ok(Pulled::Some(data)) = c.s.pull(1) else { panic!("nothing came") };
            got += data.len();
            for f in c.frames() { if f.0 == kind::WINDOW && f.2 == 1 { room += number(&f.3) as usize } }
        }
        assert!(matches!(c.s.pull(1), Ok(Pulled::Later)) && got == sent);
        c.send(kind::DATA, END_STREAM, 1, b"");
        assert!(matches!(c.s.pull(1), Ok(Pulled::End)));
        // Who sends more than was asked for breaks the rules.
        c.ask(3, false, &[]);
        for _ in 0..STREAM_WINDOW / FRAME { c.send(kind::DATA, 0, 3, &piece) }
        assert_eq!(c.resets(), []);
        c.send(kind::DATA, 0, 3, b"1");
        assert_eq!((c.resets(), c.s.is_over), (vec![(3, FLOW)], false));
        assert!(matches!(c.s.pull(3), Err(_)));
        // What nobody reads has to make room again, or the others could not go on.
        for i in 0..20 {
            let stream = 5 + i * 2;
            c.ask(stream, false, &[]);
            for _ in 0..30 { c.send(kind::DATA, 0, stream, &piece) }
            c.s.answer(stream, 200, &[], b"no");
            assert!(c.resets() == [(stream, NO_ERROR)] && !c.s.is_over, "{stream}");
        }
    }

    #[test]
    fn a_trailer_can_come_too_late() {
        let mut c = Client::new();
        c.ask(1, false, &[("content-length", "5000")]);
        assert!(c.s.next().is_some());
        c.s.works_on(1, 7, false);
        c.s.answer(1, 200, &[], b"enough");
        assert_eq!(c.resets(), [(1, NO_ERROR)]);
        // The route is still at it, and the other side did not hear yet that nobody wants the rest.
        let trailer = c.block(&[("x-sum", "1")]);
        c.send(kind::DATA, 0, 1, b"more");
        c.send(kind::HEADERS, END_HEADERS | END_STREAM, 1, &trailer);
        assert_eq!((c.end(), c.s.ended(7)), (None, None));
        // And a body in pieces is none with this status.
        c.ask(3, true, &[]);
        assert!(c.s.next().is_some_and(|r| r.0 == 3));
        assert!(!c.s.begin_pieces(3, 205, &[], Some(5)) && c.s.streams.is_empty());
    }

    #[test]
    fn many_small_bodies_do_not_wait_for_each_other() {
        let mut c = Client::new();
        c.s.small = STREAM_WINDOW;
        for i in 0..50 { c.ask(i * 2 + 1, false, &[]) }
        for round in 0..WINDOW / 50 / 1000 {
            for i in 0..50 { c.send(kind::DATA, 0, i * 2 + 1, &[1; 1000]) }
            if round < 10 { assert!(c.s.next().is_none()) }
        }
        assert!(c.s.next().is_some_and(|(_, request)| request.has_more) && !c.s.is_over);
    }

    #[test]
    fn refuses_what_is_no_request() {
        let get = [(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "x")];
        let bad: &[&[(&str, &str)]] = &[
            &[(":method", "GET"), (":scheme", "http")], &[(":method", "GET"), (":path", "/")], &[(":path", "/"), (":scheme", "http")],
            &[get[0], get[0], get[1], get[2]], &[get[0], get[1], get[2], ("a", "b"), get[3]], &[get[0], get[1], (":path", "")],
            &[get[0], get[1], get[2], get[3], ("Name", "x")], &[get[0], get[1], get[2], get[3], ("a b", "x")], &[get[0], get[1], get[2], get[3], (":status", "200")],
            &[get[0], get[1], get[2], get[3], ("connection", "close")], &[get[0], get[1], get[2], get[3], ("transfer-encoding", "chunked")], &[get[0], get[1], get[2], get[3], ("te", "gzip")],
            &[get[0], get[1], get[2], get[3], ("a", "b\r\nc: d")], &[get[0], get[1], get[2], get[3], ("a", "b\0")], &[get[0], get[1], get[2], get[3], ("content-length", "5")],
            &[get[0], get[1], get[2], get[3], ("content-length", "+0")], &[get[0], get[1], get[2], get[3], ("content-length", "0"), ("content-length", "0")],
        ];
        let mut c = Client::new();
        for (i, headers) in bad.iter().enumerate() {
            let (stream, block) = (i as u32 * 2 + 1, c.block(headers));
            c.send(kind::HEADERS, END_HEADERS | END_STREAM, stream, &block);
            assert!(c.s.next().is_none() && c.resets() == [(stream, PROTOCOL)], "{headers:?}");
        }
        // What can be understood gets an answer.
        for (i, (headers, status)) in [
            (vec![("host", "y")], 400), (vec![("expect", "tea")], 417), (vec![("a", &*"b".repeat(MOST_HEAD - 200))], 431),
        ].into_iter().enumerate() {
            let stream = 101 + i as u32 * 2;
            let block = c.block(&[&get[..], &headers].concat());
            for (i, part) in block.chunks(FRAME).enumerate() {
                let end = if (i + 1) * FRAME >= block.len() { END_HEADERS } else { 0 };
                if i == 0 { c.send(kind::HEADERS, END_STREAM | end, stream, part) } else { c.send(kind::CONTINUATION, end, stream, part) }
            }
            // The last one is just short enough.
            if status == 431 { assert!(c.s.next().is_some()) } else { assert!(c.s.next().is_none() && std::mem::take(&mut c.s.refused) == [status]) }
        }
    }

    #[test]
    fn ends_with_whoever_breaks_the_rules() {
        type Break = fn(&mut Client);
        let all: [(Break, u32); 16] = [
            (|c| c.send(kind::DATA, 0, 1, b"a"), PROTOCOL),
            (|c| c.send(kind::DATA, 0, 0, b"a"), PROTOCOL),
            (|c| c.send(kind::HEADERS, END_HEADERS, 2, b""), PROTOCOL),
            (|c| c.send(kind::HEADERS, END_HEADERS, 1, &[0xff; 9]), COMPRESSION),
            (|c| c.send(kind::HEADERS, PADDED, 1, &[9, 1]), PROTOCOL),
            (|c| c.send(kind::CONTINUATION, 0, 1, b""), PROTOCOL),
            (|c| { c.send(kind::HEADERS, 0, 1, b""); c.send(kind::PING, 0, 0, &[0; 8]) }, PROTOCOL),
            (|c| c.send(kind::RESET, 0, 1, &[0; 4]), PROTOCOL),
            (|c| c.send(kind::PING, 0, 0, b"short"), SIZE),
            (|c| c.send(kind::SETTINGS, 0, 0, b"short"), SIZE),
            (|c| c.send(kind::SETTINGS, 0, 0, &[0, 4, 255, 0, 0, 0]), FLOW),
            (|c| c.send(kind::WINDOW, 0, 0, &[0; 4]), PROTOCOL),
            (|c| c.send(kind::WINDOW, 0, 0, &[127, 255, 255, 255]), FLOW),
            (|c| c.send(kind::PUSH, 0, 1, &[0; 4]), PROTOCOL),
            (|c| c.send(99, 0, 0, &[0; FRAME + 1]), SIZE),
            (|c| { c.ask(1, true, &[]); c.send(kind::DATA, 0, 0, b"") }, PROTOCOL),
        ];
        for (i, (f, code)) in all.iter().enumerate() {
            let mut c = Client::new();
            f(&mut c);
            assert_eq!(c.end(), Some(*code), "{i}");
        }
        let mut s = Session::new(10, String::new());
        s.add(b"PRI * HTTP/2.0\r\n\r\nsm");
        assert!(s.is_over);
        // What nobody knows does not matter.
        let mut c = Client::new();
        c.send(99, 255, 77, b"later");
        c.send(kind::SETTINGS, 0, 0, &[0, 99, 1, 2, 3, 4]);
        assert_eq!(c.end(), None);
    }

    /// Requests that are given up at once (CVE-2023-44487).
    #[test]
    fn has_no_patience_for_rapid_resets() {
        let mut c = Client::new();
        let (mut stream, mut begun) = (1, 0);
        while !c.s.is_over {
            assert!(stream < 100_000);
            c.ask(stream, true, &[]);
            while let Some((id, _)) = c.s.next() {
                begun += 1;
                c.s.works_on(id, begun, false);
            }
            c.send(kind::RESET, 0, stream, &[0; 4]);
            assert!(c.s.streams.len() <= MOST_STREAMS);
            stream += 2;
        }
        // Not one more route than there could be without that, as none of them ended.
        assert_eq!((c.end(), begun), (Some(CALM), MOST_STREAMS));
        for i in 1..=begun { assert_eq!(c.s.ended(i), None) }
        assert!(c.s.streams.is_empty() && !c.s.is_busy());
    }

    /// The other way: requests that make the server reset them (CVE-2025-8671).
    #[test]
    fn has_no_patience_for_whoever_makes_it_reset() {
        let mut c = Client::new();
        for i in 0..50_000 {
            if c.s.is_over { break }
            c.ask(i * 2 + 1, false, &[]);
            c.send(kind::WINDOW, 0, i * 2 + 1, &[0; 4]);
        }
        assert_eq!(c.end(), Some(CALM));
    }

    #[test]
    fn has_no_patience_for_floods() {
        let floods: [(u8, u32, &[u8]); 5] = [(kind::PING, 0, &[0; 8]), (kind::SETTINGS, 0, &[]), (kind::PRIORITY, 9, &[0; 5]), (kind::DATA, 1, &[]), (99, 0, &[])];
        for (kind, stream, data) in floods {
            let mut c = Client::new();
            c.ask(1, false, &[]);
            let mut n = 0;
            while !c.s.is_over {
                c.send(kind, 0, stream, data);
                n += 1;
                assert!(n < 1_000_000, "{kind}");
            }
            // Whoever does it a little can stay.
            assert!(c.end() == Some(CALM) && n > 1000, "{kind}");
        }
        // Headers that never end (CVE-2024-27983).
        let mut c = Client::new();
        c.send(kind::HEADERS, 0, 1, b"");
        for _ in 0..MOST_PARTS { c.send(kind::CONTINUATION, 0, 1, b"") }
        assert_eq!(c.end(), Some(CALM));
    }

    /// A few bytes that stand for many, by the table.
    #[test]
    fn unpacks_no_bomb() {
        let mut c = Client::new();
        let mut block = c.block(&[(":method", "GET"), (":scheme", "http"), (":path", "/"), (":authority", "x"), ("a", &"b".repeat(4000))]);
        block.extend([0x80 | 62; 10_000]);
        c.send(kind::HEADERS, END_HEADERS | END_STREAM, 1, &block);
        assert!(c.s.next().is_none() && c.s.refused == [431] && !c.s.is_over);
    }

    #[test]
    fn does_not_keep_what_nobody_takes() {
        // A window that opens byte by byte.
        let mut c = Client::new();
        c.send(kind::SETTINGS, 0, 0, &[0, 4, 0, 0, 0, 0]);
        c.ask(1, true, &[]);
        c.s.next();
        c.s.answer(1, 200, &[], &[1; 100_000]);
        for _ in 0..LOOKS {
            c.send(kind::WINDOW, 0, 1, &[0, 0, 0, 1]);
            assert_eq!(c.resets(), []);
            c.s.look(false);
        }
        assert!(c.resets() == [(1, CANCEL)] && c.s.streams.is_empty());

        // Nobody reads at all, whatever the windows say.
        let mut c = Client::new();
        c.ask(1, true, &[]);
        for _ in 0..LOOKS { c.s.look(true) }
        assert!(c.s.is_gone && c.s.streams.is_empty());

        // A body that never comes, and one that somebody waits for.
        let mut c = Client::new();
        c.ask(1, false, &[]);
        c.ask(3, false, &[("content-length", "5000")]);
        assert_eq!(c.s.next().unwrap().0, 3);
        for _ in 0..LOOKS { c.s.look(false) }
        assert!(c.s.pull(3).is_err() && c.s.streams.len() == 2);
        for _ in LOOKS..LOOKS_FOR_BODY { c.s.look(false) }
        assert_eq!(c.resets(), [(1, CANCEL)]);

        // Half of the headers, and nothing at all.
        let mut c = Client::new();
        c.send(kind::HEADERS, 0, 1, b"");
        for _ in 0..LOOKS { c.s.look(false) }
        assert_eq!(c.end(), Some(PROTOCOL));
        let mut c = Client::new();
        c.s.look(false);
        assert_eq!(c.end(), None);
        c.s.look(false);
        assert_eq!(c.end(), Some(NO_ERROR));
    }

    #[test]
    fn begins_nothing_while_too_much_waits() {
        let mut c = Client::new();
        for i in 0..5 { c.ask(i * 2 + 1, true, &[]) }
        for stream in [1, 3] {
            assert_eq!(c.s.next().unwrap().0, stream);
            c.s.answer(stream, 200, &[], &vec![0; MOST_WAITING / 2 + 100_000]);
        }
        assert!(c.s.next().is_none() && !c.s.has_next());
        c.send(kind::RESET, 0, 1, &[0; 4]);
        assert!(c.s.has_next() && c.s.next().unwrap().0 == 5);
    }

    #[test]
    fn a_body_that_breaks_off_is_not_the_whole() {
        let mut c = Client::new();
        for i in 0..3 { c.ask(i * 2 + 1, true, &[]); c.s.next(); }
        // An actor that ends without an answer, and one that ends in the middle of it.
        c.s.works_on(1, 11, false);
        assert_eq!(c.s.ended(11), Some(1));
        c.s.works_on(3, 12, false);
        assert!(c.s.begin_pieces(3, 200, &[], None));
        c.s.works_on(3, 13, true);
        c.s.has_maker(3, 14);
        assert_eq!((c.s.ended(12), c.s.makers()), (None, vec![13]));
        c.s.piece(3, b"half");
        assert_eq!((c.s.ended(13), std::mem::take(&mut c.s.unwanted)), (None, vec![14]));
        assert_eq!(c.resets(), [(3, INTERNAL)]);
        // The other side wants no more, so whoever makes it can stop.
        assert!(c.s.begin_pieces(5, 200, &[], None));
        c.s.has_maker(5, 15);
        c.send(kind::RESET, 0, 5, &[0; 4]);
        assert_eq!((c.s.unwanted.clone(), c.s.has_room(5)), (vec![15], Some(false)));
    }

    #[test]
    fn leaves_after_the_last_answer() {
        let mut c = Client::new();
        c.ask(1, true, &[]);
        c.s.drain();
        // This was on its way, and counts.
        c.ask(3, true, &[]);
        c.s.drain();
        c.ask(5, true, &[]);
        let last: Vec<u32> = c.frames().into_iter().filter(|f| f.0 == kind::GOAWAY).map(|f| number(&f.3)).collect();
        assert_eq!(last, [LARGEST_WINDOW as u32, 3]);
        for stream in [1, 3] {
            assert_eq!(c.s.next().unwrap().0, stream);
            assert!(!c.s.is_over);
            c.s.answer(stream, 200, &[], b"bye");
            c.frames();
            c.s.drain();
        }
        assert!(c.s.next().is_none() && c.s.is_over && !c.s.is_gone);
        c.s.drain();
        assert!(!c.s.is_gone);
        c.s.is_closed = true;
        c.s.drain();
        assert!(c.s.is_gone);
    }

    #[test]
    fn nothing_makes_it_crash() {
        let mut seed = 1u64;
        let mut random = move |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..3000 {
            let mut c = Client::new();
            for _ in 0..40 {
                let stream = random(12) as u32;
                match random(12) {
                    0..4 => c.ask(stream | 1, random(2) == 0, &[]),
                    4 => while let Some((id, _)) = c.s.next() { c.s.works_on(id, 1 + random(20), random(2) == 0) },
                    5 => c.s.answer(stream, 200, &[], &vec![1; random(100_000)]),
                    6 => drop(c.s.begin_pieces(stream, 200, &[], None)),
                    7 => c.s.piece(stream, &vec![1; random(100_000)]),
                    8 => drop((c.s.pull(stream), c.s.ended(1 + random(20)))),
                    9 => if random(2) == 0 { c.s.end_pieces(stream) } else { c.s.look(random(2) == 0) },
                    10 => drop(c.frames()),
                    _ => {
                        let data: Vec<u8> = (0..random(20)).map(|_| random(256) as u8).collect();
                        c.send(random(11) as u8, random(256) as u8, stream, &data);
                    }
                }
            }
            // The windows never lose anything.
            if !c.s.is_over && !c.s.is_gone {
                let held: usize = c.s.streams.values().map(|s| s.body.len()).sum();
                assert_eq!(c.s.room + c.s.owed + held, WINDOW);
            }
        }
    }
}
