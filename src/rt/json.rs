//! JSON, as RFC 8259 has it.
//!
//! There are two ways between text and values. `parse` and `write` go through `Data`, and know what to
//! say about every mistake. `read_value` and `write_value` do it at once, several times as fast. They
//! give up where something is wrong, and then the first way finds out what.

use crate::rt::actors::with_room;
use crate::rt::actors::global;
use crate::rt::data::{self, too_big, too_deep, Bad, Data, DEEPEST};
use crate::rt::decimal::Decimal;
use crate::rt::heap::{keep, set, word};
use crate::rt::values::{base, plain, quote, release, shapes, show_float, shown, tag, ty, Form, Shape};
use crate::rt::{library::make, list, map, text};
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

    /// Goes over a word, if it is there.
    fn word(&mut self, word: &str) -> bool {
        let is_there = self.source.as_bytes()[self.at..].starts_with(word.as_bytes());
        if is_there { self.at += word.len() }
        is_there
    }

    fn value(&mut self) -> Read<Data<'a>> {
        self.blank();
        match self.peek() {
            Some(b'n') if self.word("null") => Ok(Data::Null),
            Some(b't') if self.word("true") => Ok(Data::Bool(true)),
            Some(b'f') if self.word("false") => Ok(Data::Bool(false)),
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
        let rest = &self.source[open + 1..];
        let n = plain(rest.as_bytes());
        self.at += 1 + n;
        // Most have nothing special in them.
        if rest.as_bytes().get(n) == Some(&b'"') {
            self.at += 1;
            return Ok(Cow::Borrowed(&rest[..n]));
        }
        let mut out = String::with_capacity(n * 2 + 16);
        out.push_str(&rest[..n]);
        loop {
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(Cow::Owned(out));
                }
                Some(b'\\') => out.push(self.escape()?),
                Some(_) => return self.bad("a line break or another control character in a string is written with a backslash, like `\\n`"),
                None => return Err(Bad { at: open, message: "this text has no closing quote".into() }),
            }
            let rest = &self.source[self.at..];
            let n = plain(rest.as_bytes());
            out.push_str(&rest[..n]);
            self.at += n;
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
        Data::Int(n) => write_int(*n, out),
        Data::Float(x) if !x.is_finite() => {
            let mut s = String::new();
            show_float(*x, &mut s);
            return Err(format!("JSON has no way to write the number {s}"));
        }
        Data::Float(x) => show_float(*x, out),
        Data::Digits(s) => out.push_str(s),
        Data::Text(s) => quote(s, out),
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
                quote(key, out);
                out.push_str(if indent.is_some() { ": " } else { ":" });
                with_room(|| write(x, inner, out))?;
            }
            line(indent, out);
            out.push('}');
        }
    }
    Ok(())
}

// ---- without `Data` in between

/// Reads a text right into a value of a type. None if anything is wrong with it. Numbers are read as
/// `parse_exactly` does if this is so, and else as `parse` does.
pub fn read_value(source: &str, t: usize, keeps_digits: bool) -> Option<i64> {
    let mut d = Direct { p: Parser { source, at: if source.starts_with('\u{feff}') { 3 } else { 0 }, depth: 0, keeps_digits }, made: vec![] };
    let w = d.value(t)?;
    d.p.blank();
    if d.p.at == source.len() { return Some(w) }
    let_go(w, t);
    None
}

struct Direct<'a> {
    p: Parser<'a>,
    /// The parts of lists and maps that are not complete yet.
    made: Vec<i64>,
}

fn let_go(w: i64, t: usize) {
    if ty(t).counted { release(w) }
}

/// The parts of the type `Json`.
#[derive(Clone, Copy)]
struct Tree {
    own: usize,
    list: usize,
    map: usize,
}

impl Tree {
    fn of(t: usize) -> Option<Tree> {
        data::is_json(t).then(|| Tree { own: t, list: shapes(t)[data::ARRAY].fields[0].1, map: shapes(t)[data::OBJECT].fields[0].1 })
    }
}

