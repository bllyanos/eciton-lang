//! Gzip as in RFC 1951 and RFC 1952, both ways, whole or piece by piece. It knows nothing about HTTP.
//!
//! Packing looks for text that was there before, up to 32 KB back, and gives often used letters short codes.
//! Between two pieces only the end of what came before is kept, so somebody who waits for the next one
//! takes `KEPT` bytes and no tables. Unpacking takes any bytes, never gives more than it is asked for at
//! once, and keeps `WINDOW` bytes of that.

use std::cell::RefCell;

/// So far back a text can be found again.
const WINDOW: usize = 1 << 15;
/// And so much is kept between two pieces.
const KEPT: usize = 8 * 1024;
const LEAST: usize = 3;
const LONGEST: usize = 258;
/// So many places are looked at for the longest match, and one this long is good enough.
const TRIES: usize = 16;
const GOOD: usize = 32;
/// A match this long is taken without a look at the next place.
const SURE: usize = 16;
/// Three letters from further back take more than they save.
const FAR: usize = 4096;
/// A block has so many letters and matches, and then the codes are made anew.
const BLOCK: usize = 1 << 15;
/// The most that can stand in a block without any codes.
const PLAIN: usize = 65_535;

pub const HEAD: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
const END: usize = 256;
/// The order in which the lengths of the codes for lengths are written.
const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

const LENGTHS: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0),
];
const DISTANCES: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

// ---- the sum that is at the end

const SUMS: [[u32; 256]; 8] = {
    let mut all = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let (mut c, mut k) = (i as u32, 0);
        while k < 8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
            k += 1;
        }
        all[0][i] = c;
        i += 1;
    }
    let mut i = 0;
    while i < 256 {
        let mut t = 1;
        while t < 8 {
            all[t][i] = all[t - 1][i] >> 8 ^ all[0][(all[t - 1][i] & 255) as usize];
            t += 1;
        }
        i += 1;
    }
    all
};

/// The sum at the end of a gzip, which a zip has too.
pub fn sum(before: u32, data: &[u8]) -> u32 {
    let mut c = !before;
    let (eights, rest) = data.as_chunks::<8>();
    for e in eights {
        let x = u64::from_le_bytes(*e) ^ c as u64;
        c = (0..8).fold(0, |c, i| c ^ SUMS[7 - i][(x >> (8 * i) & 255) as usize]);
    }
    !rest.iter().fold(c, |c, b| c >> 8 ^ SUMS[0][((c ^ *b as u32) & 255) as usize])
}

// ---- codes: how many bits each symbol has

/// The best lengths for symbols that are there so often, but none has more than `most` bits.
fn lengths_for(counts: &[u32], most: usize) -> Vec<u8> {
    let mut out = vec![0u8; counts.len()];
    let mut used: Vec<(u32, u16)> = counts.iter().enumerate().filter(|c| *c.1 > 0).map(|(s, c)| (*c, s as u16)).collect();
    used.sort_unstable();
    if used.len() < 2 {
        // Every code has a bit, and some readers want two of them.
        let one = used.first().map_or(0, |u| u.1 as usize);
        out[one] = 1;
        out[if one == 0 { 1 } else { 0 }] = 1;
        return out;
    }
    // Two of the rarest become one, until there is one left. Those that were made are in order by themselves.
    let n = used.len();
    let mut made: Vec<u64> = Vec::with_capacity(n);
    let mut parent = vec![0usize; 2 * n - 1];
    let (mut leaf, mut inner) = (0, 0);
    for new in 0..n - 1 {
        let mut weight = 0;
        for _ in 0..2 {
            let is_leaf = leaf < n && (inner >= made.len() || used[leaf].0 as u64 <= made[inner]);
            let (at, w) = if is_leaf { (leaf, used[leaf].0 as u64) } else { (n + inner, made[inner]) };
            if is_leaf { leaf += 1 } else { inner += 1 }
            parent[at] = n + new;
            weight += w;
        }
        made.push(weight);
    }
    let mut depth = vec![0usize; 2 * n - 1];
    let mut many = [0usize; 16]; // symbols with so many bits
    for at in (0..2 * n - 2).rev() {
        depth[at] = depth[parent[at]] + 1;
        if at < n { many[depth[at].min(most)] += 1 }
    }
    // Those that were cut short take too much room, so others have to get longer.
    let mut room: usize = (1..=most).map(|b| many[b] << (most - b)).sum();
    while room > 1 << most {
        many[most] -= 1;
        let b = (1..most).rev().find(|b| many[*b] > 0).unwrap();
        many[b] -= 1;
        many[b + 1] += 2;
        room -= 1;
    }
    let mut symbols = used.iter();
    for bits in (1..=most).rev() {
        for _ in 0..many[bits] { out[symbols.next().unwrap().1 as usize] = bits as u8 }
    }
    out
}

/// The codes that belong to such lengths, with their first bit last, as they are written.
fn codes_of(lengths: &[u8]) -> Vec<u16> {
    let mut next = first_codes(lengths);
    lengths.iter().map(|n| {
        let code = next[*n as usize];
        next[*n as usize] += 1;
        if *n == 0 { 0 } else { ((code as u16).reverse_bits()) >> (16 - n) }
    }).collect()
}

