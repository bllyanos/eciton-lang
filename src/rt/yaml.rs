//! YAML 1.2 with its core schema, so `no` is a text and `0o14` is 12. Tags of programs and
//! keys that are no simple values have no place in a Json, and are mistakes.

use crate::rt::actors::with_room;
use crate::rt::data::{too_big, too_deep, Bad, Data, DEEPEST};
use crate::rt::json::character;
use crate::rt::values::{quote, show_float};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

type Node = Data<'static>;
type Read<T> = Result<T, Bad>;

/// How many values aliases may add, where a long text counts as several. A few lines could stand for billions otherwise.
const MOST_COPIES: usize = 1_000_000;

struct Parser<'a> {
    source: &'a str,
    at: usize,
    depth: usize,
    anchors: HashMap<&'a str, (Node, usize)>,
    copies: usize,
}

/// Where a value may stand.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// After `- `, `? ` or at the start: another block can begin on the same line.
    Start,
    /// After `key:`: only on a line of its own, where a list needs no more spaces than the key.
    AfterKey,
    /// After `---`: only on a line of its own.
    AfterMarker,
}

#[derive(Default)]
struct Props<'a> {
    anchor: Option<&'a str>,
    tag: Option<(&'a str, usize)>,
}

/// All documents in a text.
pub fn parse(source: &str) -> Read<Vec<Node>> {
    let mut p = Parser { source, at: if source.starts_with('\u{feff}') { 3 } else { 0 }, depth: 0, anchors: HashMap::new(), copies: 0 };
    p.stream()
}

fn is_blank(c: Option<u8>) -> bool {
    matches!(c, None | Some(b' ' | b'\t' | b'\n'))
}

impl<'a> Parser<'a> {
    fn bad<T>(&self, message: impl Into<String>) -> Read<T> {
        self.bad_at(self.at, message)
    }

    fn bad_at<T>(&self, at: usize, message: impl Into<String>) -> Read<T> {
        Err(Bad { at, message: message.into() })
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.source.as_bytes().get(at).copied()
    }

    fn peek(&self) -> Option<u8> {
        self.byte(self.at)
    }

