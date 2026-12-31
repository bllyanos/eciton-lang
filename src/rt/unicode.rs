//! How wide a text is in a terminal, and one way to write what can be written in several.

use crate::rt::unicode_data::{CLASSES, PARTS, WIDTHS};
use std::collections::HashMap;
use std::sync::LazyLock;

fn of(all: &[(u32, u32, u8)], c: char) -> Option<u8> {
    let i = all.partition_point(|r| r.1 < c as u32);
    all.get(i).filter(|r| r.0 <= c as u32).map(|r| r.2)
}

const JOINER: char = '\u{200d}';
/// Asks for the emoji of a sign that is also a letter, like ❤.
const AS_EMOJI: char = '\u{fe0f}';

/// Goes on through a text, and knows how many columns it has taken.
#[derive(Default)]
struct Columns {
    count: usize,
    last: usize,
    is_joined: bool,
}

impl Columns {
    /// Whether this belongs to the sign before, and how much wider it gets.
    fn next(&self, c: char) -> (bool, usize) {
        if c == AS_EMOJI { return (true, (self.last == 1) as usize) }
        let width = if (' '..='~').contains(&c) { 1 } else if c < ' ' || c == '\x7f' { 0 } else { of(WIDTHS, c).unwrap_or(1) as usize };
        if width == 0 { return (true, 0) }
        // A family is several people in one, and a hand has a colour of its own.
        if self.last == 2 && (self.is_joined && width == 2 || ('\u{1f3fb}'..='\u{1f3ff}').contains(&c)) { return (true, 0) }
        (false, width)
    }

    fn add(&mut self, c: char, (belongs, width): (bool, usize)) {
        self.count += width;
        self.last = if belongs { self.last + width } else { width };
        self.is_joined = c == JOINER;
    }
}

/// So many columns a text takes in a terminal.
pub fn width(s: &str) -> usize {
    if s.bytes().all(|b| (b' '..=b'~').contains(&b)) { return s.len() }
    let mut columns = Columns::default();
    for c in s.chars() { columns.add(c, columns.next(c)) }
    columns.count
}

/// The longest start of a text that fits into so many columns. No sign is cut in half.
pub fn fitting(s: &str, most: usize) -> &str {
    let mut columns = Columns::default();
    let mut end = 0; // where the last whole sign ended
    for (i, c) in s.char_indices() {
        let next = columns.next(c);
        if !next.0 { end = i }
        if columns.count + next.1 > most { return &s[..end] }
        columns.add(c, next);
    }
    s
}

type Pair = (char, char);
/// What a character is made of, and what two of them make.
static TABLES: LazyLock<(HashMap<char, (char, Option<char>)>, HashMap<Pair, char>)> = LazyLock::new(|| {
    let char = |c| char::from_u32(c).unwrap();
    let apart = PARTS.iter().map(|&(c, a, b, _)| (char(c), (char(a), (b != 0).then(|| char(b))))).collect();
    let whole = PARTS.iter().filter(|p| p.2 != 0 && p.3).map(|&(c, a, b, _)| ((char(a), char(b)), char(c))).collect();
    (apart, whole)
});

// Korean syllables are worked out, as there are 11,172 of them.
const S: u32 = 0xac00;
const L: u32 = 0x1100;
const V: u32 = 0x1161;
const T: u32 = 0x11a7;

fn take_apart(c: char, out: &mut Vec<(char, u8)>) {
    let n = (c as u32).wrapping_sub(S);
    if n < 11_172 {
        let part = |c| (char::from_u32(c).unwrap(), 0);
        out.extend([part(L + n / 588), part(V + n % 588 / 28)]);
        if n % 28 > 0 { out.push(part(T + n % 28)) }
        return;
    }
    match TABLES.0.get(&c) {
        Some(&(a, b)) => {
            take_apart(a, out);
            if let Some(b) = b { take_apart(b, out) }
        }
        None => out.push((c, of(CLASSES, c).unwrap_or(0))),
    }
}

fn together(a: char, b: char) -> Option<char> {
    let (x, y) = (a as u32, b as u32);
    if (L..L + 19).contains(&x) && (V..V + 21).contains(&y) { return char::from_u32(S + ((x - L) * 21 + y - V) * 28) }
    if (S..S + 11_172).contains(&x) && (x - S).is_multiple_of(28) && (T + 1..T + 28).contains(&y) { return char::from_u32(x + y - T) }
    TABLES.1.get(&(a, b)).copied()
}

/// The form NFC of Unicode (UAX #15): with as few characters as possible, and marks in one order.
pub fn normalized(s: &str) -> String {
    // Nothing before U+0300 changes.
    if s.chars().all(|c| c < '\u{300}') { return s.into() }
    let mut all = vec![];
    s.chars().for_each(|c| take_apart(c, &mut all));
    for marks in all.split_mut(|c| c.1 == 0) { marks.sort_by_key(|c| c.1) }
    let mut out: Vec<(char, u8)> = Vec::with_capacity(all.len());
    let mut start: Option<usize> = None; // the letter that marks can still join
    for (c, class) in all {
        if let Some(i) = start {
            let before = out.last().unwrap().1;
            let is_free = i == out.len() - 1 || before != 0 && before < class;
            if is_free && let Some(one) = together(out[i].0, c) {
                out[i].0 = one;
                continue;
            }
        }
        if class == 0 { start = Some(out.len()) }
        out.push((c, class));
    }
    out.into_iter().map(|c| c.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_what_a_terminal_shows() {
        for (s, want) in [("", 0), ("tea", 3), ("Zoë", 3), ("e\u{301}", 1), ("茶", 2), ("お茶です", 8), ("한국", 4), ("👍", 2), ("👍🏽", 2), ("👩‍👩‍👧", 2), ("🇮🇩", 2), ("❤️", 2), ("❤", 1), ("a\tb\n", 2), ("ไทย", 3), ("｡", 1), ("─│", 2)] {
            assert_eq!(width(s), want, "{s:?}");
            assert_eq!(fitting(s, want), s);
        }
        assert_eq!((fitting("お茶", 3), fitting("a👩‍👩‍👧b", 2), fitting("a👩‍👩‍👧b", 3), fitting("e\u{301}e", 1), fitting("❤️", 1), fitting("ab", 0)), ("お", "a", "a👩‍👩‍👧", "e\u{301}", "", ""));
    }

    #[test]
    fn writes_the_same_in_one_way() {
        for (s, want) in [("e\u{301}", "é"), ("é", "é"), ("\u{212b}", "Å"), ("q\u{307}\u{323}", "q\u{323}\u{307}"), ("\u{1100}\u{1161}\u{11a8}", "각"), ("각", "각"), ("\u{958}", "\u{915}\u{93c}"), ("a\u{315}\u{300}\u{5ae}\u{300}b", "\u{e0}\u{5ae}\u{300}\u{315}b"), ("ế", "ế"), ("\u{301}a", "\u{301}a")] {
            assert_eq!(normalized(s), want, "{s:?}");
            assert_eq!(normalized(want), want);
        }
    }
}
