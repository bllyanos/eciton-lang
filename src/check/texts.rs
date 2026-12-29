//! The texts of a program in several languages. `import texts` makes a module out of the files in `locales`, one
//! for each language, with a function for every text. So a mistake in one of them is found like any other.

use super::builtins::LIBRARY;
use super::module::{made_from, Problem};
use super::tree::Module;
use super::Project;
use crate::rt::data::Data;
use crate::rt::yaml;
use crate::syntax::{self, keep, Loc, Str, KEYWORDS};
use crate::watch::Look;
use std::fmt::Write;

pub const NAME: &str = "texts";
pub const FOLDER: &str = "locales";
/// Says how many there are, and so which form of a text fits.
const COUNT: &str = "count";
const FORMS: [&str; 3] = ["zero", "one", "other"];
/// Names that the module itself needs.
const TAKEN: [&str; 4] = ["locale", "locales", "offered", "which"];

struct Language {
    file: Str,
    code: Str,
    tag: Str,
    texts: Vec<Text>,
}

/// One form, or several by how many there are.
struct Text {
    key: String,
    line: u32,
    forms: [Option<Vec<Part>>; 3],
    is_plural: bool,
}

#[derive(Debug, PartialEq)]
enum Part {
    Plain(String),
    Value(String),
}

impl Text {
    fn values(&self) -> impl Iterator<Item = &str> {
        self.forms.iter().flatten().flatten().filter_map(|p| match p { Part::Value(name) => Some(name.as_str()), Part::Plain(_) => None })
    }
}

/// The tags in library/locales.terium.
fn tags() -> Vec<Str> {
    let code = LIBRARY.iter().find(|l| l.0 == FOLDER).unwrap().1;
    code.split_once("\nTAGS = [").unwrap().1.split_once(']').unwrap().0.split('"').skip(1).step_by(2).collect()
}

/// `id` and `id-ID` are the same, as in `locales.get`.
fn tag_of(name: &str) -> Option<Str> {
    let usual = match name { "en" => "en-US", "ms" => "ms-MY", _ => name };
    let all = tags();
    all.iter().find(|t| **t == usual).or_else(|| all.iter().find(|t| t.split_once('-').unwrap().0 == usual)).copied()
}

fn language(tag: &str) -> &str {
    tag.split('-').next().unwrap()
}

/// Whether a language has a form of its own for one, and when it is that.
fn one(tag: &str) -> (bool, &'static str) {
    match language(tag) {
        // All but those that end with 4, 6 or 9. Squares have no sign.
        "fil" => (true, "count % 10 * (count % 10) != 16 and count % 10 * (count % 10) != 36 and count % 10 * (count % 10) != 81"),
        "en" | "pt" => (true, "count == 1 or count == -1"),
        // Somebody can write one anyway, like "satu barang".
        _ => (false, "count == 1 or count == -1"),
    }
}

/// Whether a package or the project has texts, in the folder where its `src` is.
pub fn there(project: &Project, home: &str) -> bool {
    let folder = folder(home);
    let inside = |f: &String| f.strip_prefix(&folder).is_some_and(|rest| rest.starts_with('/'));
    project.open.keys().any(inside) || project.place(&folder).is_dir()
}

fn folder(home: &str) -> String {
    if home.is_empty() { FOLDER.into() } else { format!("{home}/{FOLDER}") }
}

fn fail<T>(file: Str, line: u32, message: String) -> Result<T, Problem> {
    Err(Problem { file, error: syntax::Error { loc: Loc { line, col: 1 }, message } })
}