fn first_codes(lengths: &[u8]) -> [u32; 16] {
    let mut many = [0u32; 16];
    for n in lengths { many[*n as usize] += 1 }
    many[0] = 0;
    let mut next = [0u32; 16];
    for b in 1..16 { next[b] = (next[b - 1] + many[b - 1]) << 1 }
    next
}

fn fixed_lengths() -> Vec<u8> {
    (0..288).map(|s| match s { 0..144 => 8, 144..256 => 9, 256..280 => 7, _ => 8 }).collect()
}

fn length_symbol(n: usize) -> usize {
    if n == LONGEST { return 28 }
    let n = n - 3;
    if n < 8 { return n }
    let bits = n.ilog2() as usize;
    4 * (bits - 1) + (n >> (bits - 2) & 3)
}

fn distance_symbol(d: usize) -> usize {
    let d = d - 1;
    if d < 4 { return d }
    let bits = d.ilog2() as usize;
    2 * bits + (d >> (bits - 1) & 1)
}

// ---- packing

struct Bits {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    /// At most 32 of them at once.
    fn put(&mut self, bits: u32, n: u32) {
        self.held |= (bits as u64) << self.count;
        self.count += n;
        if self.count >= 32 {
            self.out.extend((self.held as u32).to_le_bytes());
            self.held >>= 32;
            self.count -= 32;
        }
    }

    /// Goes on with a whole byte.
    fn align(&mut self) {
        while self.count > 0 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count = self.count.saturating_sub(8);
        }
    }
}

/// What it takes to find something again. Every thread has one, and nothing stays in there.
#[derive(Default)]
struct Finder {
    heads: Vec<u32>, // the last place of each hash, counted from 1
    before: Vec<u32>, // and for each place the one before it with the same
    shift: u32,
}

impl Finder {
    fn begin(&mut self, size: usize) {
        let bits = (size.max(2).ilog2() + 1).clamp(9, 15);
        self.shift = 32 - bits;
        self.heads.clear();
        self.heads.resize(1 << bits, 0);
        if self.before.len() < size.min(WINDOW) { self.before.resize(size.min(WINDOW).next_power_of_two(), 0) }
    }

    /// Remembers a place, and gives the last one like it.
    fn add(&mut self, data: &[u8], at: usize) -> usize {
        let three = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], 0]);
        let head = &mut self.heads[(three.wrapping_mul(0x9e37_79b1) >> self.shift) as usize];
        let last = std::mem::replace(head, at as u32 + 1);
        let mask = self.before.len() - 1;
        self.before[at & mask] = last;
        last as usize
    }

    /// The longest text from before that is also here, if it is longer than `than`: its length and how far
    /// back it is.
    fn find(&self, data: &[u8], at: usize, mut last: usize, than: usize) -> (usize, usize) {
        let here = &data[at..data.len().min(at + LONGEST)];
        let mask = self.before.len() - 1;
        let (mut best, mut back) = (than, 0);
        for _ in 0..TRIES {
            // Places are counted from 1 there.
            let Some(there) = last.checked_sub(1).filter(|t| at - t <= WINDOW && best < here.len()) else { break };
            if data[there + best] == here[best] {
                let n = same(&data[there..], here);
                if n > best {
                    (best, back) = (n, at - there);
                    if n >= GOOD { break }
                }
            }
            let next = self.before[there & mask] as usize;
            // It belongs to a newer place already.
            if next >= last { break }
            last = next;
        }
        if back == 0 || best == LEAST && back > FAR { (0, 0) } else { (best, back) }
    }
}

/// How long both are the same. The first is at least as long.
fn same(a: &[u8], b: &[u8]) -> usize {
    let mut n = 0;
    while let (Some(x), Some(y)) = (a.get(n..n + 8), b.get(n..n + 8)) {
        let x = u64::from_le_bytes(x.try_into().unwrap()) ^ u64::from_le_bytes(y.try_into().unwrap());
        if x != 0 { return n + x.trailing_zeros() as usize / 8 }
        n += 8;
    }
    n + b[n..].iter().zip(&a[n..]).take_while(|(x, y)| x == y).count()
}

/// Letters and matches of one block: a match has its length above and how far back it is below.
struct Block {
    all: Vec<u32>,
    letters: Vec<u32>, // how often each is there
    distances: Vec<u32>,
    from: usize,
}

impl Block {
    fn new(from: usize) -> Block { Block { all: vec![], letters: vec![0; 286], distances: vec![0; 30], from } }

    fn letter(&mut self, b: u8) {
        self.all.push(b as u32);
        self.letters[b as usize] += 1;
    }

    fn again(&mut self, n: usize, back: usize) {
        self.all.push((n as u32) << 16 | back as u32);
        self.letters[257 + length_symbol(n)] += 1;
        self.distances[distance_symbol(back)] += 1;
    }

