//! Reads a file that somebody is still writing. One declaration with a mistake in it should not hide everything else.

use super::parser::{parse, parse_from, parse_piece};
use super::*;

const STARTS: &[&str] = &["fn", "pub", "extern", "struct", "type", "alias", "newtype", "annotation", "actor", "supervisor", "protocol", "trait", "impl", "registry", "import", "test"];

/// What could be read of a file with mistakes.
pub struct Broken {
    pub program: Program,
    pub errors: Vec<Error>,
    /// The names of what is missing, so nobody says about them that they are not there.
    pub lost: Vec<Str>,
}

fn word(line: &str) -> &str {
    &line[..line.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(line.len())]
}

/// The first line of each declaration, counted from 0. What is inside of one is indented.
pub fn declarations(code: &str) -> Vec<usize> {
    let mut in_text = false;
    let mut out = vec![];
    for (i, line) in code.split('\n').enumerate() {
        let first = word(line);
        let is_constant = first.starts_with(char::is_uppercase) && line[first.len()..].trim_start().starts_with(['=', ':']);
        if !in_text && (STARTS.contains(&first) || is_constant || line.starts_with('@')) {
            // Annotations belong to what follows.
            let follows = out.last().is_some_and(|l: &usize| code.split('\n').skip(*l).take(i - l).all(|l| l.starts_with('@')));
            if !follows { out.push(i) }
        }
        if line.matches("\"\"\"").count() % 2 == 1 { in_text = !in_text }
    }
    out
}

/// The name that a declaration gives, like `find` in `pub fn find(...)`.
fn named(line: &str) -> Option<&str> {
    let mut rest = line.trim_start();
    loop {
        let first = word(rest);
        if first.is_empty() { return None }
        if !STARTS.contains(&first) && first != "on" && first != "state" { return Some(first) }
        rest = rest[first.len()..].trim_start();
    }
}

/// Leaves only the types of a function or a handler, so that whoever calls it can still be checked.
fn empty(lines: &mut [String], from: usize, to: usize) -> bool {
    let Some(at) = (from..to).find(|i| !lines[*i].starts_with('@')) else { return false };
    let line = lines[at].trim_end();
    let is_function = ["fn ", "pub fn ", "on "].iter().any(|w| line.trim_start().starts_with(w));
    if !is_function || !line.ends_with(" do") || at + 1 >= to { return false }
    lines[at] = format!("{line} panic(\"\") end");
    clear(lines, at + 1, to);
    true
}

/// Everything but the line breaks is gone, so the rest stays where it is.
fn clear(lines: &mut [String], from: usize, to: usize) {
    for l in &mut lines[from..to] { l.clear() }
}

