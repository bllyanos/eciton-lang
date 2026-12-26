//! HPACK (RFC 7541): how HTTP/2 writes headers. Both sides keep a table of those that were there
//! before, so most of them take one byte.

use std::collections::VecDeque;

/// What a table may hold, counted as the RFC does. More would be memory for every connection.
const MOST: usize = 4096;
/// So much every entry counts besides its texts.
const EACH: usize = 32;

/// Something that is no HPACK. Afterwards nobody knows what is in the table, so the connection is lost.
#[derive(Debug, PartialEq)]
pub struct Broken;

type Res<T> = Result<T, Broken>;

/// These are in every table from the start.
const FIXED: [(&str, &str); 61] = [
    (":authority", ""), (":method", "GET"), (":method", "POST"), (":path", "/"), (":path", "/index.html"), (":scheme", "http"), (":scheme", "https"),
    (":status", "200"), (":status", "204"), (":status", "206"), (":status", "304"), (":status", "400"), (":status", "404"), (":status", "500"),
    ("accept-charset", ""), ("accept-encoding", "gzip, deflate"), ("accept-language", ""), ("accept-ranges", ""), ("accept", ""),
    ("access-control-allow-origin", ""), ("age", ""), ("allow", ""), ("authorization", ""), ("cache-control", ""), ("content-disposition", ""),
    ("content-encoding", ""), ("content-language", ""), ("content-length", ""), ("content-location", ""), ("content-range", ""), ("content-type", ""),
    ("cookie", ""), ("date", ""), ("etag", ""), ("expect", ""), ("expires", ""), ("from", ""), ("host", ""), ("if-match", ""), ("if-modified-since", ""),
    ("if-none-match", ""), ("if-range", ""), ("if-unmodified-since", ""), ("last-modified", ""), ("link", ""), ("location", ""), ("max-forwards", ""),
    ("proxy-authenticate", ""), ("proxy-authorization", ""), ("range", ""), ("referer", ""), ("refresh", ""), ("retry-after", ""), ("server", ""),
    ("set-cookie", ""), ("strict-transport-security", ""), ("transfer-encoding", ""), ("user-agent", ""), ("vary", ""), ("via", ""), ("www-authenticate", ""),
];

struct Table {
    all: VecDeque<(Vec<u8>, Vec<u8>)>, // the newest first
    size: usize,
    most: usize,
}

impl Table {
    fn new() -> Table { Table { all: VecDeque::new(), size: 0, most: MOST } }

    /// What stands at this number, which begins with 1.
    fn get(&self, at: usize) -> Res<(&[u8], &[u8])> {
        match at.checked_sub(1).ok_or(Broken)? {
            i if i < FIXED.len() => Ok((FIXED[i].0.as_bytes(), FIXED[i].1.as_bytes())),
            i => self.all.get(i - FIXED.len()).map(|(n, v)| (&n[..], &v[..])).ok_or(Broken),
        }
    }

    fn add(&mut self, name: &[u8], value: &[u8]) {
        let size = name.len() + value.len() + EACH;
        self.shrink(self.most.saturating_sub(size));
        // One that is larger than the table only empties it.
        if size > self.most { return }
        self.size += size;
        self.all.push_front((name.into(), value.into()));
    }

    fn shrink(&mut self, to: usize) {
        while self.size > to {
            let (name, value) = self.all.pop_back().unwrap();
            self.size -= name.len() + value.len() + EACH;
        }
    }

    fn limit(&mut self, most: usize) {
        self.most = most;
        self.shrink(most);
    }
}

/// Reads what the other side writes.
pub struct Decoder(Table);

impl Decoder {
    pub fn new() -> Decoder { Decoder(Table::new()) }

    /// Gives every header of a block. A few bytes can stand for many large ones, so whoever takes them
    /// has to stop keeping them at some point, but never stops reading: the table has to stay right.
    pub fn read(&mut self, mut block: &[u8], mut give: impl FnMut(&[u8], &[u8])) -> Res<()> {
        let from = &mut block;
        let mut is_start = true;
        while let Some(&first) = from.first() {
            if first & 0xe0 == 0x20 {
                let most = number(from, 5)?;
                if !is_start || most > MOST { return Err(Broken) }
                self.0.limit(most);
                continue;
            }
            is_start = false;
            if first & 0x80 != 0 {
                let (name, value) = self.0.get(number(from, 7)?)?;
                give(name, value);
                continue;
            }
            let is_kept = first & 0x40 != 0;
            let name = match number(from, if is_kept { 6 } else { 4 })? {
                0 => text(from)?,
                at => self.0.get(at)?.0.into(),
            };
            let value = text(from)?;
            give(&name, &value);
            if is_kept { self.0.add(&name, &value) }
        }
        Ok(())
    }
}