/// Reads all the languages. The one that others are measured by comes first: English, if there is one.
fn read(project: &Project, home: &str) -> Result<Vec<Language>, Problem> {
    let folder = folder(home);
    let start = format!("{folder}/");
    let mut files: Vec<String> = project.open.keys().filter(|f| f.starts_with(&start)).cloned().collect();
    let place = project.place(&folder);
    project.sees(&place, Look::Folder);
    files.extend(place.read_dir().into_iter().flatten().flatten().map(|e| start.clone() + &e.file_name().to_string_lossy()));
    files.sort();
    files.dedup();
    let mut all: Vec<Language> = vec![];
    for file in files {
        let name = &file[start.len()..];
        let Some((name, ending)) = name.rsplit_once('.').filter(|n| !n.0.is_empty()) else { continue };
        let file = keep(file.clone());
        if ending == "yml" { return fail(file, 1, format!("the texts of a language are in a file that ends with .yaml: call this one {name}.yaml")) }
        if ending != "yaml" { continue }
        let Some(tag) = tag_of(name) else { return fail(file, 1, format!("there is no locale `{name}`. A file is called like its language, as in id.yaml or en-GB.yaml, and there are: {}", tags().join(", "))) };
        if let Some(other) = all.iter().find(|l| l.tag == tag) { return fail(file, 1, format!("{} is for {tag} as well", other.file)) }
        let code = match project.open.get(file) {
            Some(text) => text.clone(),
            None => {
                let there = project.place(file);
                project.sees(&there, Look::File);
                std::fs::read_to_string(there).or_else(|e| fail(file, 1, format!("cannot read {file}: {e}")))?
            }
        };
        let code = keep(code);
        all.push(Language { file, code, tag, texts: texts_in(file, code)? });
    }
    all.sort_by_key(|l| language(l.tag) != "en");
    if all.is_empty() { return fail(keep(folder.clone()), 1, format!("there are no texts in {folder}. It needs a file for every language, like {folder}/en.yaml")) }
    Ok(all)
}

fn texts_in(file: Str, code: Str) -> Result<Vec<Text>, Problem> {
    let mut documents = yaml::parse(code).or_else(|bad| {
        let line = code.as_bytes()[..bad.at.min(code.len())].iter().filter(|b| **b == b'\n').count() as u32 + 1;
        fail(file, line, bad.message)
    })?;
    let all = match (documents.pop(), documents.is_empty()) {
        (Some(Data::Map(all)), true) => all,
        (None | Some(Data::Null), true) => vec![],
        _ => return fail(file, 1, "a file with texts has their names and the texts, like `welcome: \"Hello!\"`".into()),
    };
    all.into_iter().map(|(key, value)| {
        let line = line_of(code, &key);
        macro_rules! bad { ($message:expr) => { fail(file, line, $message) } }
        if !is_name(&key) { return bad!(format!("`{key}` cannot be the name of a text, as it becomes a function: write it like `order_sent`")) }
        if TAKEN.contains(&&*key) { return bad!(format!("the module `texts` needs the name `{key}` for itself")) }
        let form = |value: Data| match value {
            Data::Text(text) => parts(&text).or_else(|why| bad!(format!("`{key}`: {why}"))),
            Data::Null => bad!(format!("`{key}` has no text. One that is empty on purpose is `\"\"`")),
            Data::Map(_) | Data::List(_) => bad!(format!("`{key}` has to be a text, or its forms `zero`, `one` and `other`")),
            _ => bad!(format!("`{key}` is no text: put it into quotes")),
        };
        let mut forms = [None, None, None];
        let has_forms = matches!(value, Data::Map(_));
        match value {
            Data::Map(all) => for (name, value) in all {
                let Some(i) = FORMS.iter().position(|f| *f == name) else { return bad!(format!("`{key}` has the forms `zero`, `one` and `other`, and no `{name}`. Texts are not in groups: `{key}_{name}` can be one")) };
                forms[i] = Some(form(value)?);
            },
            value => forms[2] = Some(form(value)?),
        }
        if forms[2].is_none() { return bad!(format!("`{key}` needs the form `other`, for every number that has none of its own")) }
        let mut text = Text { line, forms, is_plural: has_forms, key: key.to_string() };
        // It is a number in every language, whether one of them has forms or not.
        text.is_plural = has_forms || text.values().any(|n| n == COUNT);
        if let Some(name) = text.values().find(|n| TAKEN.contains(n)) { return bad!(format!("`{{{name}}}` in `{key}` needs another name, as the function has a `{name}` already")) }
        Ok(text)
    }).collect()
}

fn is_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !KEYWORDS.contains(&s)
}

/// Keys of the file itself stand at the start of a line.
fn line_of(code: &str, key: &str) -> u32 {
    let is_it = |line: &str| {
        let line = line.trim_start_matches('\u{feff}');
        let after = ["", "\"", "'"].iter().find_map(|q| line.strip_prefix(q)?.strip_prefix(key)?.strip_prefix(q));
        after.is_some_and(|rest| rest.trim_start().starts_with(':'))
    };
    code.lines().position(is_it).map_or(1, |i| i as u32 + 1)
}