    /// Writes it in the shortest way. `data` is what it stands for.
    fn write(&mut self, to: &mut Bits, data: &[u8], is_last: bool) {
        self.letters[END] = 1;
        let more: usize = self.letters[257..].iter().zip(LENGTHS).chain(self.distances.iter().zip(DISTANCES)).map(|(c, (_, bits))| *c as usize * bits as usize).sum();
        let cost = |counts: &[u32], lengths: &[u8]| counts.iter().zip(lengths).map(|(c, n)| *c as usize * *n as usize).sum::<usize>();
        let (mut letters, mut distances) = (lengths_for(&self.letters, 15), lengths_for(&self.distances, 15));
        let head = Lengths::new(&letters, &distances);
        let own = head.cost() + cost(&self.letters, &letters) + cost(&self.distances, &distances) + more;
        let usual = cost(&self.letters, &fixed_lengths()) + 5 * self.distances.iter().sum::<u32>() as usize + more;
        let plain = 8 * data.len() + 40 * (data.len() / PLAIN + 1);
        if plain <= own.min(usual) { return write_plain(to, data, is_last) }
        to.put(is_last as u32, 1);
        if usual <= own {
            to.put(1, 2);
            (letters, distances) = (fixed_lengths(), vec![5; 30]);
        } else {
            to.put(2, 2);
            head.write(to);
        }
        let (codes, places) = (codes_of(&letters), codes_of(&distances));
        for one in &self.all {
            let (n, back) = ((one >> 16) as usize, (one & 0xffff) as usize);
            if n == 0 {
                to.put(codes[back] as u32, letters[back] as u32);
                continue;
            }
            let s = length_symbol(n);
            to.put(codes[257 + s] as u32, letters[257 + s] as u32);
            to.put(n as u32 - LENGTHS[s].0 as u32, LENGTHS[s].1 as u32);
            let s = distance_symbol(back);
            to.put(places[s] as u32, distances[s] as u32);
            to.put(back as u32 - DISTANCES[s].0 as u32, DISTANCES[s].1 as u32);
        }
        to.put(codes[END] as u32, letters[END] as u32);
    }
}

fn write_plain(to: &mut Bits, data: &[u8], is_last: bool) {
    let mut parts = data.chunks(PLAIN).peekable();
    loop {
        let part = parts.next().unwrap_or(b"");
        let ends = parts.peek().is_none();
        to.put((ends && is_last) as u32, 3);
        to.align();
        to.out.extend((part.len() as u16).to_le_bytes());
        to.out.extend((!part.len() as u16).to_le_bytes());
        to.out.extend(part);
        if ends { return }
    }
}

/// The lengths of the codes of a block, as they stand before it.
struct Lengths {
    letters: usize,
    distances: usize,
    /// A length or a repetition, and what is behind it with so many bits.
    all: Vec<(usize, u32, u32)>,
    lengths: Vec<u8>,
    count: usize,
}

impl Lengths {
    fn new(letters: &[u8], distances: &[u8]) -> Lengths {
        let used = |all: &[u8], least: usize| all.iter().rposition(|n| *n > 0).map_or(0, |i| i + 1).max(least);
        let (letters, distances) = (&letters[..used(letters, 257)], &distances[..used(distances, 1)]);
        let both = [letters, distances].concat();
        let mut all = vec![];
        for run in both.chunk_by(|a, b| a == b) {
            let (n, mut left) = (run[0], run.len());
            if n > 0 {
                all.push((n as usize, 0, 0));
                left -= 1;
            }
            while left > 0 {
                let (one, some) = match (n, left) {
                    (0, 11..) => ((18, left.min(138) as u32 - 11, 7), left.min(138)),
                    (0, 3..) => ((17, left as u32 - 3, 3), left),
                    (1.., 3..) => ((16, left.min(6) as u32 - 3, 2), left.min(6)),
                    _ => ((n as usize, 0, 0), 1),
                };
                all.push(one);
                left -= some;
            }
        }
        let mut counts = [0; 19];
        for one in &all { counts[one.0] += 1 }
        let lengths = lengths_for(&counts, 7);
        let count = ORDER.iter().rposition(|i| lengths[*i] > 0).unwrap_or(0).max(3) + 1;
        Lengths { letters: letters.len(), distances: distances.len(), all, lengths, count }
    }

    fn cost(&self) -> usize {
        17 + 3 * self.count + self.all.iter().map(|one| self.lengths[one.0] as usize + one.2 as usize).sum::<usize>()
    }

    fn write(&self, to: &mut Bits) {
        to.put(self.letters as u32 - 257, 5);
        to.put(self.distances as u32 - 1, 5);
        to.put(self.count as u32 - 4, 4);
        for i in &ORDER[..self.count] { to.put(self.lengths[*i] as u32, 3) }
        let codes = codes_of(&self.lengths);
        for (s, more, bits) in &self.all {
            to.put(codes[*s] as u32, self.lengths[*s] as u32);
            to.put(*more, *bits);
        }
    }
}