    fn rest(&self) -> &'a str {
        &self.source[self.at..]
    }

    fn line_start(&self, at: usize) -> usize {
        self.source[..at].rfind('\n').map_or(if self.source.starts_with('\u{feff}') { 3.min(at) } else { 0 }, |i| i + 1)
    }

    fn line_end(&self, at: usize) -> usize {
        self.source[at..].find('\n').map_or(self.source.len(), |i| at + i)
    }

    fn column(&self) -> isize {
        (self.at - self.line_start(self.at)) as isize
    }

    /// Whether only spaces stand before this on its line.
    fn is_first(&self) -> bool {
        self.source[self.line_start(self.at)..self.at].bytes().all(|b| b == b' ')
    }

    /// Whether `---` or `...` stands at the start of a line here.
    fn is_marker(&self, at: usize) -> bool {
        let rest = &self.source[at..];
        (rest.starts_with("---") || rest.starts_with("...")) && is_blank(self.byte(at + 3)) && self.line_start(at) == at
    }

    fn is_end(&self) -> bool {
        self.at >= self.source.len() || self.is_marker(self.at)
    }

    /// Goes over spaces on this line.
    fn spaces(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) { self.at += 1 }
    }

    /// Goes to the next thing, over line ends and comments. Says whether that is on another line.
    fn skip(&mut self) -> Read<bool> {
        let mut crossed = false;
        loop {
            self.spaces();
            match self.peek() {
                Some(b'#') if self.at == 0 || is_blank(self.byte(self.at - 1)) || self.line_start(self.at) == self.at => self.at = self.line_end(self.at),
                Some(b'#') => return self.bad("a comment needs a space before it"),
                Some(b'\n') => {
                    self.at += 1;
                    crossed = true;
                }
                _ => return Ok(crossed),
            }
        }
    }

    /// Checks that nothing but a comment is left on this line.
    fn end_line(&mut self) -> Read<()> {
        let start = self.at;
        self.spaces();
        match self.peek() {
            None | Some(b'\n') => Ok(()),
            Some(b'#') if self.at > start => Ok(()),
            Some(b':') if is_blank(self.byte(self.at + 1)) => self.bad("a key of several lines, or one after another on the same line, is not possible here"),
            _ => self.bad("this does not belong to the value before it"),
        }
    }

    // ---- documents

    fn stream(&mut self) -> Read<Vec<Node>> {
        let mut all = vec![];
        let mut is_closed = true; // by `...`, or nothing came yet
        loop {
            let from = self.at;
            self.skip()?;
            if self.at >= self.source.len() { break }
            let mut has_directives = false;
            while self.peek() == Some(b'%') && self.line_start(self.at) == self.at {
                if !is_closed { return self.bad("a line with `%` needs `...` before it") }
                let line = &self.source[self.at..self.line_end(self.at)];
                let mut words = line.split([' ', '\t']).filter(|w| !w.is_empty());
                if words.next() == Some("%YAML") {
                    let version = words.next().unwrap_or("");
                    let is_known = version.strip_prefix("1.").is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
                    if !is_known || words.next().is_some_and(|w| !w.starts_with('#')) || has_directives { return self.bad("this has to be `%YAML 1.2`, once") }
                    has_directives = true;
                }
                has_directives |= line.starts_with("%TAG");
                self.at = self.line_end(self.at);
                self.skip()?;
            }
            if self.is_marker(self.at) && self.rest().starts_with("...") {
                if has_directives { return self.bad("expected `---` after a line with `%`") }
                self.at += 3;
                self.end_line()?;
                is_closed = true;
                continue;
            }
            let marked = self.is_marker(self.at);
            if marked {
                self.at += 3;
            } else if has_directives {
                return self.bad("expected `---` after a line with `%`");
            } else if !is_closed {
                return self.bad("this does not belong to the document before it");
            } else {
                // The value has to see how far its first line is from the edge.
                self.at = from;
            }
            self.anchors.clear();
            all.push(self.value(-1, if marked { Place::AfterMarker } else { Place::Start })?);
            self.skip()?;
            is_closed = false;
            if !self.is_end() { return self.bad("this does not belong to the value before it. Look at the spaces in front") }
        }
        Ok(all)
    }

    // ---- values

    /// Reads a value that belongs to something `indent` spaces from the edge.
    fn value(&mut self, indent: isize, place: Place) -> Read<Node> {
        if self.depth == DEEPEST { return self.bad(too_deep()) }
        self.depth += 1;
        let v = with_room(|| self.value_here(indent, place));
        self.depth -= 1;
        v
    }

    /// Whether what comes next is too far left to belong to this value.
    fn is_outside(&self, indent: isize, place: Place) -> bool {
        let is_list = place == Place::AfterKey && self.is_dash() && self.column() == indent;
        self.is_end() || self.column() <= indent && !is_list
    }

    fn is_dash(&self) -> bool {
        self.peek() == Some(b'-') && is_blank(self.byte(self.at + 1))
    }

    /// A tab cannot say how far something is from the edge.
    fn no_tabs(&self) -> Read<()> {
        let start = self.line_start(self.at);
        match self.source[start..self.at].find('\t') {
            Some(i) => self.bad_at(start + i, "a tab cannot stand in front of a key or an item. Use spaces"),
            None => Ok(()),
        }
    }

    fn value_here(&mut self, indent: isize, place: Place) -> Read<Node> {
        let before = self.at;
        let mut crossed = self.skip()?;
        if place == Place::Start && before == self.line_start(before) { crossed = true }
        if self.is_end() || crossed && self.is_outside(indent, place) { return Ok(Data::Null) }

        let mut props = Props::default();
        if !self.is_key()? && matches!(self.peek(), Some(b'&' | b'!')) {
            props = self.props()?;
            let mut after = self.at;
            let mut next_line = self.skip()?;
            // The other one of the two can stand on the next line.
            while next_line && matches!(self.peek(), Some(b'&' | b'!')) && !self.is_outside(indent, place) && !self.is_key()? {
                let more = self.props()?;
                if props.anchor.is_some() && more.anchor.is_some() || props.tag.is_some() && more.tag.is_some() { return self.bad("a value has one anchor and one tag at most") }
                props = Props { anchor: props.anchor.or(more.anchor), tag: props.tag.or(more.tag) };
                after = self.at;
                next_line = self.skip()?;
            }
            crossed |= next_line;
            if self.is_end() || next_line && self.is_outside(indent, place) {
                self.at = after;
                return self.finish(props, Data::Text("".into()), true);
            }
            if !next_line && self.is_dash() { return self.bad("a list starts on the line after its anchor or tag") }
        }
        let can_start = crossed || place == Place::Start && props.anchor.is_none() && props.tag.is_none();
        let column = self.column();
        let c = self.peek().unwrap();
        if self.is_dash() {
            if !can_start { return self.bad("a list starts on a line of its own") }
            self.no_tabs()?;
            let v = self.block_list(column)?;
            return self.finish(props, v, false);
        }
        if c == b'?' && is_blank(self.byte(self.at + 1)) || self.is_key()? {
            if !can_start { return self.bad("a key cannot stand here. Put it on the next line, or the text in quotes") }
            self.no_tabs()?;
            let v = self.block_map(column)?;
            return self.finish(props, v, false);
        }
        let start = self.at;
        let v = match c {
            b'*' => {
                if props.anchor.is_some() || props.tag.is_some() { return self.bad("an alias has no anchor or tag of its own") }
                let v = self.alias()?;
                self.end_line()?;
                return Ok(v);
            }
            b'|' | b'>' => {
                let v = self.block_text(indent)?;
                return self.finish(props, Data::Text(v.into()), false);
            }
            b'[' | b'{' => self.flow(indent)?,
            b'"' | b'\'' => Data::Text(self.quoted(indent)?.into()),
            _ => {
                let s = self.plain(indent, false)?;
                self.end_line()?;
                return self.finish_at(props, Data::Text(s.into()), true, start);
            }
        };
        self.end_line()?;
        self.finish(props, v, false)
    }

    fn finish(&mut self, props: Props<'a>, v: Node, is_plain: bool) -> Read<Node> {
        self.finish_at(props, v, is_plain, self.at)
    }

    /// Gives a value the type it has by its tag or by how it is written, and remembers it
    /// if it has an anchor.
    fn finish_at(&mut self, props: Props<'a>, v: Node, is_plain: bool, start: usize) -> Read<Node> {
        let bad = |message| Bad { at: start, message };
        let v = match (props.tag, v) {
            (None, Data::Text(s)) if is_plain => meaning(&s).map_err(bad)?,
            (None, v) => v,
            (Some((tag, at)), v) => {
                let name = tag.strip_prefix("!!").or_else(|| tag.strip_prefix("!<tag:yaml.org,2002:").and_then(|t| t.strip_suffix('>')));
                match (name, v) {
                    (None, v) if tag == "!" => v,
                    (Some("str"), Data::Text(s)) => Data::Text(s),
                    (Some("map"), v @ Data::Map(_)) | (Some("seq"), v @ Data::List(_)) => v,
                    (Some("null" | "bool" | "int" | "float"), Data::Text(s)) => match (name.unwrap(), meaning(&s).map_err(bad)?) {
                        ("float", Data::Int(n)) => Data::Float(n as f64),
                        ("null", v @ Data::Null) | ("bool", v @ Data::Bool(_)) | ("int", v @ Data::Int(_)) | ("float", v @ Data::Float(_)) => v,
                        _ => return self.bad_at(at, format!("this is not what `{tag}` says")),
                    },
                    (Some("str" | "map" | "seq" | "null" | "bool" | "int" | "float"), _) => return self.bad_at(at, format!("this is not what `{tag}` says")),
                    _ => return self.bad_at(at, format!("the tag `{tag}` is not known. There is !!str, !!int, !!float, !!bool, !!null, !!seq and !!map")),
                }
            }
        };
        if let Some(name) = props.anchor {
            let size = size(&v);
            self.anchors.insert(name, (v.clone(), size));
        }
        Ok(v)
    }

    /// Reads anchors and tags in front of a value.
    fn props(&mut self) -> Read<Props<'a>> {
        let mut props = Props::default();
        loop {
            let start = self.at;
            match self.peek() {
                Some(b'&') if props.anchor.is_none() => props.anchor = Some(self.name()?),
                Some(b'!') if props.tag.is_none() => {
                    let is_long = self.byte(self.at + 1) == Some(b'<');
                    let end = |c: char| c.is_ascii_whitespace() || !is_long && ",[]{}".contains(c);
                    self.at += self.rest().find(end).unwrap_or(self.rest().len());
                    if !is_blank(self.peek()) && self.peek() != Some(b',') { return self.bad("a tag needs a space after it") }
                    props.tag = Some((&self.source[start..self.at], start));
                }
                Some(b'&' | b'!') => return self.bad("a value has one anchor and one tag at most"),
                _ => return Ok(props),
            }
            self.spaces();
        }
    }

    /// The name of an anchor or alias.
    fn name(&mut self) -> Read<&'a str> {
        let rest = &self.source[self.at + 1..];
        let name = &rest[..rest.find(|c: char| c.is_ascii_whitespace() || ",[]{}".contains(c)).unwrap_or(rest.len())];
        if name.is_empty() { return self.bad("an anchor needs a name") }
        self.at += 1 + name.len();
        Ok(name)
    }

    fn alias(&mut self) -> Read<Node> {
        let start = self.at;
        let name = self.name()?;
        let Some((v, size)) = self.anchors.get(name) else { return self.bad_at(start, format!("there is no anchor `&{name}` before this")) };
        self.copies += size;
        if self.copies > MOST_COPIES { return self.bad_at(start, "the aliases in this text stand for too many values") }
        Ok(v.clone())
    }

    // ---- lists and maps in lines

    /// Goes to the next item or key. Gives false if it belongs to something further out.
    fn next(&mut self, column: isize) -> Read<bool> {
        self.skip()?;
        if self.is_end() || self.column() < column { return Ok(false) }
        self.no_tabs()?;
        if self.column() > column { return self.bad("this stands further right than what it belongs to") }
        Ok(true)
    }

    fn block_list(&mut self, column: isize) -> Read<Node> {
        let mut all = vec![];
        while self.is_dash() {
            self.at += 1;
            self.no_tab_blocks()?;
            all.push(self.value(column, Place::Start)?);
            if !self.next(column)? { break }
        }
        Ok(Data::List(all))
    }

    /// After `-` and `?`, a tab cannot stand before another block on the same line.
    fn no_tab_blocks(&mut self) -> Read<()> {
        let start = self.at;
        self.spaces();
        let has_tab = self.source[start..self.at].contains('\t');
        if has_tab && !matches!(self.peek(), None | Some(b'\n' | b'#')) && (self.is_dash() || self.is_key()?) { return self.no_tabs() }
        self.at = start;
        Ok(())
    }

    fn block_map(&mut self, column: isize) -> Read<Node> {
        let mut all: Vec<(String, Node)> = vec![];
        let mut merged = vec![];
        let mut seen = HashSet::new();
        loop {
            let start = self.at;
            let (key, is_merge) = if self.peek() == Some(b'?') && is_blank(self.byte(self.at + 1)) {
                self.at += 1;
                self.no_tab_blocks()?;
                let key = self.value(column, Place::Start)?;
                self.skip()?;
                (self.as_key(key, start)?, false)
            } else if self.is_key()? {
                self.key(column, false)?
            } else if self.is_dash() {
                break; // the next item of a list around this
            } else {
                return self.bad("expected a key with `:` after it");
            };
            self.spaces();
            let has_value = self.peek() == Some(b':') && is_blank(self.byte(self.at + 1)) && (self.column() == column || !self.is_first());
            let value = if has_value {
                let place = if self.column() == column && start != self.at { Place::Start } else { Place::AfterKey };
                self.at += 1;
                if place == Place::Start { self.no_tab_blocks()?; }
                self.value(column, place)?
            } else {
                Data::Null
            };
            if is_merge {
                self.merge(value, start, &mut merged)?;
            } else {
                if !seen.insert(key.clone()) { return self.bad_at(start, format!("the key `{key}` is there twice")) }
                all.push((key, value));
            }
            if !self.next(column)? { break }
        }
        Ok(with_merged(all, merged, &seen))
    }

    /// What `<<` brings along: the keys of one object, or of several.
    fn merge(&self, value: Node, start: usize, out: &mut Vec<(String, Node)>) -> Read<()> {
        let all = match value { Data::List(all) => all, v => vec![v] };
        for v in all {
            let Data::Map(fields) = v else { return self.bad_at(start, "`<<` takes an object, or a list of them") };
            out.extend(fields.into_iter().map(|(k, v)| (k.into_owned(), v)));
        }
        Ok(())
    }

    /// A key as a text. The way it is written counts, so `1.0` stays "1.0".
    fn as_key(&self, v: Node, start: usize) -> Read<String> {
        Ok(match v {
            Data::Text(s) => s.into_owned(),
            Data::Null => "null".into(),
            Data::Bool(b) => b.to_string(),
            Data::Int(n) => n.to_string(),
            Data::Float(x) => {
                let mut s = String::new();
                show_float(x, &mut s);
                s
            }
            _ => return self.bad_at(start, "a key has to be a string or another simple value"),
        })
    }

    /// Reads a key on one line. Says also whether it is `<<`.
    fn key(&mut self, indent: isize, in_flow: bool) -> Read<(String, bool)> {
        let start = self.at;
        let props = self.props()?;
        let at = self.at;
        let (text, is_plain) = match self.peek() {
            Some(b'*') => {
                if at > start { return self.bad("an alias has no anchor or tag of its own") }
                let v = self.alias()?;
                return Ok((self.as_key(v, start)?, false));
            }
            Some(b'"' | b'\'') => (self.quoted(indent)?, false),
            Some(b'[' | b'{') => return self.bad("a key has to be a string or another simple value"),
            Some(b':') if is_blank(self.byte(self.at + 1)) => (String::new(), true),
            _ => (self.plain(indent, in_flow)?, true),
        };
        let is_merge = is_plain && text == "<<" && props.tag.is_none();
        let is_null = is_plain && text.is_empty() && props.tag.is_none();
        if props.anchor.is_some() || props.tag.is_some() { self.finish_at(props, Data::Text(text.clone().into()), is_plain, at)?; }
        Ok((if is_null { "null".into() } else { text }, is_merge))
    }

    /// Whether a key with its `:` starts here.
    fn is_key(&self) -> Read<bool> {
        let line = &self.source[self.at..self.line_end(self.at)];
        let mut i = 0;
        let bytes = line.as_bytes();
        let blanks = |mut i: usize| {
            while matches!(bytes.get(i), Some(b' ' | b'\t')) { i += 1 }
            i
        };
        let is_colon = |i: usize| bytes.get(i) == Some(&b':') && is_blank(bytes.get(i + 1).copied());
        while matches!(bytes.get(i), Some(b'&' | b'!')) {
            while !is_blank(bytes.get(i).copied()) { i += 1 }
            i = blanks(i);
        }
        match bytes.get(i) {
            None => Ok(false),
            Some(b'"' | b'\'') => Ok(after_quoted(bytes, i).is_some_and(|i| is_colon(blanks(i)))),
            Some(b'*') => {
                while !is_blank(bytes.get(i).copied()) { i += 1 }
                Ok(is_colon(blanks(i)))
            }
            Some(b'[' | b'{') => {
                let mut open = 0;
                while let Some(b) = bytes.get(i) {
                    match b {
                        b'[' | b'{' => open += 1,
                        b']' | b'}' => open -= 1,
                        b'"' | b'\'' if matches!(bytes[i - 1], b' ' | b',' | b'[' | b'{' | b':') => match after_quoted(bytes, i) {
                            Some(end) => { i = end; continue }
                            None => return Ok(false),
                        },
                        _ => {}
                    }
                    i += 1;
                    if open == 0 { return Ok(is_colon(blanks(i))) }
                }
                Ok(false)
            }
            Some(b'|' | b'>' | b'#' | b'%' | b'@' | b'`' | b',' | b']' | b'}') => Ok(false),
            Some(b'-' | b'?') if is_blank(bytes.get(i + 1).copied()) => Ok(false),
            Some(_) => {
                while i < bytes.len() {
                    if is_colon(i) { return Ok(true) }
                    if bytes[i] == b'#' && i > 0 && matches!(bytes[i - 1], b' ' | b'\t') { return Ok(false) }
                    i += 1;
                }
                Ok(false)
            }
        }
    }

    // ---- lists and maps in brackets

    /// Goes to the next thing in brackets.
    fn skip_flow(&mut self, indent: isize) -> Read<()> {
        let crossed = self.skip()?;
        if self.at >= self.source.len() { return self.bad("a bracket is not closed") }
        if self.is_marker(self.at) { return self.bad("a bracket is not closed before the document ends") }
        if crossed && self.lead(self.at) <= indent && !matches!(self.peek(), Some(b']' | b'}')) { return self.bad("this has to stand further right, as the bracket is still open") }
        Ok(())
    }

    /// How many spaces stand at the start of this line. Tabs do not count.
    fn lead(&self, at: usize) -> isize {
        let line = &self.source[self.line_start(at)..];
        (line.len() - line.trim_start_matches(' ').len()) as isize
    }

    fn flow(&mut self, indent: isize) -> Read<Node> {
        if self.depth == DEEPEST { return self.bad(too_deep()) }
        self.depth += 1;
        let is_list = self.peek() == Some(b'[');
        self.at += 1;
        let v = with_room(|| if is_list { self.flow_list(indent) } else { self.flow_map(indent) });
        self.depth -= 1;
        v
    }

    /// Goes on to the next item. Gives false at the end.
    fn more(&mut self, first: bool, end: u8, indent: isize) -> Read<bool> {
        self.skip_flow(indent)?;
        if !first && self.peek() == Some(b',') {
            self.at += 1;
            self.skip_flow(indent)?;
        } else if !first && self.peek() != Some(end) {
            return self.bad(format!("expected `,` or `{}`", end as char));
        }
        if self.peek() == Some(b',') { return self.bad("there is a comma too many") }
        if self.peek() != Some(end) { return Ok(true) }
        self.at += 1;
        Ok(false)
    }

    fn flow_list(&mut self, indent: isize) -> Read<Node> {
        let mut all = vec![];
        while self.more(all.is_empty(), b']', indent)? {
            let start = self.at;
            if self.is_question() {
                self.at += 1;
                self.skip_flow(indent)?;
                let (key, value, _) = self.pair(indent)?;
                all.push(Data::Map(vec![(key.into(), value)]));
                continue;
            }
            // `[a: 1]` holds an object with one key.
            if self.peek() == Some(b':') && is_blank(self.byte(self.at + 1)) {
                let (key, value, _) = self.pair(indent)?;
                all.push(Data::Map(vec![(key.into(), value)]));
                continue;
            }
            let is_json = matches!(self.peek(), Some(b'"' | b'\'' | b'[' | b'{'));
            let v = self.flow_value(indent)?;
            let end = self.at;
            self.spaces();
            if self.peek() == Some(b':') && (is_json || self.ends_plain(self.at + 1)) {
                if self.source[start..end].contains('\n') { return self.bad("a key in a list stands on one line") }
                if matches!(v, Data::List(_) | Data::Map(_)) { return self.bad_at(start, "a key has to be a string or another simple value") }
                self.at = start;
                let (key, value, _) = self.pair(indent)?;
                all.push(Data::Map(vec![(key.into(), value)]));
            } else {
                all.push(v);
            }
        }
        Ok(Data::List(all))
    }

    fn is_question(&self) -> bool {
        self.peek() == Some(b'?') && is_blank(self.byte(self.at + 1))
    }

    fn flow_map(&mut self, indent: isize) -> Read<Node> {
        let mut all: Vec<(String, Node)> = vec![];
        let mut merged = vec![];
        let mut seen = HashSet::new();
        let mut first = true;
        while self.more(first, b'}', indent)? {
            first = false;
            let start = self.at;
            if self.is_question() {
                self.at += 1;
                self.skip_flow(indent)?;
            }
            let (key, value, is_merge) = self.pair(indent)?;
            if is_merge {
                self.merge(value, start, &mut merged)?;
            } else {
                if !seen.insert(key.clone()) { return self.bad_at(start, format!("the key `{key}` is there twice")) }
                all.push((key, value));
            }
        }
        Ok(with_merged(all, merged, &seen))
    }

    /// Reads `key: value` in brackets, where both can be missing.
    fn pair(&mut self, indent: isize) -> Read<(String, Node, bool)> {
        let is_json = matches!(self.peek(), Some(b'"' | b'\''));
        let (key, is_merge) = match self.peek() {
            Some(b',' | b'}' | b']') => ("null".into(), false),
            Some(b':') if self.ends_plain(self.at + 1) => ("null".into(), false),
            _ => self.key(indent, true)?,
        };
        self.skip_flow(indent)?;
        if self.peek() != Some(b':') || !is_json && !self.ends_plain(self.at + 1) { return Ok((key, Data::Null, is_merge)) }
        self.at += 1;
        self.skip_flow(indent)?;
        let value = if matches!(self.peek(), Some(b',' | b'}' | b']')) { Data::Null } else { self.flow_value(indent)? };
        Ok((key, value, is_merge))
    }

    /// Whether a `:` before this position ends a text in brackets.
    fn ends_plain(&self, at: usize) -> bool {
        is_blank(self.byte(at)) || matches!(self.byte(at), Some(b',' | b'[' | b']' | b'{' | b'}'))
    }

    fn flow_value(&mut self, indent: isize) -> Read<Node> {
        let props = self.props()?;
        self.skip_flow(indent)?;
        let start = self.at;
        let v = match self.peek() {
            Some(b'[' | b'{') => self.flow(indent)?,
            Some(b'"' | b'\'') => Data::Text(self.quoted(indent)?.into()),
            Some(b'*') => {
                if props.anchor.is_some() || props.tag.is_some() { return self.bad("an alias has no anchor or tag of its own") }
                return self.alias();
            }
            Some(b',' | b']' | b'}' | b':') if self.peek() != Some(b':') || self.ends_plain(self.at + 1) => return self.finish(props, Data::Text("".into()), true),
            _ => {
                let s = self.plain(indent, true)?;
                return self.finish_at(props, Data::Text(s.into()), true, start);
            }
        };
        self.finish(props, v, false)
    }

    // ---- texts

    /// Goes over a line end in a text and the blank lines after it, and gives what they stand
    /// for: one is a space, and each more is a line end.
    fn fold(&mut self, indent: isize, out: &mut String) -> Read<()> {
        out.truncate(out.trim_end_matches([' ', '\t']).len());
        self.fold_lines(indent, out)
    }

    fn fold_lines(&mut self, indent: isize, out: &mut String) -> Read<()> {
        let mut lines = 0;
        while self.peek() == Some(b'\n') {
            lines += 1;
            self.at += 1;
            if self.is_marker(self.at) { return self.bad("a string is not closed before the document ends") }
            self.spaces();
        }
        if self.at < self.source.len() && self.lead(self.at) <= indent { return self.bad("this has to stand further right, as the text goes on") }
        if lines == 1 { out.push(' ') } else { out.extend(std::iter::repeat_n('\n', lines - 1)) }
        Ok(())
    }

    fn quoted(&mut self, indent: isize) -> Read<String> {
        let open = self.at;
        let mark = self.peek().unwrap();
        self.at += 1;
        let mut out = String::new();
        let mut solid = 0; // what was written as an escape is not cut off at a line end
        loop {
            let start = self.at;
            while !matches!(self.peek(), None | Some(b'\n' | b'\\' | b'"' | b'\'')) { self.at += 1 }
            out.push_str(&self.source[start..self.at]);
            match self.peek() {
                None => return self.bad_at(open, "this text has no closing quote"),
                Some(b'\n') => {
                    let end = out.trim_end_matches([' ', '\t']).len().max(solid);
                    out.truncate(end);
                    self.fold_lines(indent, &mut out)?;
                    solid = out.len();
                }
                Some(b'\\') if mark == b'"' => {
                    if self.byte(self.at + 1) == Some(b'\n') {
                        self.at += 1;
                        let mut lines = String::new();
                        self.fold_lines(indent, &mut lines)?;
                        out.push_str(lines.trim_start_matches(' '));
                    } else {
                        let c = self.escape()?;
                        out.push(c);
                    }
                    solid = out.len();
                }
                Some(c) if c == mark => {
                    self.at += 1;
                    if mark == b'"' || self.peek() != Some(b'\'') { return Ok(out) }
                    out.push('\'');
                    self.at += 1;
                }
                Some(c) => {
                    out.push(c as char);
                    self.at += 1;
                }
            }
        }
    }

    fn escape(&mut self) -> Read<char> {
        let (c, digits) = match self.byte(self.at + 1) {
            Some(b'0') => ('\0', 0),
            Some(b'a') => ('\u{7}', 0),
            Some(b'b') => ('\u{8}', 0),
            Some(b't' | b'\t') => ('\t', 0),
            Some(b'n') => ('\n', 0),
            Some(b'v') => ('\u{b}', 0),
            Some(b'f') => ('\u{c}', 0),
            Some(b'r') => ('\r', 0),
            Some(b'e') => ('\u{1b}', 0),
            Some(c @ (b' ' | b'"' | b'/' | b'\\')) => (c as char, 0),
            Some(b'N') => ('\u{85}', 0),
            Some(b'_') => ('\u{a0}', 0),
            Some(b'L') => ('\u{2028}', 0),
            Some(b'P') => ('\u{2029}', 0),
            Some(b'x') => ('x', 2),
            Some(b'u') => ('u', 4),
            Some(b'U') => ('U', 8),
            _ => return self.bad("this is not known after a backslash in a string"),
        };
        if digits == 0 {
            self.at += 2;
            return Ok(c);
        }
        let code = |at: usize| {
            let s = self.source.get(at..at + digits).filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))?;
            u32::from_str_radix(s, 16).ok()
        };
        let second = self.at + 2 + digits;
        let next = || if self.source[second..].starts_with("\\u") { code(second + 2) } else { None };
        let Some(first) = code(self.at + 2) else { return self.bad(format!("`\\{c}` needs {digits} digits from 0 to f")) };
        let Some(found) = character(first, next) else { return self.bad("this number stands for no character") };
        self.at = if (0xd800..0xdc00).contains(&first) { second + 6 } else { second };
        Ok(found)
    }

    /// Reads a text without quotes, which can go on in the next lines.
    fn plain(&mut self, indent: isize, in_flow: bool) -> Read<String> {
        // After an anchor or a tag there may be nothing more.
        let Some(c) = self.rest().chars().next() else { return self.bad(if in_flow { "a bracket is not closed" } else { "a value is missing" }) };
        let next = self.byte(self.at + 1);
        let is_text = match c {
            '-' | '?' | ':' => !(is_blank(next) || in_flow && self.ends_plain(self.at + 1)),
            _ => !",[]{}#&*!|>'\"%@`".contains(c),
        };
        if !is_text { return self.bad(format!("a string that starts with `{c}` needs quotes")) }
        let mut out = String::new();
        loop {
            let start = self.at;
            let bytes = self.source.as_bytes();
            while let Some(&b) = bytes.get(self.at) {
                match b {
                    b'\n' => break,
                    b':' if is_blank(self.byte(self.at + 1)) || in_flow && self.ends_plain(self.at + 1) => break,
                    b'#' if self.at > start && matches!(bytes[self.at - 1], b' ' | b'\t') => break,
                    b',' | b'[' | b']' | b'{' | b'}' if in_flow => break,
                    _ => self.at += 1,
                }
            }
            let line = self.source[start..self.at].trim_end_matches([' ', '\t']);
            out.push_str(line);
            let end = start + line.len();
            // Only a line that ends here can go on in the next one.
            if self.peek() != Some(b'\n') {
                self.at = end;
                return Ok(out);
            }
            let mut ahead = self.at;
            while matches!(self.byte(ahead), Some(b' ' | b'\t' | b'\n')) { ahead += 1 }
            let goes_on = self.byte(ahead).is_some_and(|b| {
                !(b == b'#' || self.is_marker(ahead) || self.lead(ahead) <= indent
                    || in_flow && matches!(b, b',' | b'[' | b']' | b'{' | b'}') || b == b':' && (is_blank(self.byte(ahead + 1)) || in_flow && self.ends_plain(ahead + 1)))
            });
            if !goes_on {
                self.at = end;
                return Ok(out);
            }
            self.fold(indent, &mut out)?;
        }
    }

    /// Reads a text after `|` or `>`.
    fn block_text(&mut self, indent: isize) -> Read<String> {
        let folds = self.peek() == Some(b'>');
        self.at += 1;
        let (mut keeps, mut strips, mut given) = (false, false, None);
        loop {
            match self.peek() {
                Some(c @ (b'+' | b'-')) if !keeps && !strips => (keeps, strips) = (c == b'+', c == b'-'),
                Some(c @ b'1'..=b'9') if given.is_none() => given = Some((c - b'0') as isize),
                _ => break,
            }
            self.at += 1;
        }
        let after = self.at;
        self.spaces();
        match self.peek() {
            None | Some(b'\n') => {}
            Some(b'#') if self.at > after => {}
            _ => return self.bad("only `+`, `-`, a number and a comment can stand here. The text starts on the next line"),
        }
        self.at = (self.line_end(self.at) + 1).min(self.source.len());

        // The first line with something in it says where the text starts.
        let start = self.at;
        let width = given.map(|n| indent.max(0) + n);
        let mut column = width.unwrap_or(0) as usize;
        if width.is_none() {
            let mut most = (0, start);
            for line in self.source[start..].split_inclusive('\n') {
                let at = line.as_ptr() as usize - self.source.as_ptr() as usize;
                let spaces = line.len() - line.trim_start_matches(' ').len();
                if line[spaces..].trim_end_matches('\n').is_empty() {
                    if spaces > most.0 { most = (spaces, at) }
                    column = column.max(spaces);
                    continue;
                }
                if spaces as isize > indent && !self.is_marker(at) {
                    if most.0 > spaces { return self.bad_at(most.1, "a blank line before the text has more spaces than the text") }
                    column = spaces;
                }
                break;
            }
            column = column.max((indent + 1) as usize);
        }

        let mut lines: Vec<&str> = vec![];
        while self.at < self.source.len() && !self.is_marker(self.at) {
            let end = self.line_end(self.at);
            let line = &self.source[self.at..end];
            let spaces = line.len() - line.trim_start_matches(' ').len();
            if spaces < column && spaces < line.len() {
                if line[spaces..].starts_with('\t') && spaces as isize <= indent && (lines.is_empty() || self.lead_is_text(end)) { return self.bad("a tab cannot stand in front of this text. Use spaces") }
                break;
            }
            lines.push(line.get(column..).unwrap_or(""));
            self.at = (end + 1).min(self.source.len());
            if end == self.source.len() { break }
        }
        let count = lines.iter().rposition(|l| !l.is_empty()).map_or(0, |i| i + 1);
        let blank = lines.len() - count;
        let mut out = String::new();
        let is_loose = |l: &str| l.starts_with([' ', '\t']);
        let mut i = 0;
        while i < count {
            out.push_str(lines[i]);
            let next = (i + 1..count).find(|j| !lines[*j].is_empty());
            let Some(next) = next else { break };
            let between = next - i - 1;
            // Lines that start with a space keep their line ends, and so does what is around them.
            if !folds || lines[i].is_empty() || is_loose(lines[i]) || is_loose(lines[next]) {
                out.extend(std::iter::repeat_n('\n', between + 1));
            } else if between == 0 {
                out.push(' ');
            } else {
                out.extend(std::iter::repeat_n('\n', between));
            }
            i = next;
        }
        if count > 0 && !strips { out.push('\n') }
        if keeps { out.extend(std::iter::repeat_n('\n', blank)) }
        Ok(out)
    }

    /// Whether more than blanks is on the line that ends here.
    fn lead_is_text(&self, end: usize) -> bool {
        !matches!(self.source[self.line_start(end)..end].trim_start().chars().next(), None | Some('#'))
    }
}