/// `Hello, {name}!`, where `{{` is a brace.
fn parts(text: &str) -> Result<Vec<Part>, String> {
    let (mut out, mut plain, mut rest) = (vec![], String::new(), text);
    while let Some(i) = rest.find(['{', '}']) {
        plain.push_str(&rest[..i]);
        let brace = &rest[i..i + 1];
        rest = &rest[i + 1..];
        if let Some(after) = rest.strip_prefix(brace) {
            plain.push_str(brace);
            rest = after;
            continue;
        }
        let name = rest.split_once('}').filter(|_| brace == "{");
        let Some((name, after)) = name else { return Err(format!("a `{brace}` that belongs to the text is written twice, as `{brace}{brace}`")) };
        if !is_name(name) { return Err(format!("`{{{name}}}` is no name for a value, which is like `{{name}}`. A brace that belongs to the text is written twice")) }
        if !plain.is_empty() { out.push(Part::Plain(std::mem::take(&mut plain))) }
        out.push(Part::Value(name.into()));
        rest = after;
    }
    plain.push_str(rest);
    if !plain.is_empty() { out.push(Part::Plain(plain)) }
    Ok(out)
}

fn quoted<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
}

/// Every language has the same texts, with the same values in them.
fn compare(all: &[Language]) -> Result<(), Problem> {
    let first = &all[0];
    for l in &all[1..] {
        let lacks = |a: &Language, b: &Language| quoted(a.texts.iter().filter(|t| b.texts.iter().all(|o| o.key != t.key)).map(|t| t.key.as_str()));
        let missing = lacks(first, l);
        if !missing.is_empty() { return fail(l.file, 1, format!("this has no {missing}, and {} does", first.file)) }
        if let Some(more) = l.texts.iter().find(|t| first.texts.iter().all(|o| o.key != t.key)) { return fail(l.file, more.line, format!("{} has no {}", first.file, lacks(l, first))) }
    }
    for t in &first.texts {
        let same: Vec<(&Language, &Text)> = all.iter().map(|l| (l, l.texts.iter().find(|o| o.key == t.key).unwrap())).collect();
        let is_plural = same.iter().any(|(_, t)| t.is_plural);
        for (l, own) in &same {
            // How many there are can be said by the text itself: "one thing".
            let counts = |name: &&str| !(is_plural && *name == COUNT);
            if let Some(name) = t.values().filter(counts).find(|n| own.values().all(|o| o != *n)) { return fail(l.file, own.line, format!("`{}` has no `{{{name}}}` here, and it does in {}", t.key, first.file)) }
            if let Some(name) = own.values().filter(counts).find(|n| t.values().all(|o| o != *n)) { return fail(l.file, own.line, format!("`{}` has a `{{{name}}}` here, and not in {}", t.key, first.file)) }
            if is_plural && one(l.tag).0 && own.forms[1].is_none() { return fail(l.file, own.line, format!("`{}` depends on `{{count}}`, and {} has another form for one thing: write `one` and `other`, or give a number that only stands there another name", t.key, l.tag)) }
        }
    }
    Ok(())
}

/// Which language somebody gets who has another locale, like `locales.choose` does it.
fn chosen(tag: &str, all: &[Language]) -> usize {
    let same = |l: &&Language| language(l.tag) == language(tag);
    let british = all.iter().position(|l| language(tag) == "en" && l.tag == "en-GB");
    all.iter().position(|l| l.tag == tag).or(british).or_else(|| all.iter().position(|l| same(&l))).unwrap_or(0)
}

fn literal(parts: &[Part], is_plural: bool) -> String {
    let mut out = String::from("\"");
    for p in parts {
        match p {
            Part::Value(name) if is_plural && name == COUNT => out.push_str("#{locales.number(locale, count)}"),
            Part::Value(name) => write!(out, "#{{{name}}}").unwrap(),
            Part::Plain(text) => for c in text.chars() {
                if matches!(c, '"' | '\\' | '#') || c.is_control() { write!(out, "\\u{{{:x}}}", c as u32).unwrap() } else { out.push(c) }
            },
        }
    }
    out + "\""
}