impl<'a> Direct<'a> {
    fn value(&mut self, t: usize) -> Option<i64> {
        let t = base(t);
        self.p.blank();
        let next = self.p.peek()?;
        match &ty(t).form {
            Form::Int => self.whole(),
            Form::Float => self.float().map(|x| x.to_bits() as i64),
            Form::Bool if next == b't' => self.p.word("true").then_some(1),
            Form::Bool if next == b'f' => self.p.word("false").then_some(0),
            Form::Text => self.text(),
            Form::List(item) if next == b'[' => self.inside(|d| d.list(t, |d| d.value(*item), *item)),
            Form::Map(key, value) if next == b'{' => self.inside(|d| d.map(t, *key, *value, |d| d.value(*value))),
            Form::Shapes { name, .. } if name == "Option" => {
                if next == b'n' { return self.p.word("null").then_some(2) } // None
                let v = with_room(|| self.value(shapes(t)[0].fields[0].1))?;
                Some(data::filled(t, 0, &[v]))
            }
            Form::Shapes { is_struct: true, shapes, .. } if next == b'{' && (1..=64).contains(&shapes[0].fields.len()) => self.inside(|d| d.fields(t, &shapes[0])),
            Form::Shapes { .. } if let Some(tree) = Tree::of(t) => self.tree(tree),
            _ => {
                let d = self.p.value().ok()?;
                data::fit_one(&d, t, data::JSON)
            }
        }
    }

    fn inside(&mut self, f: impl FnOnce(&mut Self) -> Option<i64>) -> Option<i64> {
        if self.p.depth == DEEPEST { return None }
        self.p.at += 1;
        self.p.depth += 1;
        let w = with_room(|| f(self))?;
        self.p.depth -= 1;
        Some(w)
    }

    /// Goes on to the next item. The first is there already if nothing stands before it.
    fn more(&mut self, first: bool, end: u8) -> Option<bool> {
        self.p.blank();
        match self.p.peek()? {
            c if c == end => {
                self.p.at += 1;
                Some(false)
            }
            _ if first => Some(true),
            b',' => {
                self.p.at += 1;
                self.p.blank();
                (self.p.peek()? != end).then_some(true)
            }
            _ => None,
        }
    }

    /// Fills `made`, and makes something of what is new in there. Each round adds as many values as
    /// there are types.
    fn gather(&mut self, end: u8, types: &[usize], mut one: impl FnMut(&mut Self) -> Option<()>, all: impl FnOnce(&[i64]) -> i64) -> Option<i64> {
        let from = self.made.len();
        let is_complete = loop {
            match self.more(self.made.len() == from, end) {
                Some(true) => if one(self).is_none() { break false },
                Some(false) => break true,
                None => break false,
            }
        };
        let out = if is_complete { Some(all(&self.made[from..])) } else {
            self.made[from..].iter().zip(types.iter().cycle()).for_each(|(w, t)| let_go(*w, *t));
            None
        };
        self.made.truncate(from);
        out
    }

    fn list(&mut self, t: usize, mut item: impl FnMut(&mut Self) -> Option<i64>, of: usize) -> Option<i64> {
        self.gather(b']', &[of], |d| {
            let w = item(d)?;
            d.made.push(w);
            Some(())
        }, |all| list::make(t, all))
    }

    fn map(&mut self, t: usize, key: usize, value: usize, mut item: impl FnMut(&mut Self) -> Option<i64>) -> Option<i64> {
        let is_text = matches!(ty(base(key)).form, Form::Text);
        self.gather(b'}', &[key, value], |d| {
            let name = d.key()?;
            let k = if is_text { text::make(&name) } else { data::fit_key_of(&name, base(key))? };
            // Together, so that there is never a key without a value.
            let Some(v) = item(d) else {
                let_go(k, key);
                return None;
            };
            d.made.extend([k, v]);
            Some(())
        }, |all| all.chunks_exact(2).fold(map::empty(t, all.len() / 2), |m, e| map::put(m, e[0], e[1])))
    }

