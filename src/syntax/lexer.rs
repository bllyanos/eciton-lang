use super::parser::{fail, Res};
use super::{keep, Loc, Number, Str};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Name,
    Type,
    Keyword,
    Number,
    Text,
    Bytes,
    Html,
    Sign,
    NewLine,
    End,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    pub value: Str, // as it is written
    pub loc: Loc,
}

pub const KEYWORDS: &[&str] = &[
    "None", "actor", "and", "as", "break", "continue", "defer", "delegate", "do", "else", "elsif", "end", "extern", "false", "fn", "for", "if", "impl", "import",
    "in", "loop", "match", "next", "not", "or", "protocol", "pub", "receive", "registry", "reply", "return", "self", "spawn", "state", "stop",
    "struct", "supervisor", "test", "trait", "true", "type", "under", "while", "with",
];
const DECLARES_TYPE: &[&str] = &["struct", "type", "alias", "newtype", "protocol", "actor", "supervisor", "trait", "impl", "annotation"];
const LONG_SIGNS: &[&str] = &["..<", "..", "!?", "|>", "->", "=>", ":=", "<-", "==", "!=", "<=", ">=", "?.", "??", "&&", "||"];
const SIGNS: &str = "+-*/%=<>!?&|^(){}[],;:.@";

fn is_letter(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_part(c: char) -> bool {
    is_letter(c) || c.is_numeric()
}

pub fn is_space(c: char) -> bool {
    c.is_whitespace() && c != '\u{85}' || c == '\u{feff}'
}

pub fn is_upper(s: &str) -> bool {
    s.starts_with(char::is_uppercase)
}

/// Some words mean something in one place only, and are names elsewhere: `call
/// Report()` declares a handler, while `call(x)` uses a function. after is the rest
/// of the line.
fn is_soft_keyword(word: &str, before: &str, after: &str) -> bool {
    let rest = after.trim_start_matches([' ', '\t']);
    if before.ends_with('.') || rest.len() == after.len() { return false }
    let name = &rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())];
    let is_name = name.starts_with(|c: char| c.is_lowercase() || c == '_') && !KEYWORDS.contains(&name);
    let apart = |also: &[char]| before.is_empty() || before.ends_with(|c| is_space(c) || also.contains(&c));
    let digits = rest.starts_with(|c: char| c.is_ascii_digit());
    match word {
        "alias" | "newtype" | "annotation" | "call" | "cast" => is_upper(rest),
        // It declares a message, or stands after one. It can be a name anywhere else.
        "on" if is_upper(rest) && before.rsplit('\n').next().unwrap().trim().is_empty() => true,
        "on" => {
            let start = before.trim_end_matches([' ', '\t']);
            let last = start.trim_end_matches(is_part);
            (start.ends_with(')') || is_upper(&start[last.len()..])) && start.len() < before.len() && (is_name || name == "self" || is_upper(name) || rest.starts_with(['"', '(']))
        }
        "across" => name == "nodes",
        "unless" => name == "taken",
        "child" => is_upper(rest.strip_prefix('(').unwrap_or(rest)),
        "monitor" | "link" => rest.starts_with('"') || is_name || name == "self",
        "after" | "within" => apart(&['[']) && (is_name || is_upper(name) || digits || rest.starts_with('(')),
        "when" => apart(&[')', ']', '}', '"']) && rest.starts_with(|c: char| !is_space(c) && !"=:,;.)]}".contains(c)),
        "restart" => {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-').unwrap_or(rest.len());
            ["one", "all", "rest"].iter().any(|w| rest[..end].eq_ignore_ascii_case(w))
        }
        "limit" => digits,
        "per" => before.ends_with(' ') && digits,
        _ => false,
    }
}

/// What a text starts with that is a page.
const HTML: &str = "html\"";

/// Text without what stands before its quotes.
pub fn quoted(value: Str) -> Str {
    value.trim_start_matches(|c: char| c.is_ascii_alphabetic())
}