/// Packs what stands behind `from`. What is before that was packed already, and can be found again.
fn squeeze(finder: &mut Finder, to: &mut Bits, data: &[u8], from: usize, is_last: bool) {
    finder.begin(data.len());
    // The last two letters begin nothing that is long enough.
    let last = data.len().saturating_sub(LEAST - 1);
    for at in 0..from.min(last) { finder.add(data, at); }
    let mut block = Block::new(from);
    let mut at = from;
    let mut ready = None; // what was found here already
    while at < data.len() {
        let (n, back) = ready.take().unwrap_or_else(|| if at < last { let l = finder.add(data, at); finder.find(data, at, l, LEAST - 1) } else { (0, 0) });
        if n == 0 {
            block.letter(data[at]);
            at += 1;
        } else {
            let mut done = at + 1;
            // Something longer may begin at the next letter.
            if n < SURE && done < last {
                let l = finder.add(data, done);
                let next = finder.find(data, done, l, n);
                done += 1;
                if next.0 > n {
                    block.letter(data[at]);
                    at += 1;
                    ready = Some(next);
                    continue;
                }
            }
            block.again(n, back);
            for p in done..(at + n).min(last) { finder.add(data, p); }
            at += n;
        }
        if block.all.len() >= BLOCK && at < data.len() {
            block.write(to, &data[block.from..at], false);
            block = Block::new(at);
        }
    }
    if is_last || at > block.from { block.write(to, &data[block.from..at], is_last) }
}

/// Not inlined, for the reason that stands at `heap::heap`.
#[inline(never)]
fn with_finder(f: impl FnOnce(&mut Finder)) {
    thread_local! { static FINDER: RefCell<Finder> = RefCell::new(Finder::default()) }
    FINDER.with_borrow_mut(f)
}

/// All of it at once.
pub fn pack(data: &[u8]) -> Vec<u8> {
    let mut to = Bits { out: Vec::with_capacity(64 + data.len() / 3), held: 0, count: 0 };
    to.out.extend(HEAD);
    // Places are counted with 32 bits.
    let mut parts = data.chunks(1 << 30).peekable();
    loop {
        let part = parts.next().unwrap_or(b"");
        let is_last = parts.peek().is_none();
        with_finder(|f| squeeze(f, &mut to, part, 0, is_last));
        if is_last { break }
    }
    to.align();
    to.out.extend(sum(0, data).to_le_bytes());
    to.out.extend((data.len() as u32).to_le_bytes());
    to.out
}

/// Without the head and the sum of a gzip, as zlib, zip and PNG have it inside.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut all = pack(data);
    all.truncate(all.len() - 8);
    all.drain(..HEAD.len());
    all
}

/// What is known between two pieces, as bytes: the sum, the size and the end of what there was so far.
/// Nothing of it is an empty one.
pub fn pack_more(known: &[u8], piece: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut to = Bits { out: vec![], held: 0, count: 0 };
    if known.is_empty() { to.out.extend(HEAD) }
    let (before, tail) = known.split_at(known.len().min(8));
    let number = |at: usize| before.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let (before, size) = (number(0), number(4));
    if !piece.is_empty() {
        let data = [tail, piece].concat();
        with_finder(|f| squeeze(f, &mut to, &data, tail.len(), false));
        // An empty block without codes ends with a whole byte, so the other side can read all of it.
        write_plain(&mut to, b"", false);
    }
    let size = size.wrapping_add(piece.len() as u32);
    let mut known = [sum(before, piece).to_le_bytes(), size.to_le_bytes()].concat();
    let rest = KEPT.saturating_sub(piece.len());
    known.extend(&tail[tail.len().saturating_sub(rest)..]);
    known.extend(&piece[piece.len().saturating_sub(KEPT)..]);
    (known, to.out)
}

/// What comes behind the last piece.
pub fn pack_end(known: &[u8]) -> Vec<u8> {
    let mut to = Bits { out: vec![], held: 0, count: 0 };
    Block::new(0).write(&mut to, b"", true);
    to.align();
    to.out.extend(&known[..8]);
    to.out
}

// ---- unpacking

/// So many bits are looked up at once. Longer codes are rare.
const QUICK: u32 = 10;

struct Codes {
    /// By the next bits: the symbol above, and how many bits it has below. 0 is a longer one, or none.
    quick: Vec<u16>,
    many: [u16; 16],
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> Option<Codes> {
        let mut many = [0u16; 16];
        for n in lengths { many[*n as usize] += 1 }
        many[0] = 0;
        let mut left = 1i32;
        for n in &many[1..] { left = (left << 1) - *n as i32; if left < 0 { return None } }
        // One symbol alone has a bit that says nothing. Everything else has to use every code.
        if left > 0 && many[2..].iter().any(|n| *n > 0) { return None }
        let codes = codes_of(lengths);
        let mut quick = vec![0; 1 << QUICK];
        for (s, n) in lengths.iter().enumerate().filter(|(_, n)| (1..=QUICK as u8).contains(*n)) {
            for i in (codes[s] as usize..1 << QUICK).step_by(1 << n) { quick[i] = (s as u16) << 4 | *n as u16 }
        }
        let symbols = (1..16).flat_map(|b| lengths.iter().enumerate().filter(move |(_, n)| **n == b).map(|(s, _)| s as u16)).collect();
        Some(Codes { quick, many, symbols })
    }
}

