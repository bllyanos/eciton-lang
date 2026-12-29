//! Writes a file in the one style of Tetramorium. It decides about spaces, indentation, empty
//! lines and the order of imports. Where lines end is up to whoever wrote them.

use super::lexer::{is_space, layout, quoted, tokenize, Kind, Token, CONTINUES, OPEN_ENDED};
use super::parser::{fail, Res};
use super::{keep, parse, Loc, Str};

const STEP: usize = 2;
const START: Loc = Loc { line: 1, col: 1 };

/// One line of a file: some tokens with a comment behind them, or only a comment.
#[derive(Clone)]
struct Line {
    tokens: Vec<Token>,
    comment: Str,
    /// Whether an empty line stands above.
    gap: bool,
    /// How far in it was.
    was: usize,
}

/// A block or a bracket that is not closed yet, or the file itself.
struct Open {
    is_block: bool,
    /// How far in its lines are, and what closes it.
    inner: usize,
    outer: usize,
    /// How far in the statement or value is that is being written.
    at: usize,
    /// No line has started in here yet.
    is_fresh: bool,
}

pub fn format(code: Str) -> Res<String> {
    let code = code.strip_prefix('\u{feff}').unwrap_or(code);
    parse(code)?;
    let mut lines = lines_of(code)?;
    // A program is worth more than its looks.
    if meaning(keep(write(&lines))).ok() != meaning(code).ok() {
        return fail(START, "this file stays as it is: formatting would change what it says, which is a mistake in Tetramorium");
    }
    sort_imports(&mut lines);
    Ok(write(&lines))
}

/// What a file says, without anything that is only style.
fn meaning(code: Str) -> Res<(Vec<(Kind, Str)>, Vec<Str>)> {
    let mut all: Vec<(Kind, Str)> = vec![];
    for t in layout(&tokenize(code, START)?) {
        let is_unary = !all.last().is_some_and(|l| ends_value(l.0, l.1));
        all.push(match (t.kind, t.value) {
            (Kind::Text | Kind::Html, value) if quoted(value).starts_with("\"\"\"") => (t.kind, keep(value[..value.len() - quoted(value).len()].to_string() + &t.contents().0)),
            (Kind::Sign, "&&" | "||") | (Kind::Sign, "!") if t.value != "!" || is_unary => (Kind::Keyword, word_for(&t, is_unary)),
            _ => (t.kind, t.value),
        });
    }
    Ok((all, lines_of(code)?.iter().map(|l| l.comment).filter(|c| !c.is_empty()).collect()))
}

/// `and`, `or` and `not` can be written as signs. This is the style.
fn word_for(t: &Token, is_unary: bool) -> Str {
    match (t.kind, t.value) {
        (Kind::Sign, "&&") => "and",
        (Kind::Sign, "||") => "or",
        (Kind::Sign, "!") if is_unary => "not",
        _ => t.value,
    }
}

fn lines_of(code: Str) -> Res<Vec<Line>> {
    let place = |s: &str| s.as_ptr() as usize - code.as_ptr() as usize;
    let mut out: Vec<Line> = vec![];
    let (mut from, mut is_new, mut gap) = (0, true, false);
    let tokens = tokenize(code, START)?;
    for t in tokens.iter().map(Some).chain([None]) {
        let to = t.map_or(code.len(), |t| place(t.value));
        let between: Vec<&str> = code[from..to].split('\n').collect();
        for (i, part) in between.iter().enumerate() {
            is_new |= i > 0;
            let comment = part.trim_matches(is_space);
            if !comment.is_empty() {
                if is_new { out.push(Line { tokens: vec![], comment, gap, was: 0 }) } else { out.last_mut().unwrap().comment = comment }
                (is_new, gap) = (false, false);
            } else if i > 0 && i + 1 < between.len() {
                gap = true;
            }
        }
        let Some(t) = t else { break };
        if is_new { out.push(Line { tokens: vec![], comment: "", gap, was: between.last().unwrap().chars().count() }) }
        // `<<` and `>>` are brackets of their own.
        let list = &mut out.last_mut().unwrap().tokens;
        match list.last_mut() {
            Some(last) if t.is_one(&["<", ">"]) && last.is(t.value) && between.len() == 1 && between[0].is_empty() => last.value = if t.is("<") { "<<" } else { ">>" },
            _ => list.push(*t),
        }
        (is_new, gap) = (false, false);
        from = to + t.value.len();
    }
    Ok(out)
}