/// A number whose first bits stand in the rest of a byte.
fn number(from: &mut &[u8], bits: u32) -> Res<usize> {
    let mut next = || from.split_off_first().copied().ok_or(Broken);
    let most = (1usize << bits) - 1;
    let mut n = next()? as usize & most;
    if n < most { return Ok(n) }
    for shift in [0, 7, 14, 21] {
        let b = next()? as usize;
        n += (b & 0x7f) << shift;
        if b & 0x80 == 0 { return Ok(n) }
    }
    Err(Broken) // nothing here is that large
}

fn text(from: &mut &[u8]) -> Res<Vec<u8>> {
    let is_packed = from.first().ok_or(Broken)? & 0x80 != 0;
    let n = number(from, 7)?;
    let data = from.split_off(..n).ok_or(Broken)?;
    if is_packed { unpacked(data) } else { Ok(data.into()) }
}

/// How many bits stand for each byte, and for the end. Codes of the same length follow each other in
/// the order of the bytes, so nothing else has to be known.
const BITS: [u8; 257] = [
    13, 23, 28, 28, 28, 28, 28, 28, 28, 24, 30, 28, 28, 30, 28, 28, 28, 28, 28, 28, 28, 28, 30, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    6, 10, 10, 12, 13, 6, 8, 11, 10, 10, 8, 11, 8, 6, 6, 6, 5, 5, 5, 6, 6, 6, 6, 6, 6, 6, 7, 8, 15, 6, 12, 10,
    13, 6, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 8, 7, 8, 13, 19, 13, 14, 6,
    15, 5, 6, 5, 6, 5, 6, 6, 6, 5, 7, 7, 6, 6, 6, 5, 6, 7, 6, 5, 5, 6, 7, 7, 7, 7, 7, 15, 11, 14, 13, 28,
    20, 22, 20, 20, 22, 22, 22, 23, 22, 23, 23, 23, 23, 23, 24, 23, 24, 24, 22, 23, 24, 23, 23, 23, 23, 21, 22, 23, 22, 23, 23, 24,
    22, 21, 20, 22, 22, 23, 23, 21, 23, 22, 22, 24, 21, 22, 23, 23, 21, 21, 22, 21, 23, 22, 23, 23, 20, 22, 22, 22, 23, 22, 22, 23,
    26, 26, 20, 19, 22, 23, 22, 25, 26, 26, 26, 27, 27, 26, 24, 25, 19, 21, 26, 27, 27, 26, 27, 24, 21, 21, 26, 26, 28, 27, 27, 27,
    20, 24, 20, 21, 22, 21, 21, 23, 22, 22, 25, 25, 24, 24, 26, 23, 26, 27, 26, 26, 27, 27, 27, 27, 27, 28, 27, 27, 27, 27, 27, 26,
    30,
];
const LONGEST: usize = 30;

struct Codes {
    bytes: [u16; 257],            // by length, and then by themselves
    ends: [u32; LONGEST + 1],     // the first code that is longer, with all 30 bits
    starts: [i32; LONGEST + 1],   // what has to be added to a code to find its byte
}

const CODES: Codes = {
    let mut c = Codes { bytes: [0; 257], ends: [0; LONGEST + 1], starts: [0; LONGEST + 1] };
    let (mut n, mut code, mut found) = (1, 0u32, 0);
    while n <= LONGEST {
        code <<= 1;
        c.starts[n] = found as i32 - code as i32;
        let mut b = 0;
        while b < 257 {
            if BITS[b] as usize == n {
                c.bytes[found] = b as u16;
                found += 1;
                code += 1;
            }
            b += 1;
        }
        c.ends[n] = code << (LONGEST - n);
        n += 1;
    }
    c
};