/// Why it does not go on.
enum Stop {
    /// More has to come first.
    Short,
    Wrong,
}

/// What came, bit by bit.
struct Coming<'a> {
    data: &'a [u8],
    at: usize,
    held: u64,
    count: u32,
}

impl Coming<'_> {
    fn fill(&mut self) {
        while self.count <= 56 && self.at < self.data.len() {
            self.held |= (self.data[self.at] as u64) << self.count;
            self.at += 1;
            self.count += 8;
        }
    }

    fn take(&mut self, n: u32) -> Result<u32, Stop> {
        if self.count < n { self.fill() }
        if self.count < n { return Err(Stop::Short) }
        let found = self.held & ((1 << n) - 1);
        self.held >>= n;
        self.count -= n;
        Ok(found as u32)
    }

    fn symbol(&mut self, codes: &Codes) -> Result<usize, Stop> {
        if self.count < 15 { self.fill() }
        let found = codes.quick[self.held as usize & ((1 << QUICK) - 1)];
        let n = (found & 15) as u32;
        if n > 0 {
            self.take(n)?;
            return Ok((found >> 4) as usize);
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for b in 1..16 {
            if self.count < b { return Err(Stop::Short) }
            code |= (self.held >> (b - 1) & 1) as i32;
            let many = codes.many[b as usize] as i32;
            if code - first < many {
                self.take(b)?;
                return Ok(codes.symbols[(index + code - first) as usize] as usize);
            }
            index += many;
            first = (first + many) << 1;
            code <<= 1;
        }
        Err(Stop::Wrong)
    }

    /// Back to the start of a byte.
    fn align(&mut self) {
        self.held >>= self.count % 8;
        self.count -= self.count % 8;
    }

    /// The place of the next bit.
    fn place(&self) -> usize { self.at * 8 - self.count as usize }
}

enum Stage {
    Head,
    Block,
    Plain(usize),
    Coded(Box<(Codes, Codes)>),
    Tail,
}

pub struct Unpacker {
    came: Vec<u8>,
    bit: usize, // where it goes on in there
    stage: Stage,
    is_last: bool,
    /// What was given out, as far as it can be needed again, and what was not yet.
    out: Vec<u8>,
    given: usize,
    sum: u32,
    size: u32,
    /// Without a sum at the end. What follows is not read.
    is_raw: bool,
}

/// Everything that is only read as a whole is shorter.
const MOST_PART: usize = 1 << 17;
const BROKEN: &str = "this is no gzip, or a part of it is broken";
pub const SHORT: &str = "the end of the gzip is missing";

impl Unpacker {
    pub fn new() -> Unpacker {
        Unpacker { came: vec![], bit: 0, stage: Stage::Head, is_last: false, out: vec![], given: 0, sum: 0, size: 0, is_raw: false }
    }

    pub fn add(&mut self, data: &[u8]) {
        self.came.drain(..self.bit / 8);
        self.bit %= 8;
        self.came.extend(data);
    }

    /// Whether it could end here.
    pub fn is_done(&self) -> bool { matches!(self.stage, Stage::Head) && self.size == 0 && self.bit == 8 * self.came.len() && self.is_last }

    /// Whether nothing came at all.
    pub fn is_new(&self) -> bool { matches!(self.stage, Stage::Head) && !self.is_last && self.came.is_empty() }

