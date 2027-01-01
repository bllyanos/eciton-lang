//! WebSocket (RFC 6455), for both sides: bytes in, texts out, and back. Like the
//! rest of HTTP it is strict, and knows nothing about actors.

use crate::rt::{bytes, system};

pub const MOST: usize = 10_000_000;
/// The memory of a longer frame goes back as soon as somebody read it, as the connection may be silent from there on.
const LONG: usize = 64 << 10;

/// What came from the other side.
#[derive(Debug, PartialEq)]
pub enum News {
    Text(String),
    /// It wants to hear this, which is ready to go out.
    Reply(Vec<u8>),
    /// It is done, and hears this as a last word.
    Goodbye(Vec<u8>),
    /// It broke the rules. It hears this, and nothing it says counts any more.
    Mistake(Vec<u8>),
}

pub struct Reader {
    came: Vec<u8>,
    at: usize, // what is before has been read
    message: Vec<u8>, // the parts of a text that are here
    is_open: bool, // more parts have to come
    pongs: Vec<u8>, // to all the pings that came together, as one write for each would keep a thread busy
    next: Option<News>, // it comes after them
    most: usize,
    /// This side is the client, which is the only one that masks.
    pub is_client: bool,
    /// This side is done, and only waits for the other one.
    pub is_over: bool,
}

const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

fn frame(code: u8, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 10);
    out.push(0x80 | code);
    match data.len() {
        n @ 0..=125 => out.push(n as u8),
        n @ 126..=0xffff => {
            out.push(126);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(127);
            out.extend((n as u64).to_be_bytes());
        }
    }
    out.extend(data);
    out
}

pub fn text(s: &str) -> Vec<u8> {
    frame(TEXT, s.as_bytes())
}

pub fn binary(data: &[u8]) -> Vec<u8> {
    frame(BINARY, data)
}

pub fn ping() -> Vec<u8> {
    frame(PING, b"")
}

pub fn close(code: u16, why: &str) -> Vec<u8> {
    frame(CLOSE, &[&code.to_be_bytes(), why.as_bytes()].concat())
}

impl Reader {
    /// Something may have come right behind the request that began it.
    pub fn new(came: Vec<u8>, most: usize, is_client: bool) -> Self {
        Reader { came, at: 0, message: vec![], is_open: false, pongs: vec![], next: None, most, is_client, is_over: false }
    }

    pub fn add(&mut self, data: &[u8]) {
        if self.is_over { return }
        self.came.drain(..std::mem::take(&mut self.at));
        self.came.extend(data);
    }

    /// The next thing that is there completely.
    pub fn next(&mut self) -> Option<News> {
        if self.next.is_some() { return self.next.take() }
        if self.is_over { return None }
        let found = self.step().unwrap_or_else(|(code, why)| Some(News::Mistake(close(code, why))));
        if matches!(found, Some(News::Goodbye(_) | News::Mistake(_))) {
            self.is_over = true;
            self.came = vec![];
            self.message = vec![];
        }
        if self.pongs.is_empty() { return found }
        self.next = found;
        Some(News::Reply(std::mem::take(&mut self.pongs)))
    }

    /// How many bytes wait here until a message is complete.
    pub fn held(&self) -> usize { self.came.len() - self.at + self.message.len() }

    /// Forgets what is not complete. This is the last word.
    pub fn give_up(&mut self) -> Vec<u8> {
        (self.came, self.at, self.message, self.is_over) = (vec![], 0, vec![], true);
        close(1013, "there is no room for this message now")
    }

