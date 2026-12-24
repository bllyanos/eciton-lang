//! JSON, as RFC 8259 has it.

use crate::rt::actors::with_room;
use crate::rt::data::{too_big, too_deep, Bad, Data, DEEPEST};
use crate::rt::values::show_float;
use std::borrow::Cow;
use std::fmt::Write;

struct Parser<'a> {
    source: &'a str,
    at: usize,
    depth: usize,
    /// Leaves numbers as they are written, unless they are an Int.
    keeps_digits: bool,
}

type Read<T> = Result<T, Bad>;

pub fn parse(source: &str) -> Read<Data<'_>> {
    parse_with(source, false)
}

/// The same for a type that is known, which may have a better place for a number than a Float.
pub fn parse_exactly(source: &str) -> Read<Data<'_>> {
    parse_with(source, true)
}

fn parse_with(source: &str, keeps_digits: bool) -> Read<Data<'_>> {
    let mut p = Parser { source, at: if source.starts_with('\u{feff}') { 3 } else { 0 }, depth: 0, keeps_digits };
    let data = p.value()?;
    p.blank();
    if p.at < source.len() { return p.bad("nothing more can stand here") }
    Ok(data)
}

/// Puts two halves of a character in UTF-16 together. next gives what is written after the first.
pub fn character(code: u32, next: impl FnOnce() -> Option<u32>) -> Option<char> {
    if (0xd800..0xdc00).contains(&code) {
        let low = next().filter(|n| (0xdc00..0xe000).contains(n))?;
        return char::from_u32(0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00));
    }
    char::from_u32(code)
}

impl<'a> Parser<'a> {
    fn bad<T>(&self, message: impl Into<String>) -> Read<T> {
        Err(Bad { at: self.at, message: message.into() })
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.at).copied()
    }

    fn blank(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) { self.at += 1 }
    }

    /// Says what was wanted, and what is there.
    fn wanted<T>(&self, what: &str) -> Read<T> {
        match self.source[self.at..].chars().next() {
            Some(c) => self.bad(format!("expected {what}, got `{}`", c.escape_debug())),
            None => self.bad(format!("expected {what}, but the text ends here")),
        }
    }

    fn value(&mut self) -> Read<Data<'a>> {
        self.blank();
        let rest = &self.source[self.at..];
        for (word, data) in [("null", Data::Null), ("true", Data::Bool(true)), ("false", Data::Bool(false))] {
            if rest.starts_with(word) {
                self.at += word.len();
                return Ok(data);
            }
        }
        match self.peek() {
            Some(b'"') => Ok(Data::Text(self.text()?)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(open @ (b'[' | b'{')) => {
                if self.depth == DEEPEST { return self.bad(too_deep()) }
                self.at += 1;
                self.depth += 1;
                let data = with_room(|| if open == b'[' { self.list() } else { self.map() })?;
                self.depth -= 1;
                Ok(data)
            }
            _ => self.wanted("a value"),
        }
    }

    /// Goes on to the next item. Gives false at the end.
    fn more(&mut self, first: bool, end: u8) -> Read<bool> {
        self.blank();
        match self.peek() {
            Some(c) if c == end => self.at += 1,
            _ if first => return Ok(true),
            Some(b',') => {
                self.at += 1;
                self.blank();
                if self.peek() == Some(end) { return self.bad("there is a comma too many before this") }
                return Ok(true);
            }
            _ => return self.wanted(&format!("`,` or `{}`", end as char)),
        }
        Ok(false)
    }

    fn list(&mut self) -> Read<Data<'a>> {
        let mut all = vec![];
        while self.more(all.is_empty(), b']')? { all.push(self.value()?) }
        Ok(Data::List(all))
    }

    fn map(&mut self) -> Read<Data<'a>> {
        let mut all = vec![];
        while self.more(all.is_empty(), b'}')? {
            if self.peek() != Some(b'"') { return self.wanted("a key in double quotes") }
            let key = self.text()?;
            self.blank();
            if self.peek() != Some(b':') { return self.wanted("`:`") }
            self.at += 1;
            all.push((key, self.value()?));
        }
        Ok(Data::Map(all))
    }

    fn digits(&mut self) -> Read<()> {
        if !matches!(self.peek(), Some(b'0'..=b'9')) { return self.wanted("a digit") }
        while matches!(self.peek(), Some(b'0'..=b'9')) { self.at += 1 }
        Ok(())
    }

    fn number(&mut self) -> Read<Data<'a>> {
        let start = self.at;
        if self.peek() == Some(b'-') { self.at += 1 }
        let first = self.at;
        self.digits()?;
        if self.source.as_bytes()[first] == b'0' && self.at > first + 1 {
            self.at = first;
            return self.bad("a number does not start with 0");
        }
        let mut is_whole = true;
        if self.peek() == Some(b'.') {
            is_whole = false;
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_whole = false;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) { self.at += 1 }
            self.digits()?;
        }
        let digits = &self.source[start..self.at];
        let problem = |message| Err(Bad { at: start, message });
        if self.keeps_digits { return Ok(digits.parse().ok().filter(|_| is_whole).map_or(Data::Digits(digits.into()), Data::Int)) }
        if is_whole { return digits.parse().map(Data::Int).or_else(|_| problem(too_big(digits))) }
        match digits.parse::<f64>().unwrap() {
            x if x.is_finite() => Ok(Data::Float(x)),
            _ => problem(format!("{digits} does not fit in a Float")),
        }
    }

    fn text(&mut self) -> Read<Cow<'a, str>> {
        let open = self.at;
        self.at += 1;
        let mut out = Cow::Borrowed("");
        loop {
            let start = self.at;
            while !matches!(self.peek(), None | Some(b'"' | b'\\' | 0..32)) { self.at += 1 }
            let part = &self.source[start..self.at];
            if out.is_empty() { out = Cow::Borrowed(part) } else { out.to_mut().push_str(part) }
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    let c = self.escape()?;
                    out.to_mut().push(c);
                }
                Some(_) => return self.bad("a line break or another control character in a text is written with a backslash, like `\\n`"),
                None => return Err(Bad { at: open, message: "this text has no closing quote".into() }),
            }
        }
    }

    fn escape(&mut self) -> Read<char> {
        let c = self.source.as_bytes().get(self.at + 1).copied();
        let plain = match c {
            Some(c @ (b'"' | b'\\' | b'/')) => c as char,
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                let found = self.code(self.at).and_then(|code| character(code, || self.code(self.at + 6)));
                let Some(c) = found else { return self.bad("`\\u` needs the four digits of a character, or two of them for one above ffff") };
                self.at += if c as u32 > 0xffff { 12 } else { 6 };
                return Ok(c);
            }
            _ => return self.bad("a backslash stands before one of \" \\ / b f n r t u"),
        };
        self.at += 2;
        Ok(plain)
    }

    /// The number in a `\u0041` at a position.
    fn code(&self, at: usize) -> Option<u32> {
        let digits = self.source.as_bytes().get(at..at + 6)?.strip_prefix(b"\\u")?;
        if !digits.iter().all(u8::is_ascii_hexdigit) { return None }
        u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()
    }
}