    /// What comes next, with not much more than `most` bytes. If it is nothing, there has to be more first.
    pub fn next(&mut self, most: usize) -> Result<Vec<u8>, &'static str> {
        self.out.drain(..self.given.saturating_sub(WINDOW));
        self.given = self.given.min(WINDOW);
        let came = std::mem::take(&mut self.came);
        let found = self.go_on(&came, self.given + most);
        self.came = came;
        let new = self.out[self.given..].to_vec();
        self.given = self.out.len();
        match found {
            Err(Stop::Wrong) => Err(BROKEN),
            // Only a name that never ends is so long.
            Err(Stop::Short) if !self.is_raw && self.came.len() - self.bit / 8 > MOST_PART => Err(BROKEN),
            _ => Ok(new),
        }
    }

    fn go_on(&mut self, came: &[u8], full: usize) -> Result<(), Stop> {
        let mut from = Coming { data: came, at: self.bit / 8, held: 0, count: 0 };
        from.take(self.bit as u32 % 8)?;
        while self.out.len() < full {
            self.step(&mut from, full)?;
            self.bit = from.place();
        }
        Ok(())
    }

    /// Goes on by a part that is there as a whole. If it is not, nothing happened.
    fn step(&mut self, from: &mut Coming, full: usize) -> Result<(), Stop> {
        match &mut self.stage {
            Stage::Head => {
                if from.count == 0 && from.at == from.data.len() { return Err(Stop::Short) }
                read_head(from)?;
                (self.stage, self.sum, self.size, self.is_last) = (Stage::Block, 0, 0, false);
                // Nothing leads back from here.
                self.out.drain(..self.given);
                self.given = 0;
            }
            Stage::Block if self.is_last => {
                from.align();
                self.stage = Stage::Tail;
            }
            Stage::Block => {
                let is_last = from.take(1)? == 1;
                self.stage = match from.take(2)? {
                    0 => {
                        from.align();
                        let (n, not) = (from.take(16)?, from.take(16)?);
                        if n != !not & 0xffff { return Err(Stop::Wrong) }
                        Stage::Plain(n as usize)
                    }
                    1 => Stage::Coded(Box::new((Codes::new(&fixed_lengths()).unwrap(), Codes::new(&[5; 32]).unwrap()))),
                    2 => Stage::Coded(Box::new(read_codes(from)?)),
                    _ => return Err(Stop::Wrong),
                };
                self.is_last = is_last;
            }
            Stage::Plain(0) => self.stage = Stage::Block,
            Stage::Plain(left) => {
                // The bits that are held are whole bytes, and go back.
                from.at -= from.count as usize / 8;
                (from.held, from.count) = (0, 0);
                let n = (*left).min(from.data.len() - from.at).min(full - self.out.len());
                if n == 0 { return Err(Stop::Short) }
                let start = self.out.len();
                self.out.extend(&from.data[from.at..from.at + n]);
                from.at += n;
                *left -= n;
                self.count(start);
            }
            Stage::Coded(codes) => {
                let start = self.out.len();
                let found = loop {
                    if self.out.len() >= full { break Ok(false) }
                    self.bit = from.place();
                    match read_one(from, codes, &mut self.out) {
                        Ok(true) => {}
                        found => break found,
                    }
                };
                // What was read of it counts, also if the rest is not here yet.
                self.count(start);
                found?;
                // It did not stop because there was enough, so it was the end of the block.
                if self.out.len() < full { self.stage = Stage::Block }
            }
            Stage::Tail if self.is_raw => return Err(Stop::Short),
            Stage::Tail => {
                let (low, high, size) = (from.take(16)?, from.take(16)?, from.take(16)? | from.take(16)? << 16);
                if low | high << 16 != self.sum || size != self.size { return Err(Stop::Wrong) }
                (self.stage, self.size) = (Stage::Head, 0);
            }
        }
        Ok(())
    }

    fn count(&mut self, start: usize) {
        self.sum = sum(self.sum, &self.out[start..]);
        self.size = self.size.wrapping_add((self.out.len() - start) as u32);
    }
}

/// A letter or a match. False is the end of the block.
fn read_one(from: &mut Coming, (letters, places): &(Codes, Codes), out: &mut Vec<u8>) -> Result<bool, Stop> {
    let s = from.symbol(letters)?;
    if s < END { out.push(s as u8) }
    if s <= END { return Ok(s < END) }
    let (n, bits) = *LENGTHS.get(s - 257).ok_or(Stop::Wrong)?;
    let n = n as usize + from.take(bits as u32)? as usize;
    let s = from.symbol(places)?;
    let (back, bits) = *DISTANCES.get(s).ok_or(Stop::Wrong)?;
    let back = back as usize + from.take(bits as u32)? as usize;
    let start = out.len().checked_sub(back).ok_or(Stop::Wrong)?;
    if back >= n { out.extend_from_within(start..start + n) } else { for i in start..start + n { out.push(out[i]) } }
    Ok(true)
}

fn read_codes(from: &mut Coming) -> Result<(Codes, Codes), Stop> {
    let (letters, places, count) = (from.take(5)? as usize + 257, from.take(5)? as usize + 1, from.take(4)? as usize + 4);
    if letters > 286 || places > 30 { return Err(Stop::Wrong) }
    let mut lengths = [0; 19];
    for i in &ORDER[..count] { lengths[*i] = from.take(3)? as u8 }
    let codes = Codes::new(&lengths).ok_or(Stop::Wrong)?;
    let mut all: Vec<u8> = vec![];
    while all.len() < letters + places {
        let (n, times) = match from.symbol(&codes)? {
            16 => (*all.last().ok_or(Stop::Wrong)?, 3 + from.take(2)?),
            17 => (0, 3 + from.take(3)?),
            18 => (0, 11 + from.take(7)?),
            n => (n as u8, 1),
        };
        all.extend(std::iter::repeat_n(n, times as usize));
    }
    if all.len() > letters + places || all[END] == 0 { return Err(Stop::Wrong) }
    Codes::new(&all[..letters]).zip(Codes::new(&all[letters..])).ok_or(Stop::Wrong)
}

/// The head of a file, which can have a name and a comment.
fn read_head(from: &mut Coming) -> Result<(), Stop> {
    if from.take(8)? != 0x1f { return Err(Stop::Wrong) }
    if from.take(16)? != 0x088b { return Err(Stop::Wrong) }
    let flags = from.take(8)?;
    if flags & 0xe0 != 0 { return Err(Stop::Wrong) }
    for _ in 0..6 { from.take(8)?; }
    if flags & 4 != 0 { for _ in 0..from.take(16)? { from.take(8)?; } }
    for flag in [8, 16] {
        if flags & flag != 0 { while from.take(8)? != 0 {} }
    }
    if flags & 2 != 0 { from.take(16)?; }
    Ok(())
}