    fn step(&mut self) -> Result<Option<News>, (u16, &'static str)> {
        let bad = |why| Err((1002, why));
        loop {
            let all = &self.came[self.at..];
            let [first, second, ..] = *all else { return Ok(None) };
            let (is_last, code, is_masked) = (first & 0x80 != 0, first & 15, second & 0x80 != 0);
            if first & 0x70 != 0 { return bad("no extension was agreed on") }
            if is_masked == self.is_client { return bad(if is_masked { "a server does not mask what it sends" } else { "a client has to mask what it sends" }) }
            let (n, head) = match second & 0x7f {
                n @ 0..=125 => (n as u64, 2),
                126 => {
                    let Some(n) = all.get(2..4) else { return Ok(None) };
                    (u16::from_be_bytes(n.try_into().unwrap()) as u64, 4)
                }
                _ => {
                    let Some(n) = all.get(2..10) else { return Ok(None) };
                    (u64::from_be_bytes(n.try_into().unwrap()), 10)
                }
            };
            if code >= CLOSE && (!is_last || n > 125) { return bad("a control frame is short, and comes in one piece") }
            match code {
                0 if !self.is_open => return bad("nothing has begun that could go on"),
                TEXT | BINARY if self.is_open => return bad("the last message is not complete"),
                BINARY => return Err((1003, "only text messages are taken here")),
                0 | TEXT | CLOSE | PING | PONG => {}
                _ => return bad("nobody knows this kind of frame"),
            }
            if code < CLOSE && n > (self.most - self.message.len()) as u64 { return Err((1009, "the message is too long")) }
            let body = if is_masked { head + 4 } else { head };
            let end = body + n as usize;
            if all.len() < end { return Ok(None) }
            let mut rest = vec![];
            let to = if code < CLOSE { &mut self.message } else { &mut rest };
            let start = to.len();
            to.extend(&all[body..end]);
            if is_masked { for (i, b) in to[start..].iter_mut().enumerate() { *b ^= all[head + i % 4] } }
            self.at += end;
            if end > LONG { self.came = self.came.split_off(std::mem::take(&mut self.at)) }
            match code {
                PING => {
                    let pong = frame(PONG, &rest);
                    self.pongs.extend(if self.is_client { masked(&pong) } else { pong });
                }
                PONG => {}
                CLOSE => {
                    if rest.is_empty() { return Ok(Some(News::Goodbye(frame(CLOSE, b"")))) }
                    if rest.len() == 1 { return bad("a reason to close has two bytes") }
                    let why = u16::from_be_bytes([rest[0], rest[1]]);
                    if !matches!(why, 1000..=1003 | 1007..=1014 | 3000..=4999) { return bad("nobody knows this reason to close") }
                    if std::str::from_utf8(&rest[2..]).is_err() { return Err((1007, "this is no text in UTF-8")) }
                    return Ok(Some(News::Goodbye(close(why, ""))));
                }
                _ => {
                    self.is_open = !is_last;
                    if !is_last { continue }
                    let text = String::from_utf8(std::mem::take(&mut self.message)).map_err(|_| (1007, "this is no text in UTF-8"))?;
                    return Ok(Some(News::Text(text)));
                }
            }
        }
    }
}

/// A frame as a client has to send it: mixed with bytes nobody can guess, so that no program
/// can make it look like something else to what is in between.
pub fn masked(frame: &[u8]) -> Vec<u8> {
    let head = match frame[1] { 126 => 4, 127 => 10, _ => 2 };
    let mask = (system::random_int(0, u32::MAX as i64) as u32).to_ne_bytes();
    let mut out = Vec::with_capacity(frame.len() + 4);
    out.extend(&frame[..head]);
    out[1] |= 0x80;
    out.extend(mask);
    out.extend(frame[head..].iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    out
}

/// Shows that this server read the key, and speaks WebSocket.
pub fn accept(key: &str) -> String {
    bytes::base64(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()))
}

