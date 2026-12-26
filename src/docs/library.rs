//! What a module has for others, as Markdown: the signatures come from the checker, and the
//! words from the comments that start with `##`.

use crate::check::{self, signature, Func, Module, Ref, Thing};
use crate::syntax::{Loc, TypeForm};
use std::fmt::Write;

/// The heading of something, with the same anchor everywhere.
fn entry(out: &mut String, name: &str, anchor: &str, code: &str, about: &str) {
    write!(out, "\n### {name} {{#{anchor}}}\n\n```swarm signature\n{code}\n```\n\n{about}\n").unwrap();
}

/// A declaration as it stands in the file, up to its end.
fn source(m: Ref<Module>, loc: Loc, form: TypeForm) -> String {
    // It stands inside of an `extern`.
    if form == TypeForm::C { return m.code.split('\n').nth(loc.line as usize - 1).unwrap_or("").trim().trim_start_matches("pub ").into() }
    let mut lines = m.code.split('\n').skip(loc.line as usize - 1);
    let first = lines.next().unwrap_or("");
    let mut out = first.strip_prefix("pub ").unwrap_or(first).to_string();
    if form == TypeForm::Struct && !first.ends_with(" do") || form == TypeForm::New { return out }
    for line in lines {
        let is_end = line == "end";
        if !is_end && !line.starts_with(' ') && !line.is_empty() || line.is_empty() && form == TypeForm::Shapes { break }
        out += "\n";
        out += line;
        if is_end { break }
    }
    out
}

/// What something is in one sentence, so that it fits into a list.
pub fn first_sentence(about: &str) -> String {
    let first = about.trim().split("\n\n").next().unwrap().replace('\n', " ");
    first.split(". ").next().unwrap().trim_end_matches(['.', ':']).replace('|', "\\|")
}

/// Puts a table with everything on a page before its first part. A few things need none.
fn with_overview(text: String) -> String {
    let rows: Vec<String> = text.split("\n### ").skip(1).filter_map(|part| {
        let (head, rest) = part.split_once("}\n")?;
        let (name, anchor) = head.split_once(" {#")?;
        let about = rest.splitn(3, "```").nth(2)?.split("\n## ").next()?.split("```").next()?;
        Some(format!("| [`{name}`](#{anchor}) | {} |\n", first_sentence(about)))
    }).collect();
    // Code in front of it can have comments that look like a heading.
    let is_outside = |at: &usize| text[..*at].matches("```").count() % 2 == 0;
    let Some(at) = text.match_indices("\n## ").map(|(i, _)| i).find(is_outside).filter(|_| rows.len() > 3) else { return text };
    format!("{}\n| | |\n| --- | --- |\n{}{}", &text[..at], rows.concat(), &text[at..])
}

pub fn markdown(m: Ref<Module>, name: &str) -> String {
    let mut out = format!("# {name}\n\n{}\n", m.about());
    let about = |t: Thing| t.about(m);
    let mut section = |title: &str, mut all: Vec<(Loc, String)>| {
        if all.is_empty() { return }
        all.sort_by_key(|a| a.0);
        write!(out, "\n## {title}\n").unwrap();
        for (_, text) in all { out += &text }
    };
    let mut made = vec![];
    for d in m.types.borrow().values().filter(|d| d.is_pub) {
        let mut text = String::new();
        entry(&mut text, d.name, d.name, &source(m, d.loc, d.form), &about(Thing::Type(*d)));
        made.push((d.loc, text));
    }
    for a in m.aliases.borrow().values().filter(|a| a.node.is_pub) {
        let mut text = String::new();
        entry(&mut text, a.node.name, a.node.name, &Thing::Alias(*a).show(), &about(Thing::Alias(*a)));
        made.push((a.loc, text));
    }
    section("Types", made);

    let mut made = vec![];
    for a in m.all_actors.borrow().iter().filter(|a| a.is_pub) {
        let mut text = String::new();
        let shown = Thing::Actor(*a).show();
        entry(&mut text, a.name, a.name, shown.split('\n').next().unwrap(), &about(Thing::Actor(*a)));
        let mut messages: Vec<_> = a.handlers.all().iter().filter(|h| !h.is_news || !m.is_library).copied().collect();
        messages.sort_by_key(|h| h.func.loc);
        for h in messages {
            // One line each: the reply and what it carries say most of it.
            write!(text, "\n```swarm signature\n{}\n```\n\n{}\n", Thing::Handler(h).show(), about(Thing::Handler(h))).unwrap();
        }
        made.push((a.loc, text));
    }
    section("Servers and protocols", made);

    let mut made = vec![];
    for t in m.traits.borrow().values().filter(|t| t.is_pub) {
        let mut text = String::new();
        entry(&mut text, t.name, t.name, &Thing::Trait(*t).show(), &about(Thing::Trait(*t)));
        made.push((t.loc, text));
    }
    section("Traits", made);

    let mut made = vec![];
    for a in m.annotations.borrow().values().filter(|a| a.is_pub) {
        let mut text = String::new();
        entry(&mut text, a.name, a.name, &Thing::Annotation(*a).show(), &about(Thing::Annotation(*a)));
        made.push((a.loc, text));
    }
    section("Annotations", made);

    let mut made = vec![];
    for g in m.globals.borrow().values().filter(|g| g.is_pub) {
        let mut text = String::new();
        entry(&mut text, g.name, g.name, &Thing::Global(*g, m).show(), &about(Thing::Global(*g, m)));
        made.push((g.loc, text));
    }
    if m.is_library && m.name == "time" {
        let mut text = String::new();
        let (shown, about) = check::builtin("infinity", false);
        entry(&mut text, "infinity", "infinity", &shown, &about);
        made.push((Loc::default(), text));
    }
    section("Constants", made);

    let mut made: Vec<(Loc, String)> = vec![];
    for all in m.funcs.borrow().values() {
        let mut all: Vec<Ref<Func>> = all.iter().filter(|f| f.is_pub).copied().collect();
        all.sort_by_key(|f| f.loc);
        let Some(first) = all.first() else { continue };
        let odd = Thing::Func(*first).show();
        let shown = if odd == format!("fn {}", signature(first)) { all.iter().map(|f| Thing::Func(*f).show()).collect::<Vec<_>>().join("\n") } else { odd };
        let mut text = String::new();
        entry(&mut text, first.name, first.name, &shown, &about(Thing::Func(*first)));
        made.push((first.loc, text));
    }
    section("Functions", made);
    with_overview(out)
}

/// What needs no module.
pub fn builtins() -> String {
    let mut out = "# Without a module\n\nThese names are there in every file, without an import.\n".to_string();
    let all = check::builtin_names();
    let is_type = |name: &str| all.iter().any(|(n, is_type)| *n == name && *is_type);
    for (title, wants) in [("Types", true), ("Making values", false)] {
        write!(out, "\n## {title}\n").unwrap();
        for (name, _) in all.iter().filter(|(_, t)| *t == wants) {
            let (shown, about) = check::builtin(name, wants);
            let anchor = if !wants && is_type(name) { format!("make-{name}") } else { name.to_string() };
            entry(&mut out, name, &anchor, &shown, &about);
        }
    }
    with_overview(out)
}