/// How long the number is that a text starts with.
fn number_end(s: &str) -> usize {
    let b = s.as_bytes();
    let run = |mut i: usize, fits: fn(&u8) -> bool| {
        if !b.get(i).is_some_and(fits) { return i }
        while b.get(i).is_some_and(|c| fits(c) || *c == b'_') { i += 1 }
        i
    };
    for (sign, fits) in [(b'x', u8::is_ascii_hexdigit as fn(&u8) -> bool), (b'b', |c| matches!(c, b'0' | b'1'))] {
        if b[0] == b'0' && b.get(1).is_some_and(|c| c.eq_ignore_ascii_case(&sign)) && run(2, fits) > 2 { return run(2, fits) }
    }
    let mut end = run(0, u8::is_ascii_digit);
    if b.get(end) == Some(&b'.') && run(end + 1, u8::is_ascii_digit) > end + 1 { end = run(end + 1, u8::is_ascii_digit) }
    if b.get(end).is_some_and(|c| c.eq_ignore_ascii_case(&b'e')) {
        let from = end + 1 + matches!(b.get(end + 1), Some(b'+' | b'-')) as usize;
        let digits = b[from.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 { end = from + digits }
    }
    end
}

/// What a comment starts with that allows a name on its line nobody uses.
pub const IGNORE: &str = "--ignore";

/// The lines that end with `# --ignore`. A reason can follow.
pub fn ignored_lines(code: Str) -> Vec<u32> {
    let mut out = vec![];
    let _ = read(code, Loc { line: 1, col: 1 }, |at, comment| {
        // It can also stand behind a comment that was there before.
        let is_mark = |part: &str| part.trim_start().strip_prefix(IGNORE).is_some_and(|rest| !rest.starts_with(|c| is_part(c) || c == '-'));
        if comment.split('#').any(is_mark) { out.push(at.line) }
    });
    out
}

/// Tokens and comments with their places, to show code. What comes after a mistake is missing.
pub fn pieces(code: Str) -> Vec<(Loc, Str, Option<Kind>)> {
    let mut out = vec![];
    let tokens = read(code, Loc { line: 1, col: 1 }, |at, comment| out.push((at, comment, None))).unwrap_or_default();
    out.extend(tokens.iter().map(|t| (t.loc, t.value, Some(t.kind))));
    out
}

/// Cuts text into tokens, without spaces and comments. at is where the text starts.
pub fn tokenize(code: Str, at: Loc) -> Res<Vec<Token>> {
    read(code, at, |_, _| {})
}

fn read(code: Str, mut at: Loc, mut on_comment: impl FnMut(Loc, Str)) -> Res<Vec<Token>> {
    let mut out = vec![];
    let mut last_word = "";
    let mut i = 0;
    while let Some(c) = code[i..].chars().next() {
        let rest = &code[i..];
        let (kind, len) = if is_space(c) || c == '#' {
            let len = if c == '#' { rest.find('\n').unwrap_or(rest.len()) } else { c.len_utf8() };
            if c == '#' { on_comment(at, &rest[..len]) }
            at = at.after(&rest[..len]);
            i += len;
            continue;
        } else if c == '"' || c == '\'' {
            let Some(end) = string_end(code.as_bytes(), i) else { return fail(at, "unterminated string") };
            if let Some(c) = wrong_escape(&rest[..end - i]) { return fail(at, format!("there is no escape `\\{c}`. A backslash is `\\\\`, and in `r\"...\"` it stands for itself")) }
            (Kind::Text, end - i)
        } else if rest.starts_with(HTML) && !code[..i].ends_with('.') {
            let from = i + HTML.len() - 1;
            let Some(end) = string_end(code.as_bytes(), from) else { return fail(at, "unterminated HTML") };
            if let Some(c) = wrong_escape(&code[from..end]) { return fail(at, format!("there is no escape `\\{c}`. A backslash is `\\\\`")) }
            (Kind::Html, end - i)
        } else if rest.starts_with("r\"") {
            let Some(end) = raw_end(code.as_bytes(), i) else { return fail(at, "unterminated string") };
            (Kind::Text, end - i)
        } else if rest.starts_with("b\"") {
            let Some(end) = bytes_end(rest) else { return fail(at, "unterminated bytes") };
            (Kind::Bytes, end)
        } else if c.is_ascii_digit() {
            (Kind::Number, number_end(rest))
        } else if is_letter(c) {
            let len = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
            let word = &rest[..len];
            let line = rest[len..].split('\n').next().unwrap();
            // In `actors.as` and `actors.reply` it is a name like any other.
            let is_member = matches!(word, "as" | "reply") && (code[..i].ends_with('.') && !code[..i].ends_with("..") || code[..i].ends_with("extern fn "));
            let kind = if !is_member && KEYWORDS.contains(&word) || is_soft_keyword(word, &code[..i], line) {
                Kind::Keyword
            } else if DECLARES_TYPE.contains(&last_word) || is_upper(word) {
                Kind::Type
            } else {
                Kind::Name
            };
            (kind, len)
        } else if let Some(sign) = LONG_SIGNS.iter().find(|s| rest.starts_with(**s)).filter(|_| c != '<' || !code[..i].ends_with('<')) {
            // `<<-1: I8>>` holds a number, and no arrow.
            (Kind::Sign, sign.len())
        } else if SIGNS.contains(c) {
            (Kind::Sign, 1)
        } else {
            return fail(at, format!("unexpected character \"{c}\""));
        };
        let value = &rest[..len];
        last_word = if is_letter(c) { value } else { "" };
        out.push(Token { kind, value, loc: at });
        at = at.after(value);
        i += len;
    }
    Ok(out)
}

/// Finds where the text that starts at i ends. Quotes inside #{...} belong to the
/// value there.
fn string_end(code: &[u8], i: usize) -> Option<usize> {
    let quote = if code[i..].starts_with(b"\"\"\"") { &code[i..i + 3] } else { &code[i..i + 1] };
    let mut j = i + quote.len();
    while j < code.len() {
        if code[j..].starts_with(quote) { return Some(j + quote.len()) }
        match code[j] {
            b'\n' if quote.len() == 1 => return None,
            b'\\' if code.get(j + 1).is_some_and(|c| *c != b'\n') => j += 2,
            b'#' if quote != b"'" && code.get(j + 1) == Some(&b'{') => j = hole_end(code, j + 2),
            _ => j += 1,
        }
    }
    None
}

/// Finds where `r"..."` ends that starts at i. Nothing in there is special but its quotes.
fn raw_end(code: &[u8], i: usize) -> Option<usize> {
    let quote: &[u8] = if code[i + 1..].starts_with(b"\"\"\"") { b"\"\"\"" } else { b"\"" };
    let from = i + 1 + quote.len();
    let end = from + code[from..].windows(quote.len()).position(|w| w == quote)?;
    if quote.len() == 1 && code[from..end].contains(&b'\n') { return None }
    Some(end + quote.len())
}

/// The first letter or digit in a text that has a backslash in front and stands for nothing.
fn wrong_escape(text: &str) -> Option<char> {
    let mut i = 0;
    while i < text.len() {
        let rest = &text.as_bytes()[i..];
        if rest[0] == b'\\' {
            let c = text[i + 1..].chars().next()?;
            let is_number = || text[i + 1..].strip_prefix("u{").and_then(|r| r.split_once('}')).is_some_and(|(n, _)| (1..=6).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_hexdigit()));
            if c.is_alphanumeric() && !"ntr0".contains(c) && !is_number() { return Some(c) }
            i += 1 + c.len_utf8();
        } else if rest.starts_with(b"#{") && !text.starts_with('\'') {
            i = hole_end(text.as_bytes(), i + 2);
        } else {
            i += 1;
        }
    }
    None
}