fn unpacked(data: &[u8]) -> Res<Vec<u8>> {
    static CODES: Codes = self::CODES;
    let mut out = Vec::with_capacity(data.len() * 8 / 5);
    let (mut bits, mut count) = (0u64, 0); // the last `count` bits are still to be read
    let mut rest = data.iter();
    loop {
        while count < LONGEST && let Some(b) = rest.next() {
            bits = bits << 8 | *b as u64;
            count += 8;
        }
        // Behind the end there are only ones, which is no byte.
        let next = if count < LONGEST { (bits << (LONGEST - count)) | ((1 << (LONGEST - count)) - 1) } else { bits >> (count - LONGEST) } as u32 & ((1 << LONGEST) - 1);
        let n = (5..=LONGEST).find(|n| next < CODES.ends[*n]).ok_or(Broken)?;
        if n > count {
            // What fills the last byte is less than one, and only ones.
            let is_filled = count < 8 && bits & ((1 << count) - 1) == (1 << count) - 1;
            return if is_filled { Ok(out) } else { Err(Broken) };
        }
        match CODES.bytes[((next >> (LONGEST - n)) as i32 + CODES.starts[n]) as usize] {
            256 => return Err(Broken),
            b => out.push(b as u8),
        }
        count -= n;
    }
}

/// Writes for the other side.
pub struct Encoder {
    table: Table,
    /// The table got another size, which the next block has to say: the smallest since the last one, and
    /// the one that it has now.
    news: Option<(usize, usize)>,
}

/// What is another one every time only pushes the others out of the table. And what is a secret does not
/// belong in there, as others could find it out by the size of an answer.
const FLEETING: [&str; 8] = ["content-length", "date", "etag", "last-modified", "location", "content-range", "set-cookie", "authorization"];

impl Encoder {
    pub fn new() -> Encoder { Encoder { table: Table::new(), news: None } }

    /// The other side says how much it keeps. More than usual would only be memory here.
    pub fn limit(&mut self, most: usize) {
        let most = most.min(MOST);
        if most != self.table.most {
            self.table.limit(most);
            self.news = Some((self.news.map_or(most, |n| n.0.min(most)), most));
        }
    }

    pub fn write(&mut self, name: &str, value: &str, out: &mut Vec<u8>) {
        if let Some((least, most)) = self.news.take() {
            if least < most { put_number(least, 5, 0x20, out) }
            put_number(most, 5, 0x20, out);
        }
        let kept = self.table.all.iter().map(|(n, v)| (&n[..], &v[..]));
        let all = FIXED.iter().map(|(n, v)| (n.as_bytes(), v.as_bytes())).chain(kept).zip(1..);
        let mut at = 0;
        for ((n, v), i) in all {
            if n != name.as_bytes() { continue }
            if v == value.as_bytes() { return put_number(i, 7, 0x80, out) }
            if at == 0 { at = i }
        }
        let is_kept = !FLEETING.contains(&name);
        if is_kept { put_number(at, 6, 0x40, out) } else { put_number(at, 4, 0x10, out) }
        if at == 0 { put_text(name, out) }
        put_text(value, out);
        if is_kept { self.table.add(name.as_bytes(), value.as_bytes()) }
    }
}