/// The position after a text in quotes, if it ends on this line.
fn after_quoted(bytes: &[u8], start: usize) -> Option<usize> {
    let mark = bytes[start];
    let mut i = start + 1;
    while let Some(b) = bytes.get(i) {
        match b {
            b'\\' if mark == b'"' => i += 1,
            _ if *b == mark && mark == b'\'' && bytes.get(i + 1) == Some(&mark) => i += 1,
            _ if *b == mark => return Some(i + 1),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Adds what `<<` brought, without replacing anything.
fn with_merged(mut all: Vec<(String, Node)>, merged: Vec<(String, Node)>, seen: &HashSet<String>) -> Node {
    let mut added = HashSet::new();
    all.extend(merged.into_iter().filter(|(k, _)| !seen.contains(k) && added.insert(k.clone())));
    Data::Map(all.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn size(v: &Node) -> usize {
    /// So many bytes of a text count as one value.
    const TEXT: usize = 32;
    1 + match v {
        Data::List(all) => all.iter().map(size).sum(),
        Data::Map(all) => all.iter().map(|x| x.0.len() / TEXT + size(&x.1)).sum(),
        Data::Text(s) => s.len() / TEXT,
        _ => 0,
    }
}

/// What a text without quotes stands for.
fn meaning(s: &str) -> Result<Node, String> {
    match s {
        "" | "~" | "null" | "Null" | "NULL" => return Ok(Data::Null),
        "true" | "True" | "TRUE" => return Ok(Data::Bool(true)),
        "false" | "False" | "FALSE" => return Ok(Data::Bool(false)),
        ".nan" | ".NaN" | ".NAN" => return Ok(Data::Float(f64::NAN)),
        _ => {}
    }
    let text = || Ok(Data::Text(s.to_string().into()));
    for (start, base) in [("0x", 16), ("0o", 8)] {
        let Some(digits) = s.strip_prefix(start) else { continue };
        if digits.is_empty() || !digits.chars().all(|c| c.is_digit(base)) { return text() }
        return i64::from_str_radix(digits, base).map(Data::Int).map_err(|_| too_big(s));
    }
    let number = s.strip_prefix(['+', '-']).unwrap_or(s);
    if matches!(number, ".inf" | ".Inf" | ".INF") { return Ok(Data::Float(if s.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY })) }
    let is_whole = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if is_whole(number) { return s.parse().map(Data::Int).map_err(|_| too_big(s)) }
    let (digits, power) = number.split_once(['e', 'E']).map_or((number, None), |(d, p)| (d, Some(p)));
    let (before, after) = digits.split_once('.').unwrap_or((digits, ""));
    let is_number = [before, after].iter().all(|p| p.is_empty() || is_whole(p)) && !(before.is_empty() && after.is_empty())
        && power.is_none_or(|p| is_whole(p.strip_prefix(['+', '-']).unwrap_or(p)));
    if !is_number { return text() }
    match s.parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(Data::Float(x)),
        _ => Err(format!("{s} does not fit in a Float")),
    }
}

// ---- writing

/// Whether a text can stand without quotes, also for programs that know older versions of YAML,
/// where `no` is false and `12:30` a number.
fn is_plain(s: &str) -> bool {
    let is_number = s.starts_with(|c: char| c.is_ascii_digit() || ".+-".contains(c)) && s.chars().all(|c| c.is_ascii_hexdigit() || " .:_+-xotzTZ".contains(c));
    let is_word = ["y", "n", "yes", "no", "on", "off", "<<", "="].contains(&s.to_ascii_lowercase().as_str());
    !is_number && !is_word && matches!(meaning(s), Ok(Data::Text(_)))
        && !s.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@`".contains(c)) && !s.starts_with(char::is_whitespace) && !s.ends_with(char::is_whitespace)
        && !s.contains(": ") && !s.contains(" #") && !s.ends_with(':') && !s.starts_with("...") && s.chars().all(is_shown)
}

/// Whether a character can stand in a text as it is.
fn is_shown(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}')
}

fn in_quotes(s: &str, out: &mut String) {
    let mut quoted = String::new();
    quote(s, &mut quoted);
    for c in quoted.chars() {
        if is_shown(c) { out.push(c) } else { write!(out, "\\u{:04x}", c as u32).unwrap() }
    }
}

fn simple(data: &Data, out: &mut String) {
    match data {
        Data::Bytes(_) => unreachable!("bytes are refused before"),
        Data::Null => out.push_str("null"),
        Data::Bool(b) => write!(out, "{b}").unwrap(),
        Data::Int(n) => write!(out, "{n}").unwrap(),
        Data::Float(x) if x.is_nan() => out.push_str(".nan"),
        Data::Float(x) if x.is_infinite() => out.push_str(if *x > 0.0 { ".inf" } else { "-.inf" }),
        Data::Float(x) => show_float(*x, out),
        Data::Digits(s) => out.push_str(s),
        Data::Text(s) if is_plain(s) => out.push_str(s),
        Data::Text(s) => in_quotes(s, out),
        Data::List(_) => out.push_str("[]"),
        Data::Map(_) => out.push_str("{}"),
    }
}

/// Writes data. What is inside of something goes `indent` spaces from the edge, and the
/// first line of it can start after `- `.
pub fn write(data: &Data, indent: usize, out: &mut String) {
    let line = |out: &mut String| out.extend(std::iter::repeat_n(' ', indent));
    match data {
        Data::List(all) if !all.is_empty() => {
            for (i, x) in all.iter().enumerate() {
                if i > 0 { line(out) }
                out.push_str("- ");
                with_room(|| inside(x, indent + 2, out));
            }
        }
        Data::Map(all) if !all.is_empty() => {
            for (i, (key, x)) in all.iter().enumerate() {
                if i > 0 { line(out) }
                simple(&Data::Text(key.as_ref().into()), out);
                out.push(':');
                if matches!(x, Data::List(l) if !l.is_empty()) || matches!(x, Data::Map(m) if !m.is_empty()) {
                    out.push('\n');
                    out.extend(std::iter::repeat_n(' ', indent + 2));
                } else {
                    out.push(' ');
                }
                with_room(|| inside(x, indent + 2, out));
            }
        }
        _ => inside(data, indent, out),
    }
}

fn inside(data: &Data, indent: usize, out: &mut String) {
    match data {
        Data::Text(s) if goes_in_lines(s) => {
            let end = s.len() - s.trim_end_matches('\n').len();
            out.push_str(["|-", "|", "|+"][end.min(2)]);
            out.push('\n');
            for line in s[..s.len() - end.min(1)].split('\n') {
                if !line.is_empty() {
                    out.extend(std::iter::repeat_n(' ', indent.max(1)));
                    out.push_str(line);
                }
                out.push('\n');
            }
        }
        Data::List(all) if !all.is_empty() => write(data, indent, out),
        Data::Map(all) if !all.is_empty() => write(data, indent, out),
        _ => {
            simple(data, out);
            out.push('\n');
        }
    }
}

/// Whether a text is best written with its lines under each other.
fn goes_in_lines(s: &str) -> bool {
    s.trim_end_matches('\n').contains('\n') && !s.starts_with([' ', '\t', '\n']) && s.chars().all(|c| c == '\n' || c == '\t' || is_shown(c))
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