    /// The name of a field, and the colon behind it.
    fn key(&mut self) -> Option<Cow<'a, str>> {
        if self.p.peek() != Some(b'"') { return None }
        let name = self.p.text().ok()?;
        self.p.blank();
        if self.p.peek() != Some(b':') { return None }
        self.p.at += 1;
        Some(name)
    }

    fn fields(&mut self, t: usize, shape: &Shape) -> Option<i64> {
        let count = shape.fields.len();
        let w = make(count as i64, t as i64, 0);
        // So it can go at any time.
        (0..count).for_each(|i| set(w, i, 0));
        if self.fill(w, shape).is_some() { return Some(w) }
        release(w);
        None
    }

    fn fill(&mut self, w: i64, shape: &Shape) -> Option<()> {
        let count = shape.fields.len();
        let (mut found, mut next, mut is_first) = (0u64, 0, true);
        while self.more(is_first, b'}')? {
            is_first = false;
            let name = self.key()?;
            // Mostly they stand in the order of the type.
            let at = (0..count).map(|i| (next + i) % count).find(|i| shape.field_in(data::JSON, *i) == name);
            let Some(at) = at else {
                self.p.value().ok()?;
                continue;
            };
            let of = shape.fields[at].1;
            self.p.blank();
            let v = if self.p.peek() == Some(b'n') && data::is_double(of) { self.p.word("null").then(|| data::just_null(of))? } else { self.value(of)? };
            // Of two with one name the last one counts.
            if found >> at & 1 == 1 { let_go(word(w, at), of) }
            set(w, at, v);
            found |= 1 << at;
            next = at + 1;
        }
        for i in (0..count).filter(|i| found >> i & 1 == 0) {
            let of = shape.fields[i].1;
            if let Some((_, constant)) = shape.defaults.iter().find(|d| d.0 == i) {
                let v = global(*constant);
                set(w, i, if ty(of).counted { keep(v) } else { v });
            } else if matches!(&ty(base(of)).form, Form::Shapes { name, .. } if name == "Option") {
                set(w, i, 2); // None
            } else {
                return None;
            }
        }
        Some(())
    }

    fn tree(&mut self, t: Tree) -> Option<i64> {
        self.p.blank();
        let (tag, w) = match self.p.peek()? {
            b'n' => return self.p.word("null").then_some(data::NULL as i64 + 1),
            b't' => (data::FLAG, self.p.word("true").then_some(1)?),
            b'f' => (data::FLAG, self.p.word("false").then_some(0)?),
            b'"' => (data::TEXT, self.text()?),
            b'[' => (data::ARRAY, self.inside(|d| d.list(t.list, |d| d.tree(t), t.own))?),
            b'{' => {
                let Form::Map(key, _) = ty(t.map).form else { return None };
                (data::OBJECT, self.inside(|d| d.map(t.map, key, t.own, |d| d.tree(t)))?)
            }
            _ => match self.p.number().ok()? {
                Data::Int(n) => (data::WHOLE, n),
                Data::Float(x) => (data::NUMBER, x.to_bits() as i64),
                Data::Digits(s) if !data::is_whole(&s) => (data::NUMBER, finite(&s)?.to_bits() as i64),
                _ => return None,
            },
        };
        let out = make(1, t.own as i64, tag as i64);
        set(out, 0, w);
        Some(out)
    }

    fn text(&mut self) -> Option<i64> {
        if self.p.peek() != Some(b'"') { return None }
        self.p.text().ok().map(|s| text::make(&s))
    }

    fn whole(&mut self) -> Option<i64> {
        match self.p.number().ok()? { Data::Int(n) => Some(n), _ => None }
    }

    fn float(&mut self) -> Option<f64> {
        match self.p.number().ok()? {
            Data::Int(n) => Some(n as f64),
            Data::Float(x) => Some(x),
            Data::Digits(s) => finite(&s),
            _ => None,
        }
    }
}

fn finite(digits: &str) -> Option<f64> {
    digits.parse().ok().filter(|x: &f64| x.is_finite())
}

/// Writes a value on one line. False if it cannot be written, and then there is a part of it in `out`.
pub fn write_value(w: i64, t: usize, out: &mut String) -> bool {
    write_at(w, base(t), 0, out)
}

fn write_all<T>(all: impl Iterator<Item = T>, ends: [char; 2], out: &mut String, mut one: impl FnMut(T, &mut String) -> bool) -> bool {
    out.push(ends[0]);
    for (i, x) in all.enumerate() {
        if i > 0 { out.push(',') }
        if !one(x, out) { return false }
    }
    out.push(ends[1]);
    true
}