/// A key is 16 bytes in Base64.
pub fn is_key(s: &str) -> bool {
    s.len() == 24 && s.ends_with("==") && s[..22].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// Long broken for secrets, but this one only has to be the same on both sides.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut all = data.to_vec();
    all.push(0x80);
    while all.len() % 64 != 56 { all.push(0) }
    all.extend((data.len() as u64 * 8).to_be_bytes());
    for block in all.chunks(64) {
        let mut w = [0u32; 80];
        for (i, b) in block.chunks(4).enumerate() { w[i] = u32::from_be_bytes(b.try_into().unwrap()) }
        for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1) }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => (b & c | !b & d, 0x5a827999),
                1 => (b ^ c ^ d, 0x6ed9eba1),
                2 => (b & c | b & d | c & d, 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (h, x) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(x) }
    }
    let mut out = [0; 20];
    for (o, h) in out.chunks_mut(4).zip(h) { o.copy_from_slice(&h.to_be_bytes()) }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame as a client sends it.
    fn sent(first: u8, data: &[u8]) -> Vec<u8> {
        let mut out = frame(0, data);
        out[0] = first;
        out[1] |= 0x80;
        let at = out.len() - data.len();
        out.splice(at..at, [1, 2, 3, 4]);
        for (i, b) in out[at + 4..].iter_mut().enumerate() { *b ^= [1, 2, 3, 4][i % 4] }
        out
    }

    fn read(all: &[u8], piece: usize) -> Vec<News> {
        let mut r = Reader::new(vec![], 70_000, false);
        let mut out = vec![];
        for p in all.chunks(piece) {
            r.add(p);
            while let Some(n) = r.next() { out.push(n) }
        }
        out
    }

    #[test]
    fn answers_the_key() {
        assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert!(is_key("dGhlIHNhbXBsZSBub25jZQ=="));
        assert!(!is_key("dGhlIHNhbXBsZSBub25jZQ") && !is_key("dGhlIHNhbXBsZSBub25j\r\n=="));
        let hex = |d: &[u8]| sha1(d).map(|b| format!("{b:02x}")).concat();
        assert_eq!(hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(&[b'a'; 200]), "e61cfffe0d9195a525fc6cf06ca2d77119c24a40");
    }

    #[test]
    fn texts_can_come_in_pieces() {
        let long = "é".repeat(33_000);
        // The second text is cut in the middle of a letter, with a ping in between.
        let all = [
            sent(0x81, b"hi"), sent(0x01, b"a\xc3"), sent(0x89, b"?"), sent(0x00, b""), sent(0x8a, b"x"), sent(0x80, b"\xa9"), sent(0x81, long.as_bytes()),
            sent(0x81, &[b'x'; 200]), sent(0x88, b"\x03\xe8bye"), sent(0x81, b"late"),
        ].concat();
        let want = vec![
            News::Text("hi".into()), News::Reply(vec![0x8a, 1, b'?']), News::Text("aé".into()), News::Text(long), News::Text("x".repeat(200)),
            News::Goodbye(vec![0x88, 2, 3, 0xe8]),
        ];
        for piece in [1, 2, 3, 7, 1000, all.len()] { assert!(read(&all, piece) == want, "pieces of {piece}") }
    }

    #[test]
    fn a_client_masks_and_a_server_does_not() {
        for n in [0, 5, 125, 126, 70_000] {
            let said = "x".repeat(n);
            let mut client = Reader::new(text(&said), MOST, true);
            assert!(client.next() == Some(News::Text(said.clone())) && client.next().is_none());
            let mut server = Reader::new(masked(&text(&said)), MOST, false);
            assert!(server.next() == Some(News::Text(said)) && server.next().is_none());
        }
        assert!(matches!(Reader::new(masked(&text("a")), MOST, true).next(), Some(News::Mistake(_))));
    }

    #[test]
    fn answers_many_pings_at_once() {
        let mut all: Vec<u8> = (0..1000u32).flat_map(|i| sent(0x89, &i.to_le_bytes())).collect();
        all.extend(sent(0x81, b"hi"));
        all.extend(sent(0x88, b""));
        let pongs: Vec<u8> = (0..1000u32).flat_map(|i| frame(PONG, &i.to_le_bytes())).collect();
        assert_eq!(read(&all, all.len()), [News::Reply(pongs), News::Text("hi".into()), News::Goodbye(frame(CLOSE, b""))]);
        // A client masks each of them.
        let mut client = Reader::new([ping(), ping()].concat(), MOST, true);
        let Some(News::Reply(pongs)) = client.next() else { panic!("no reply") };
        assert_eq!(read(&pongs, 1), []);
        assert_eq!((pongs.len(), client.next()), (12, None));
    }

    #[test]
    fn gives_memory_back() {
        let mut r = Reader::new(vec![], MOST, false);
        for _ in 0..3 {
            let long = [sent(0x81, &vec![b'x'; 3_000_000]), sent(0x81, b"hi")].concat();
            for piece in long[..long.len() - 1].chunks(50_000) { r.add(piece) }
            assert!(matches!(r.next(), Some(News::Text(_))) && r.next().is_none());
            assert!(r.came.capacity() < 2 * LONG && r.message.capacity() == 0);
            r.add(&long[long.len() - 1..]);
            assert_eq!(r.next(), Some(News::Text("hi".into())));
        }
    }

    #[test]
    fn refuses_what_is_wrong() {
        for (code, all) in [
            (1002, sent(0xc1, b"a")),
            (1002, frame(TEXT, b"a")),
            (1002, sent(0x80, b"a")),
            (1002, [sent(0x01, b"a"), sent(0x81, b"b")].concat()),
            (1002, sent(0x83, b"a")),
            (1002, sent(0x09, b"a")),
            (1002, sent(0x89, &[0; 126])),
            (1002, sent(0x88, b"\x03")),
            (1002, sent(0x88, b"\x03\xed")),
            (1003, sent(0x82, b"a")),
            (1007, sent(0x81, b"\xff")),
            (1007, sent(0x88, b"\x03\xe8\xff")),
            (1009, sent(0x81, &[b'a'; 70_001])),
            (1009, [sent(0x01, &[b'a'; 69_999]), sent(0x80, b"ab")].concat()),
            (1009, vec![0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]),
        ] {
            let got = read(&all, all.len());
            let [News::Mistake(m)] = &got[..] else { panic!("{code}: {got:?}") };
            assert_eq!(u16::from_be_bytes([m[2], m[3]]), code);
        }
    }

    #[test]
    fn nothing_makes_it_crash() {
        let good = [sent(0x01, b"hello"), sent(0x89, b"?"), sent(0x80, &[b'x'; 300]), sent(0x88, b"\x03\xe8")].concat();
        let mut n = 1u64;
        let mut next = move |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            (n % most as u64) as usize
        };
        for _ in 0..50_000 {
            let mut all = good.clone();
            for _ in 0..1 + next(4) {
                let i = next(all.len());
                all[i] = next(256) as u8;
            }
            read(&all, 1 + next(40));
        }
    }
}