/// How long the bytes are that a text starts with. They have no values in them.
fn bytes_end(s: &str) -> Option<usize> {
    let mut all = s.bytes().enumerate().skip(2);
    while let Some((i, b)) = all.next() {
        match b {
            b'"' => return Some(i + 1),
            b'\n' => return None,
            b'\\' => { all.next().filter(|b| b.1 != b'\n')?; }
            _ => {}
        }
    }
    None
}

/// Where the value ends that stands inside a text from j on.
fn hole_end(code: &[u8], mut j: usize) -> usize {
    let mut depth = 1;
    while j < code.len() && depth > 0 && code[j] != b'\n' {
        let line = || code[j..].iter().position(|c| *c == b'\n').map_or(code.len(), |n| j + n);
        match code[j] {
            b'r' if code.get(j + 1) == Some(&b'"') && !is_part_before(code, j) => {
                j = raw_end(code, j).unwrap_or_else(line);
                continue;
            }
            b'"' | b'\'' => {
                let line = line();
                j = string_end(code, j).unwrap_or(if code[j..].starts_with(b"\"\"\"") { code.len() } else { line });
                continue;
            }
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        j += 1;
    }
    j
}

/// Whether a name goes on at j.
fn is_part_before(code: &[u8], j: usize) -> bool {
    j > 0 && (code[j - 1].is_ascii_alphanumeric() || code[j - 1] == b'_' || code[j - 1] >= 0x80)
}

/// A part of a text: plain, or code with its place in the file.
pub enum Part {
    Plain(Str),
    Code(Str, Loc),
}

impl Token {
    pub fn number(&self) -> Number {
        let s = self.value.replace('_', "").to_ascii_lowercase();
        for (start, base) in [("0x", 16), ("0b", 2)] {
            if let Some(digits) = s.strip_prefix(start) { return Number::Whole(in_tens(digits, base)) }
        }
        if s.contains(['.', 'e']) { return Number::Float(s.parse().unwrap()) } // too large gives infinity
        let digits = s.trim_start_matches('0');
        Number::Whole(if digits.is_empty() { "0" } else { digits }.into())
    }

    /// What stands between the quotes, and where each of its lines starts in the
    /// file. Text over several lines starts below its quotes and loses the
    /// indentation its lines share.
    pub fn contents(&self) -> (String, Vec<Loc>) {
        let Loc { line, mut col } = self.loc;
        let value = quoted(self.value);
        col += (self.value.len() - value.len()) as u32;
        let Some(raw) = value.strip_prefix("\"\"\"") else {
            return (value[1..value.len() - 1].into(), vec![Loc { line, col: col + 1 }]);
        };
        let raw = &raw[..raw.len() - 3];
        let mut lines: Vec<(&str, Loc)> = raw.split('\n').enumerate()
            .map(|(i, s)| (s, Loc { line: line + i as u32, col: if i == 0 { col + 3 } else { 1 } })).collect();
        if lines.len() > 1 {
            let blank = |l: &(&str, Loc)| l.0.chars().all(is_space);
            if blank(&lines[0]) { lines.remove(0); }
            let last = lines.len() - 1;
            let margin = lines.iter().enumerate().filter(|(i, l)| *i == last || !blank(l))
                .map(|(_, l)| l.0.len() - l.0.trim_start_matches([' ', '\t']).len()).min().unwrap();
            if blank(&lines[last]) { lines.pop(); }
            for (s, at) in &mut lines {
                // A line of other spaces only may be cut in the middle of one.
                let cut = (0..=margin.min(s.len())).rev().find(|n| s.is_char_boundary(*n)).unwrap();
                *s = &s[cut..];
                at.col += cut as u32;
            }
        }
        (lines.iter().map(|l| l.0).collect::<Vec<_>>().join("\n"), lines.iter().map(|l| l.1).collect())
    }

    /// What `b"..."` stands for.
    pub fn bytes(&self) -> Res<&'static [u8]> {
        let raw = &self.value.as_bytes()[2..self.value.len() - 1];
        let mut out = Vec::with_capacity(raw.len());
        let mut i = 0;
        while let Some(b) = raw.get(i) {
            i += 1;
            if *b != b'\\' {
                out.push(*b);
                continue;
            }
            let c = raw[i];
            i += 1;
            out.push(match c {
                b'n' => b'\n',
                b't' => b'\t',
                b'r' => b'\r',
                b'0' => 0,
                b'x' => {
                    let digit = |i: usize| raw.get(i).and_then(|b| (*b as char).to_digit(16));
                    let (Some(a), Some(b)) = (digit(i), digit(i + 1)) else { return fail(self.loc, "`\\x` in bytes needs two digits, from 0 to f") };
                    i += 2;
                    (a * 16 + b) as u8
                }
                c => c,
            });
        }
        Ok(out.leak())
    }

    pub fn string(&self) -> Str {
        let text = self.contents().0;
        if self.value.starts_with('r') { keep(text) } else { unescape(&text) }
    }

    /// Cuts a text into plain parts and the values in it. There is none if it is all plain.
    pub fn parts(&self) -> Res<Vec<Part>> {
        let mut out = vec![];
        if !self.value.starts_with('"') && self.kind != Kind::Html { return Ok(out) }
        let (raw, starts) = self.contents();
        let bytes = raw.as_bytes();
        let (mut from, mut i) = (0, 0);
        while i < raw.len() {
            if bytes[i] == b'\\' {
                i += 2;
            } else if !bytes[i..].starts_with(b"#{") {
                i += 1;
            } else {
                let start = i + 2;
                let end = hole_end(bytes, start);
                if end == start || bytes[end - 1] != b'}' {
                    return fail(self.loc, "a `#{` in this text has no `}` on its line");
                }
                if i > from { out.push(Part::Plain(unescape(&raw[from..i]))) }
                let line = raw[..start].matches('\n').count();
                let begin = raw[..start].rfind('\n').map_or(0, |n| n + 1);
                out.push(Part::Code(keep(raw[start..end - 1].into()), starts[line].after(&raw[begin..start])));
                (from, i) = (end, end);
            }
        }
        if !out.is_empty() && from < raw.len() { out.push(Part::Plain(unescape(&raw[from..]))) }
        Ok(out)
    }
}