/// Writes data, on one line or with an indentation.
pub fn write(data: &Data, indent: Option<usize>, out: &mut String) -> Result<(), String> {
    let inner = indent.map(|n| n + 2);
    let line = |to: Option<usize>, out: &mut String| if let Some(n) = to {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', n));
    };
    match data {
        Data::Null => out.push_str("null"),
        Data::Bool(b) => write!(out, "{b}").unwrap(),
        Data::Int(n) => write!(out, "{n}").unwrap(),
        Data::Float(x) if !x.is_finite() => {
            let mut s = String::new();
            show_float(*x, &mut s);
            return Err(format!("JSON has no way to write the number {s}"));
        }
        Data::Float(x) => show_float(*x, out),
        Data::Digits(s) => out.push_str(s),
        Data::Text(s) => crate::rt::values::quote(s, out),
        Data::Bytes(_) => unreachable!("bytes are refused before"),
        Data::List(all) if all.is_empty() => out.push_str("[]"),
        Data::Map(all) if all.is_empty() => out.push_str("{}"),
        Data::List(all) => {
            out.push('[');
            for (i, x) in all.iter().enumerate() {
                if i > 0 { out.push(',') }
                line(inner, out);
                with_room(|| write(x, inner, out))?;
            }
            line(indent, out);
            out.push(']');
        }
        Data::Map(all) => {
            out.push('{');
            for (i, (key, x)) in all.iter().enumerate() {
                if i > 0 { out.push(',') }
                line(inner, out);
                crate::rt::values::quote(key, out);
                out.push_str(if indent.is_some() { ": " } else { ":" });
                with_room(|| write(x, inner, out))?;
            }
            line(indent, out);
            out.push('}');
        }
    }
    Ok(())
}