fn write_field(name: &str, out: &mut String) {
    quote(name, out);
    out.push(':');
}

fn write_float(x: f64, out: &mut String) -> bool {
    if x.is_finite() { show_float(x, out) }
    x.is_finite()
}

fn write_at(w: i64, t: usize, depth: usize, out: &mut String) -> bool {
    if depth > DEEPEST { return false }
    let inner = |w: i64, t: usize, out: &mut String| write_at(w, base(t), depth + 1, out);
    match &ty(t).form {
        Form::Unit => out.push_str("null"),
        Form::Int => write_int(w, out),
        Form::Sized { signed: true, .. } => write_int(w, out),
        Form::Sized { .. } => out.push_str(&shown(w, t, false)),
        Form::Float => return write_float(f64::from_bits(w as u64), out),
        Form::Bool => out.push_str(if w != 0 { "true" } else { "false" }),
        Form::Text => quote(text::str(w), out),
        Form::Decimal => out.push_str(&Decimal::read(w).show()),
        Form::List(item) => return with_room(|| write_all(list::items(w).iter(), ['[', ']'], out, |x, out| inner(*x, *item, out))),
        Form::Map(key, value) => return with_room(|| write_all(map::entries(w), ['{', '}'], out, |(k, v), out| {
            if let Form::Text = ty(base(*key)).form { write_field(text::str(k), out) } else { write_field(&shown(k, base(*key), false), out) }
            inner(v, *value, out)
        })),
        Form::Shapes { name, is_struct, shapes } => {
            if let Some(tree) = Tree::of(t) { return write_tree(w, tree, depth, out) }
            let i = tag(w);
            let shape = &shapes[i];
            match name.as_str() {
                "Option" if shape.fields.is_empty() => out.push_str("null"),
                "Option" => return with_room(|| inner(word(w, 0), shape.fields[0].1, out)),
                "" => return with_room(|| write_all(shape.fields.iter().enumerate(), ['[', ']'], out, |(i, f), out| inner(word(w, i), f.1, out))),
                "Function" | "Result" => return false,
                _ if !is_struct && shape.fields.is_empty() => quote(shape.name_in(data::JSON), out),
                _ => return with_room(|| {
                    out.push('{');
                    if !is_struct {
                        write_field("type", out);
                        quote(shape.name_in(data::JSON), out);
                    }
                    let mut is_first = *is_struct;
                    for (i, (_, t)) in shape.fields.iter().enumerate() {
                        if data::is_left_out(word(w, i), *t) { continue }
                        if !std::mem::take(&mut is_first) { out.push(',') }
                        write_field(shape.field_in(data::JSON, i), out);
                        if !inner(word(w, i), *t, out) { return false }
                    }
                    out.push('}');
                    true
                }),
            }
        }
        _ => return false,
    }
    true
}

fn write_tree(w: i64, t: Tree, depth: usize, out: &mut String) -> bool {
    if depth > DEEPEST { return false }
    match tag(w) {
        data::NULL => out.push_str("null"),
        data::FLAG => out.push_str(if word(w, 0) != 0 { "true" } else { "false" }),
        data::WHOLE => write_int(word(w, 0), out),
        data::NUMBER => return write_float(f64::from_bits(word(w, 0) as u64), out),
        data::TEXT => quote(text::str(word(w, 0)), out),
        data::ARRAY => return with_room(|| write_all(list::items(word(w, 0)).iter(), ['[', ']'], out, |x, out| write_tree(*x, t, depth + 1, out))),
        _ => return with_room(|| write_all(map::entries(word(w, 0)), ['{', '}'], out, |(k, v), out| {
            write_field(text::str(k), out);
            write_tree(v, t, depth + 1, out)
        })),
    }
    true
}

pub fn write_int(n: i64, out: &mut String) {
    let mut digits = [0u8; 20];
    let (mut at, mut left) = (digits.len(), n.unsigned_abs());
    loop {
        at -= 1;
        digits[at] = b'0' + (left % 10) as u8;
        left /= 10;
        if left == 0 { break }
    }
    if n < 0 { out.push('-') }
    out.push_str(std::str::from_utf8(&digits[at..]).unwrap());
}