/// Digits of another base, written in tens.
fn in_tens(digits: &str, base: u32) -> String {
    let mut out = vec![0u8]; // the last digit first
    for d in digits.chars() {
        let mut more = d.to_digit(base).unwrap();
        for o in &mut out {
            more += *o as u32 * base;
            *o = (more % 10) as u8;
            more /= 10;
        }
        while more > 0 {
            out.push((more % 10) as u8);
            more /= 10;
        }
    }
    while out.len() > 1 && out.last() == Some(&0) { out.pop(); }
    out.iter().rev().map(|d| (b'0' + d) as char).collect()
}

fn unescape(raw: &str) -> Str {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let Some(c) = rest.chars().next() else {
            out.push('\\');
            break;
        };
        if let Some((code, after)) = rest.strip_prefix("u{").and_then(|r| r.split_once('}')) {
            if (1..=6).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_hexdigit()) {
                out.push(char::from_u32(u32::from_str_radix(code, 16).unwrap()).unwrap_or(char::REPLACEMENT_CHARACTER));
                rest = after;
                continue;
            }
        }
        out.push(match c { 'n' => '\n', 't' => '\t', 'r' => '\r', '0' => '\0', c => c });
        rest = &rest[c.len_utf8()..];
    }
    out.push_str(rest);
    keep(out)
}