/// The module `texts` of the project or a package.
pub fn module(project: &Project, home: &str) -> Result<Module, Problem> {
    let all = read(project, home)?;
    compare(&all)?;
    let (first, mut source, mut line) = (&all[0], String::new(), 1);
    let mut keys: Vec<&Text> = first.texts.iter().collect();
    keys.sort_by_key(|t| t.line);
    for t in keys {
        // Every function is where its text is in the first file, so a name leads there.
        while line < t.line { source.push('\n'); line += 1 }
        let same: Vec<&Text> = all.iter().map(|l| l.texts.iter().find(|o| o.key == t.key).unwrap()).collect();
        let is_plural = same.iter().any(|t| t.is_plural);
        let mut params = String::from("locale: locales.Locale");
        let mut seen: Vec<&str> = vec![];
        if is_plural { seen.push(COUNT); params += ", count: Int" }
        for name in t.values() { if !seen.contains(&name) { seen.push(name); write!(params, ", {name}: String").unwrap() } }
        write!(source, "pub fn {}({params}) String, do: ", t.key).unwrap();
        // The first one stands for all others.
        for (i, own) in same.iter().enumerate().skip(1) { write!(source, "{} which(locale) == {i} do {} ", if i == 1 { "if" } else { "elsif" }, in_forms(own, all[i].tag, is_plural)).unwrap() }
        let usual = in_forms(same[0], first.tag, is_plural);
        source += &if all.len() == 1 { usual } else { format!("else {usual} end") };
        source.push('\n');
        line += 1;
    }
    // The rest is in none of the lines of the file.
    let end = first.code.lines().count() as u32 + 1;
    while line < end { source.push('\n'); line += 1 }
    let offered: Vec<String> = all.iter().map(|l| format!("locales.Locale(tag: \"{}\")", l.tag)).collect();
    write!(source, "\npub fn offered() List[locales.Locale], do: [{}]\n", offered.join(", ")).unwrap();
    if all.len() > 1 && !first.texts.is_empty() {
        source += "\nfn which(locale: locales.Locale) Int do\n  match locale.tag do\n";
        for tag in tags() { writeln!(source, "    \"{tag}\" -> {}", chosen(tag, &all)).unwrap() }
        source += "    tag -> panic(\"there is no locale `#{tag}`. `locales.get` finds one\")\n  end\nend\n";
    }
    let source = keep(source);
    // Only a name could be a mistake in there, and those were looked at.
    let program = syntax::parse(source).or_else(|e| fail(first.file, e.loc.line, format!("Tetramorium made a mistake with these texts: {}", e.message)))?;
    let program = &*Box::leak(Box::new(program));
    Ok(made_from(NAME, first.file, first.code, program, source, all.iter().map(|l| (l.file, l.code)).collect()))
}

fn in_forms(t: &Text, tag: &str, is_plural: bool) -> String {
    let form = |i: usize| t.forms[i].as_ref().map(|parts| literal(parts, is_plural));
    let other = form(2).unwrap();
    let cases: Vec<String> = [(0, "count == 0"), (1, one(tag).1)].iter().filter_map(|(i, when)| Some(format!("if {when} do {} ", form(*i)?))).collect();
    if cases.is_empty() { return other }
    format!("({}else {other} end)", cases.join("els"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_text_apart() {
        let value = |s: &str| Part::Value(s.into());
        let plain = |s: &str| Part::Plain(s.into());
        assert_eq!(parts("Hi, {name}!"), Ok(vec![plain("Hi, "), value("name"), plain("!")]));
        assert_eq!(parts("{a}{b}"), Ok(vec![value("a"), value("b")]));
        assert_eq!(parts("{{{a}}} #{a}"), Ok(vec![plain("{"), value("a"), plain("} #"), value("a")]));
        assert_eq!(parts(""), Ok(vec![]));
        for bad in ["{", "}", "{ name }", "{Name}", "{end}", "a {b", "{}"] { assert!(parts(bad).is_err(), "{bad}") }
    }

    #[test]
    fn knows_the_languages() {
        assert_eq!(tags().len(), 14);
        for (name, tag) in [("id", "id-ID"), ("en", "en-US"), ("en-GB", "en-GB"), ("ms", "ms-MY"), ("fil", "fil-PH"), ("pt-TL", "pt-TL")] { assert_eq!(tag_of(name), Some(tag)) }
        assert_eq!(tag_of("fr"), None);
        assert_eq!(tag_of("en-AU"), None);
    }
}