fn is_import(l: &Line) -> bool {
    l.tokens.first().is_some_and(|t| t.kind == Kind::Keyword && t.value == "import")
}

/// Puts imports that stand together in the order of the alphabet.
fn sort_imports(lines: &mut [Line]) {
    let mut i = 0;
    while i < lines.len() {
        let mut end = i + 1;
        if is_import(&lines[i]) {
            while end < lines.len() && is_import(&lines[end]) && !lines[end].gap { end += 1 }
            let gap = std::mem::take(&mut lines[i].gap);
            lines[i..end].sort_by_key(|l| l.tokens.iter().map(|t| t.value).collect::<String>());
            lines[i].gap = gap;
        }
        i = end;
    }
}

fn write(lines: &[Line]) -> String {
    let mut out = String::new();
    let mut open = vec![Open { is_block: true, inner: 0, outer: 0, at: 0, is_fresh: true }];
    let (mut before, mut last): (Option<Token>, Option<Token>) = (None, None);
    let mut comments: Vec<&Line> = vec![]; // which stand as far in as what follows
    let mut has_opened = true; // the last token: so what follows comes first in there
    let mut has_ended = false; // something that stands apart from what comes next
    for (n, line) in lines.iter().enumerate() {
        let Some(first) = line.tokens.first() else {
            comments.push(line);
            continue;
        };
        let is_last = |values: &[&str]| last.is_some_and(|l| l.is_one(values));

        // How far in is it?
        let is_short_body = is_last(&[":"]) && before.is_some_and(|b| b.is("do"));
        let leads = first.is_one(CONTINUES);
        let goes_on = leads || is_last(OPEN_ENDED) || is_short_body || !open.last().unwrap().is_block && !has_opened && !is_last(&[","]);
        let closed = line.tokens.iter().take_while(|t| closes(t)).count();
        let above = open.last().unwrap().inner;
        let indent = if closed > 0 {
            open[(open.len() - closed).max(1)].outer
        } else {
            let o = open.last_mut().unwrap();
            let indent = if !goes_on || o.is_fresh { o.inner } else { o.at + STEP };
            // What stands below `=` or `->` is a value of its own, and goes on from there.
            if !goes_on || !leads && (is_short_body || is_last(&["=", "->"])) {
                o.at = indent;
            } else if o.is_fresh {
                o.at = indent - STEP; // it began on the line of the bracket
            }
            o.is_fresh = false;
            indent
        };

        // What stands above it?
        for c in comments.drain(..) {
            if !has_opened && (c.gap || has_ended) { out.push('\n') }
            put(&mut out, if closed > 0 { above } else { indent }, c.comment);
            out.push('\n');
            (has_opened, has_ended) = (false, false);
        }
        if !has_opened && closed == 0 && !goes_on && (line.gap || has_ended) { out.push('\n') }

        put(&mut out, indent, "");
        let mut is_unary = false; // the last token, if it is a sign
        for (i, t) in line.tokens.iter().enumerate() {
            let next = line.tokens.get(i + 1);
            if i > 0 && has_space(last.unwrap(), is_unary, t) { out.push(' ') }
            is_unary = t.is_one(&["-", "!"]) && (i == 0 && !goes_on || !last.is_some_and(|l| ends_value(l.kind, l.value)));
            if matches!(t.kind, Kind::Text | Kind::Html) { out.push_str(&moved(t, indent as isize - line.was as isize)) } else { out.push_str(word_for(t, is_unary)) }
            has_opened = false;
            if !last.is_some_and(|l| l.is_one(&[".", "?."])) {
                if closes(t) {
                    has_opened = t.value == "else";
                    if !has_opened { open.pop(); }
                }
                let is_block = t.kind == Kind::Keyword && t.value == "do" && !next.is_some_and(|n| n.is(":"));
                if is_block || t.is_one(&["(", "[", "{", "<<"]) {
                    let o = open.last().unwrap();
                    let outer = if is_block && !(o.is_fresh && !o.is_block) { o.at } else { indent };
                    open.push(Open { is_block, inner: outer + STEP, outer, at: outer + STEP, is_fresh: true });
                    has_opened = true;
                }
            }
            (before, last) = (last, Some(*t));
        }
        if !line.comment.is_empty() { put(&mut out, 1, line.comment) }
        out.push('\n');
        has_ended = open.len() == 1 && line.tokens.len() == 1 && first.is("end") || is_import(line) && lines.get(n + 1).is_some_and(|l| !l.tokens.is_empty() && !is_import(l));
    }
    for c in comments {
        if !out.is_empty() && (c.gap || has_ended) { out.push('\n') }
        out.push_str(c.comment);
        out.push('\n');
        has_ended = false;
    }
    out
}