// Whether a line goes on after this token, or before it.
pub const OPEN_ENDED: &[&str] = &[
    "=", ":=", "<-", "|>", "->", "=>", "<>", "++", "+", "-", "*", "/", "%", "==", "!=", "<=", ">=", "??", "&&", "||", "|", "&", "and",
    "or", "not", "..", "..<", "!?", "!",
];
pub const CONTINUES: &[&str] = &["|>", ".", "?.", "|", "??", "&&", "||"];

/// Puts tokens where a line break ends a statement. Inside ( [ and { it does not,
/// unless a function without a name brings a block along.
pub fn layout(tokens: &[Token]) -> Vec<Token> {
    let new_line = |loc| Token { kind: Kind::NewLine, value: "", loc };
    let mut out = vec![];
    let mut open: Vec<&str> = vec![];
    for (i, t) in tokens.iter().enumerate() {
        let inside = open.last().is_some_and(|o| *o != "do");
        if i > 0 && t.loc.line > tokens[i - 1].loc.line && !inside && !OPEN_ENDED.contains(&tokens[i - 1].value) && !CONTINUES.contains(&t.value)
            // A text can end on another line than it begins.
            && t.loc.line > tokens[i - 1].loc.after(tokens[i - 1].value).line
        {
            out.push(new_line(t.loc));
        }
        match (t.kind, t.value) {
            (Kind::Sign, "(" | "[" | "{") => open.push(t.value),
            (Kind::Sign, ")" | "]" | "}") => {
                while open.last() == Some(&"do") {
                    out.push(new_line(t.loc));
                    open.pop();
                }
                open.pop();
            }
            (Kind::Keyword, "do") if !open.is_empty() && tokens.get(i + 1).is_none_or(|n| n.value != ":") => open.push("do"),
            (Kind::Keyword, "end" | "elsif") if open.last() == Some(&"do") => { open.pop(); }
            _ => {}
        }
        out.push(*t);
    }
    let mut end = Loc { line: 1, col: 1 };
    if let Some(last) = tokens.last() {
        end = last.loc.after(last.value);
        out.push(new_line(end));
    }
    out.push(Token { kind: Kind::End, value: "", loc: end });
    out
}