/// Leaves out what cannot be read. Gives nothing back if that is all of it.
pub fn recover(code: Str) -> Option<Broken> {
    let mut lines: Vec<String> = code.split('\n').map(str::to_string).collect();
    let starts = declarations(code);
    let count = lines.len();
    let ends: Vec<usize> = starts.iter().skip(1).copied().chain([count]).collect();
    let (mut errors, mut lost): (Vec<Error>, Vec<Str>) = (vec![], vec![]);
    let lose = |line: &str, lost: &mut Vec<Str>| if let Some(name) = named(line) { lost.push(keep(name.to_string())) };
    for (from, to) in starts.iter().copied().zip(ends.iter().copied()) {
        let read = |lines: &[String]| parse_piece(keep(lines[from..to].join("\n")), from as u32 + 1);
        let Err(e) = read(&lines) else { continue };
        let old = lines[from..to].to_vec();
        // Of an actor, only the handler with the mistake is left out.
        let is_actor = ["actor ", "protocol "].iter().any(|w| old[0].trim_start_matches("pub ").starts_with(w));
        let parts: Vec<usize> = (from + 1..to).filter(|i| ["  on ", "  state "].iter().any(|w| lines[*i].starts_with(w))).collect();
        errors.push(e.clone());
        let mut left = if is_actor { 9 } else { 0 };
        let (mut e, mut names) = (e, vec![]);
        let is_mended = loop {
            let at = e.loc.line as usize - 1;
            let Some(i) = parts.iter().rposition(|p| *p <= at).filter(|_| left > 0) else { break false };
            left -= 1;
            let last = (from..to).rev().find(|i| lines[*i].starts_with("end")).unwrap_or(to);
            let end = parts.get(i + 1).copied().unwrap_or(last);
            if lines[parts[i]..end].iter().all(String::is_empty) { break false }
            if lines[parts[i]].ends_with("panic(\"\") end") || !empty(&mut lines, parts[i], end) {
                names.push(lines[parts[i]].clone());
                clear(&mut lines, parts[i], end);
            }
            match read(&lines) {
                Ok(()) => break true,
                Err(next) => e = next,
            }
        };
        if is_mended {
            for n in names { lose(&n, &mut lost) }
        } else {
            lines[from..to].clone_from_slice(&old);
            if empty(&mut lines, from, to) && read(&lines).is_ok() { continue }
            lose(old.iter().find(|l| !l.starts_with('@')).map_or("", |l| l), &mut lost);
            clear(&mut lines, from, to);
        }
    }
    // Something can also be wrong between declarations, like a clause that stands alone.
    for _ in 0..=starts.len() {
        let e = match parse(keep(lines.join("\n"))) {
            Ok(program) => {
                errors.sort_by_key(|e| e.loc);
                return (!program.body.is_empty()).then_some(Broken { program, errors, lost });
            }
            Err(e) => e,
        };
        let i = starts.iter().rposition(|s| *s < e.loc.line as usize)?;
        if lines[starts[i]..ends[i]].iter().all(String::is_empty) { return None }
        if !lost.iter().any(|l| e.message.contains(&format!("`{l}`"))) { errors.push(e) }
        let first = lines[starts[i]..ends[i]].iter().find(|l| !l.starts_with('@')).cloned().unwrap_or_default();
        lose(&first, &mut lost);
        clear(&mut lines, starts[i], ends[i]);
    }
    None
}

/// Whether some lines of a file can be read on their own.
pub fn is_readable(code: Str) -> bool {
    parse_from(code, 1).is_ok() || parse_piece(code, 1).is_ok()
}

#[test]
fn reads_around_mistakes() {
    let of = |code: &str| {
        let b = recover(keep(code.to_string()))?;
        let mut names = vec![];
        for n in &b.program.body {
            match &n.kind {
                Kind::Fn(f) => names.push(f.name.to_string()),
                Kind::Server(s) => names.push(format!("{}/{}", s.name, s.handlers.iter().map(|h| h.f.name).collect::<Vec<_>>().join("+"))),
                _ => {}
            }
        }
        Some((names.join(" "), b.errors.iter().map(|e| e.loc.line).collect::<Vec<_>>(), b.lost.join(" ")))
    };
    let some = |names: &str, lines: &[u32], lost: &str| Some((names.to_string(), lines.to_vec(), lost.to_string()));
    let good = "fn a() do\n  1\nend\n\n";
    assert_eq!(of(&format!("{good}fn b() do\n  x = = 1\nend\n\nfn c() do\n  f(\nend\n\nfn d(), do: 1\n")), some("a b c d", &[6, 11], ""));
    // Without its `end`, a function goes on until the next one.
    assert_eq!(of(&format!("fn b() do\n  if x do\nend\n\n{good}")), some("b a", &[3], ""));
    assert_eq!(of(&format!("actor A do\n  state n: Int = 1\n\n  on One, do: 1\n  on Two do\n    = 2\n  end\n  on Three, do: 3\nend\n{good}")), some("A/One+Two+Three a", &[6], ""));
    // The clauses of a function are lost with its types, and nobody hears more about it.
    assert_eq!(of(&format!("fn f(n: Int) Int\nfn f(1), do: = 1\n\n{good}")), some("a", &[2], "f f"));
    assert_eq!(of(&format!("X = \"\"\"\nfn b(\n\"\"\"\n{good}fn c(\n")), some("a", &[8], "c"));
    assert_eq!(of("fn b("), None);
}