fn put(out: &mut String, spaces: usize, text: &str) {
    out.extend(std::iter::repeat_n(' ', spaces));
    out.push_str(text);
}

/// Whether a block or a bracket ends here. After `else` the next block begins at once.
fn closes(t: &Token) -> bool {
    match t.kind {
        Kind::Sign => t.is_one(&[")", "]", "}", ">>"]),
        Kind::Keyword => t.is_one(&["end", "elsif", "else"]),
        _ => false,
    }
}

/// Whether a value can end with this, so that a `-` behind it takes something away.
fn ends_value(kind: Kind, value: &str) -> bool {
    match kind {
        Kind::Name | Kind::Type | Kind::Number | Kind::Text | Kind::Html | Kind::Bytes => true,
        Kind::Keyword => ["self", "None", "true", "false", "end"].contains(&value),
        Kind::Sign => [")", "]", "}", "?", ">>"].contains(&value),
        Kind::NewLine | Kind::End => false,
    }
}

fn has_space(last: Token, is_unary: bool, t: &Token) -> bool {
    let is_name = last.is_name() || last.is_one(&["self", "?", "]"]);
    if t.is_one(&[",", ";", ")", "]", "}", ">>", ".", "?.", "?", ":"]) || last.is_one(&["(", "[", "{", "<<", ".", "?.", "..", "@"]) { return false }
    if last.is("-") && is_unary { return false }
    match t.value {
        _ if matches!(t.kind, Kind::Text | Kind::Html | Kind::Bytes) => true,
        ".." => last.is(","),
        // `f(1)(2)` calls what `f` gives, and `fn f(n: Int) (Int, Int)` gives two numbers.
        "(" if last.is(")") => last.loc.after(last.value) != t.loc,
        "(" => !is_name && !last.is("fn"),
        "[" => !is_name && !last.is(")") && !matches!(last.kind, Kind::Text | Kind::Html | Kind::Bytes),
        _ => true,
    }
}

/// A text over several lines moves along with the line it starts on.
fn moved(t: &Token, by: isize) -> String {
    let is_blank = |s: &str| s.chars().all(is_space);
    let margin = |s: &str| s.len() - s.trim_start_matches(' ').len();
    let Some((first, rest)) = t.value.split_once('\n').filter(|(first, _)| quoted(first).strip_prefix("\"\"\"").is_some_and(is_blank)) else { return t.value.into() };
    let lines: Vec<&str> = rest.split('\n').collect();
    let least = lines.iter().filter(|l| !is_blank(l)).map(|l| margin(l)).min().unwrap_or(0);
    let by = by.max(-(least as isize));
    let mut out = first.trim_end().to_string();
    for l in lines {
        out.push('\n');
        if is_blank(l) && l.len() <= least { continue }
        put(&mut out, (margin(l) as isize + by).max(0) as usize, l.trim_start_matches(' '));
    }
    out
}