/// All of it at once. `Err` if that is more than `most` bytes.
pub fn unpack(data: &[u8], most: usize) -> Result<Vec<u8>, String> {
    let mut from = Unpacker::new();
    from.add(data);
    let mut out = vec![];
    loop {
        let new = from.next((most - out.len()).saturating_add(1).min(1 << 20))?;
        if new.is_empty() { return if from.is_done() { Ok(out) } else { Err(SHORT.into()) } }
        if new.len() > most - out.len() { return Err(format!("there are more than {most} bytes in this gzip")) }
        out.extend(new);
    }
}

/// The other direction of `deflate`.
pub fn inflate(data: &[u8], most: usize) -> Result<Vec<u8>, String> {
    let mut from = Unpacker::new();
    from.is_raw = true;
    from.add(&HEAD);
    from.add(data);
    let mut out = vec![];
    loop {
        let new = from.next((most - out.len()).saturating_add(1).min(1 << 20)).map_err(|_| "this data is not compressed with DEFLATE, or a part of it is broken")?;
        if new.is_empty() { return if matches!(from.stage, Stage::Tail) { Ok(out) } else { Err("the end of the compressed data is missing".into()) } }
        if new.len() > most - out.len() { return Err(format!("there are more than {most} bytes in this data")) }
        out.extend(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    struct Chance(u64);

    impl Chance {
        fn next(&mut self, most: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as usize % most
        }

        /// Anything between noise and the same letter all the time, with parts that come again.
        fn data(&mut self, size: usize) -> Vec<u8> {
            let (letters, repeats) = (1 + self.next(256), self.next(4));
            let mut out: Vec<u8> = vec![];
            while out.len() < size {
                if repeats > 0 && out.len() > 300 && self.next(4) < repeats {
                    let n = 1 + self.next(300);
                    let from = self.next(out.len() - n);
                    out.extend_from_within(from..from + n);
                } else {
                    // Some letters are much rarer than others.
                    for _ in 0..1 + self.next(20) { let most = 1 + self.next(letters); out.push(self.next(most) as u8) }
                }
            }
            out.truncate(size);
            out
        }
    }

    fn inputs() -> Vec<Vec<u8>> {
        let mut chance = Chance(7);
        let mut all: Vec<Vec<u8>> = vec![vec![], b"a".into(), b"ab".into(), b"abc".into(), vec![b'a'; 100_000], (0..=255).collect(), include_bytes!("gzip.rs").into(), include_bytes!("../../context.md").into()];
        for size in [3, 10, 257, 258, 259, 1000, 32_767, 32_768, 32_769, 65_535, 65_536, 70_000, 300_000] { for _ in 0..4 { all.push(chance.data(size)) } }
        // Powers of two give codes that are too long, so they have to be cut.
        all.push((0..20u8).flat_map(|b| vec![b; 1 << b]).collect::<Vec<_>>().chunks(3).rev().flatten().copied().collect());
        all
    }

    fn pieces(data: &[u8], each: usize) -> Result<Vec<u8>, &'static str> {
        let (mut from, mut out) = (Unpacker::new(), vec![]);
        for piece in data.chunks(each) {
            from.add(piece);
            loop {
                let new = from.next(5000)?;
                if new.is_empty() { break }
                assert!(new.len() < 5000 + LONGEST);
                out.extend(new);
            }
        }
        if from.is_done() { Ok(out) } else { Err(SHORT) }
    }

    /// Asks the program of the same name. None if there is none here.
    fn gzip(how: &[&str], data: &[u8]) -> Option<Vec<u8>> {
        let mut run = Command::new("gzip").args(how).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let mut to = run.stdin.take().unwrap();
        let data = data.to_vec();
        std::thread::spawn(move || to.write_all(&data));
        let done = run.wait_with_output().unwrap();
        assert!(done.status.success());
        Some(done.stdout)
    }

    #[test]
    fn what_is_packed_comes_out_again() {
        for data in inputs() {
            let packed = pack(&data);
            assert!(packed.len() <= data.len() + 40 + data.len() / 5000, "{} of {}", packed.len(), data.len());
            assert!(unpack(&packed, data.len()).as_deref() == Ok(&data[..]));
            assert!(pieces(&packed, 1 + data.len() / 50).as_deref() == Ok(&data[..]));
            let mut raw = deflate(&data);
            assert!(inflate(&raw, data.len()).as_deref() == Ok(&data[..]));
            assert!(inflate(&raw[..raw.len() - 1], data.len()).is_err());
            assert!(data.is_empty() || inflate(&raw, data.len() - 1).is_err());
            // What follows does not matter, however much it is.
            raw.extend(vec![7; 200_000]);
            assert!(inflate(&raw, data.len()).as_deref() == Ok(&data[..]));
            if let Some(theirs) = gzip(&["-dc"], &packed) { assert!(theirs == data, "gzip reads something else") }
            for level in ["-1", "-6"] {
                let Some(theirs) = gzip(&[level, "-c"], &data) else { continue };
                assert!(unpack(&theirs, data.len()).as_deref() == Ok(&data[..]));
                assert!(pieces(&theirs, 1000).as_deref() == Ok(&data[..]));
                assert!(level == "-6" || packed.len() < theirs.len() * 11 / 10 + 50, "{} and not {}", packed.len(), theirs.len());
            }
        }
    }

    #[test]
    fn pieces_can_be_read_as_they_come() {
        let mut chance = Chance(3);
        for data in inputs() {
            let (mut known, mut all, mut rest) = (vec![], vec![], &data[..]);
            let (mut from, mut out) = (Unpacker::new(), vec![]);
            while !rest.is_empty() {
                let n = (1 + chance.next(3 * KEPT)).min(rest.len());
                let (next, packed) = pack_more(&known, &rest[..n]);
                known = next;
                assert!(known.len() <= 8 + KEPT);
                from.add(&packed);
                all.extend(packed);
                loop {
                    let new = from.next(1 << 20).unwrap();
                    if new.is_empty() { break }
                    out.extend(new);
                }
                rest = &rest[n..];
                assert!(out == data[..data.len() - rest.len()], "a piece is not there yet");
            }
            if known.is_empty() { (known, all) = pack_more(&known, b"") }
            all.extend(pack_end(&known));
            assert!(unpack(&all, data.len()).as_deref() == Ok(&data[..]));
            if let Some(theirs) = gzip(&["-dc"], &all) { assert!(theirs == data) }
        }
    }

    #[test]
    fn knows_what_is_wrong() {
        let data = b"hello hello hello hello, how are you?";
        let good = pack(data);
        for n in 0..good.len() { assert_eq!(unpack(&good[..n], 100), Err(SHORT.into())) }
        assert_eq!(unpack(&good, data.len() - 1), Err("there are more than 36 bytes in this gzip".into()));
        // Two of them are one, and something else behind it is not.
        assert_eq!(unpack(&[&good[..], &good].concat(), 100).unwrap(), [&data[..], data].concat());
        assert_eq!(unpack(&[&good[..], b"x"].concat(), 100), Err(BROKEN.into()));
        for (at, b) in [(0, 0), (2, 7), (3, 0xe0), (good.len() - 1, 1), (good.len() - 5, 0)] {
            let mut bad = good.clone();
            bad[at] = b;
            assert_eq!(unpack(&bad, 100), Err(BROKEN.into()));
        }
        // With a name, a comment and more.
        let mut named = [&HEAD[..3], &[31], &HEAD[4..], &[2, 0, 1, 2], b"name\0comment\0", &[0, 0], &good[10..]].concat();
        assert_eq!(unpack(&named, 100).unwrap(), data);
        named.splice(16..17, vec![b'x'; MOST_PART + 100]);
        assert!(pieces(&named[..MOST_PART + 50], 1000).is_err());
    }

    #[test]
    fn a_bomb_does_not_go_off() {
        let bomb = pack(&vec![0; 50_000_000]);
        assert!(bomb.len() < 60_000);
        assert!(unpack(&bomb, 1_000_000).is_err());
        let mut from = Unpacker::new();
        from.add(&bomb);
        assert!(from.next(1000).unwrap().len() < 1000 + LONGEST);
        assert!(from.out.capacity() < 100_000);
    }

    #[test]
    fn nothing_makes_it_crash() {
        let mut chance = Chance(9);
        let good: Vec<_> = (0..20).map(|_| { let data = chance.data(3000); pack(&data) }).collect();
        for _ in 0..20_000 {
            let mut bytes = good[chance.next(good.len())].clone();
            for _ in 0..1 + chance.next(5) {
                let at = 10 + chance.next(bytes.len() - 10);
                bytes[at] = chance.next(256) as u8;
            }
            let whole = unpack(&bytes, 100_000);
            let each = 1 + chance.next(500);
            assert_eq!(pieces(&bytes, each).is_ok(), whole.is_ok());
        }
    }

    /// `cargo test --release gzip::tests::speed -- --ignored --nocapture` shows how fast it is.
    #[test]
    #[ignore]
    fn speed() {
        let source = include_bytes!("actors.rs");
        let json: Vec<u8> = (0..20_000).flat_map(|i| format!("{{\"id\":{i},\"name\":\"User {}\",\"is_active\":{}}},", i * 7919 % 10_007, i % 3 == 0).into_bytes()).collect();
        for (name, data) in [("source", &source[..]), ("json", &json), ("1 KB of json", &json[..1000]), ("10 KB of json", &json[..10_000])] {
            let times = 20_000_000 / data.len().max(1000);
            let start = std::time::Instant::now();
            for _ in 0..times { std::hint::black_box(pack(data)); }
            let each = start.elapsed() / times as u32;
            let packed = pack(data);
            let start = std::time::Instant::now();
            for _ in 0..times { std::hint::black_box(unpack(&packed, data.len()).unwrap()); }
            let back = start.elapsed() / times as u32;
            let theirs = gzip(&["-6", "-c"], data).map_or(0, |t| t.len());
            println!("{name}: {} to {} bytes (gzip -6: {theirs}), {each:?} ({:.0} MB/s), and back {back:?} ({:.0} MB/s)", data.len(), packed.len(), data.len() as f64 / each.as_secs_f64() / 1e6, data.len() as f64 / back.as_secs_f64() / 1e6);
        }
    }
}