fn put_number(n: usize, bits: u32, first: u8, out: &mut Vec<u8>) {
    let most = (1usize << bits) - 1;
    if n < most { return out.push(first | n as u8) }
    out.push(first | most as u8);
    let mut n = n - most;
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

fn put_text(s: &str, out: &mut Vec<u8>) {
    put_number(s.len(), 7, 0, out);
    out.extend(s.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        let hex: Vec<u8> = hex.bytes().filter(|b| *b != b' ').collect();
        hex.chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect()
    }

    fn read(d: &mut Decoder, block: &[u8]) -> Res<String> {
        let mut out = String::new();
        d.read(block, |n, v| out += &format!("{}: {}\n", String::from_utf8_lossy(n), String::from_utf8_lossy(v)))?;
        Ok(out)
    }

    /// The examples of RFC 7541, appendix C.
    #[test]
    fn reads_what_the_rfc_shows() {
        let first = ":method: GET\n:scheme: http\n:path: /\n:authority: www.example.com\n";
        let requests = [first.to_string(), format!("{first}cache-control: no-cache\n"), ":method: GET\n:scheme: https\n:path: /index.html\n:authority: www.example.com\ncustom-key: custom-value\n".into()];
        for blocks in [
            ["8286 8441 0f77 7777 2e65 7861 6d70 6c65 2e63 6f6d", "8286 84be 5808 6e6f 2d63 6163 6865", "8287 85bf 400a 6375 7374 6f6d 2d6b 6579 0c63 7573 746f 6d2d 7661 6c75 65"],
            ["8286 8441 8cf1 e3c2 e5f2 3a6b a0ab 90f4 ff", "8286 84be 5886 a8eb 1064 9cbf", "8287 85bf 4088 25a8 49e9 5ba9 7d7f 8925 a849 e95b b8e8 b4bf"],
        ] {
            let mut d = Decoder::new();
            for (block, wanted) in blocks.iter().zip(&requests) { assert_eq!(read(&mut d, &bytes(block)).as_ref(), Ok(wanted)) }
            assert_eq!((d.0.size, d.0.all.len()), (164, 3));
        }
        // C.6: answers with a small table, whose old entries have to go.
        let mut d = Decoder::new();
        d.0.limit(256);
        let date = |s: u32| format!("cache-control: private\ndate: Mon, 21 Oct 2013 20:13:{s} GMT\nlocation: https://www.example.com\n");
        assert_eq!(read(&mut d, &bytes("4882 6402 5885 aec3 771a 4b61 96d0 7abe 9410 54d4 44a8 2005 9504 0b81 66e0 82a6 2d1b ff6e 919d 29ad 1718 63c7 8f0b 97c8 e9ae 82ae 43d3")), Ok(format!(":status: 302\n{}", date(21))));
        assert_eq!(read(&mut d, &bytes("4883 640e ffc1 c0bf")), Ok(format!(":status: 307\n{}", date(21))));
        assert_eq!(d.0.size, 222);
    }

    #[test]
    fn refuses_what_is_wrong() {
        for (what, block) in [
            ("number 0", "80"), ("nothing stands there", "be"), ("a name that is not there", "7f00 0161"), ("the end is missing", "0003 6161"), ("no value", "0001 61"),
            ("a number that never ends", "ffff ffff ffff ffff 00"), ("a table larger than agreed", "3fe2 1f"), ("a new size in the middle", "823f e11f"),
            ("the sign for the end", "0001 6184 ffff ffff"), ("a whole byte that fills nothing", "0001 6182 1fff"), ("filled with zeros", "0001 6181 18"),
        ] { assert_eq!(read(&mut Decoder::new(), &bytes(block)), Err(Broken), "{what}") }
        assert_eq!(read(&mut Decoder::new(), &bytes("3fe1 1f82")), Ok(":method: GET\n".into()));
    }

    #[test]
    fn unpacks_every_byte() {
        let (mut packed, mut left) = (vec![], (0u64, 0));
        for b in 0..256usize {
            let at = CODES.bytes.iter().position(|x| *x as usize == b).unwrap() as i32;
            let n = BITS[b] as usize;
            left = (left.0 << n | (at - CODES.starts[n]) as u64, left.1 + n);
            while left.1 >= 8 {
                left.1 -= 8;
                packed.push((left.0 >> left.1) as u8);
            }
        }
        if left.1 > 0 { packed.push((left.0 << (8 - left.1)) as u8 | ((1 << (8 - left.1)) - 1)) }
        assert_eq!(unpacked(&packed), Ok((0..=255).collect()));
    }

    #[test]
    fn writes_what_can_be_read() {
        let (mut e, mut d) = (Encoder::new(), Decoder::new());
        let mut sizes = vec![];
        for i in 0..200 {
            // The other side changes its mind now and then.
            if i % 50 == 20 { e.limit([0, 100, 4096, 1 << 30][i / 50]) }
            if i == 190 { e.limit(50); e.limit(1000) }
            let long = "x".repeat(i * 3);
            let all = [(":status", "200"), ("content-type", "text/html"), ("x-long", &*long), ("x-same", "é"), ("content-length", "5"), ("set-cookie", "secret")];
            let mut out = vec![];
            for (n, v) in all { e.write(n, v, &mut out) }
            sizes.push(out.len());
            assert_eq!(read(&mut d, &out), Ok(all.map(|(n, v)| format!("{n}: {v}\n")).concat()), "{i}");
            assert!(d.0.size <= MOST && d.0.size == e.table.size);
        }
        assert!(sizes[2] < 30, "{sizes:?}");
        assert!(!e.table.all.iter().any(|(n, _)| n == b"set-cookie"));
    }

    #[test]
    fn nothing_makes_it_crash() {
        let mut n = 88172645463325252u64;
        let mut d = Decoder::new();
        for _ in 0..200_000 {
            let mut block = vec![];
            for _ in 0..n % 20 {
                n ^= n << 13;
                n ^= n >> 7;
                n ^= n << 17;
                block.push(n as u8);
            }
            n = n.wrapping_mul(6364136223846793005).wrapping_add(1) | 1;
            if read(&mut d, &block).is_err() { d = Decoder::new() }
            assert!(d.0.size <= MOST);
        }
    }
}
