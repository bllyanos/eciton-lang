//! What an editor offers while somebody types: what fits at the cursor, the best of it first.
//!
//! The file is mostly broken at that moment. So a name that no program has is written where the cursor is, the rest of
//! the declaration is mended until it can be read, and the checker says what it knew there.

use crate::check::{self, Actor, Head, Here, Look, Module, Ref, Thing, Ty, HERE};
use crate::lsp::{import_edit, imports, is_part, project, split, width};
use crate::syntax::{self, Str};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What the editor can do, and why it asks.
#[derive(Clone, Copy, Default)]
pub struct Editor {
    pub snippets: bool,
    /// It can show what a call takes, right after a name was completed.
    pub shows_calls: bool,
    /// It only asks because of a space, so there has to be a good reason to say something.
    pub is_space: bool,
}

/// Every look takes some time, and the first ones say the most.
const MOST_LOOKS: usize = 4;
const MOST_FOUND: usize = 60;

// ---- where the cursor is

enum Open {
    /// `(`, `[`, `{`, or `#` for `#{` in a text, which ends with these quotes. And where it stands.
    Bracket(char, usize, &'static str),
    /// A `do`, and where its line begins.
    Block(usize),
}

/// What is still open at the end of some code.
#[derive(Default)]
struct Scan {
    open: Vec<Open>,
    in_text: bool, // or in a comment
}

fn scan(code: &str) -> Scan {
    let mut open: Vec<Open> = vec![];
    let mut text: Option<(&'static str, bool)> = None; // its quotes, and whether `\` means something
    let (mut i, mut line) = (0, 0);
    while let Some(c) = code[i..].chars().next() {
        let rest = &code[i..];
        let at = i;
        i += c.len_utf8();
        if c == '\n' { line = i }
        if let Some((quotes, escapes)) = text {
            if c == '\\' && escapes { i += code[i..].chars().next().map_or(0, char::len_utf8) }
            else if escapes && rest.starts_with("#{") {
                open.push(Open::Bracket('#', at, quotes));
                i += 1;
                text = None;
            } else if rest.starts_with(quotes) {
                i += quotes.len() - 1;
                text = None;
            }
            continue;
        }
        match c {
            '"' => {
                let quotes = if rest.starts_with("\"\"\"") { "\"\"\"" } else { "\"" };
                i += quotes.len() - 1;
                let word = &code[..at][code[..at].trim_end_matches(is_part).len()..];
                text = Some((quotes, word != "r"));
            }
            '#' => match rest.find('\n') {
                Some(end) => i = at + end,
                None => return Scan { open, in_text: true },
            },
            '(' | '[' | '{' => open.push(Open::Bracket(c, at, "")),
            ')' | ']' | '}' => {
                while let Some(last) = open.pop() {
                    match last {
                        Open::Bracket('#', _, quotes) => text = Some((quotes, true)),
                        Open::Bracket(..) => {}
                        // Somebody forgot an `end`.
                        Open::Block(_) => continue,
                    }
                    break;
                }
            }
            c if is_part(c) => {
                let word = &rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())];
                i = at + word.len();
                if code[..at].ends_with('.') { continue }
                if word == "do" && !code[i..].starts_with(':') { open.push(Open::Block(line)) }
                if word == "end" && let Some(k) = open.iter().rposition(|o| matches!(o, Open::Block(_))) { open.truncate(k) }
            }
            _ => {}
        }
    }
    Scan { open, in_text: text.is_some() }
}

/// What has to follow so that code can be read that ends in the middle, with something in between.
fn close(open: &[Open], between: &str) -> String {
    let mut out = String::new();
    let mut between = Some(between);
    for o in open.iter().rev() {
        match o {
            Open::Bracket('(', ..) => out.push(')'),
            Open::Bracket('[', ..) => out.push(']'),
            Open::Bracket('{', ..) => out.push('}'),
            Open::Bracket(_, _, quotes) => {
                out.push('}');
                out.push_str(quotes);
            }
            Open::Block(_) => {
                out.push_str(between.take().unwrap_or(""));
                out.push_str("\nend");
            }
        }
    }
    out.push_str(between.unwrap_or(""));
    out
}

/// The word that a text ends with, or its last sign.
fn last_word(text: &str) -> &str {
    let text = text.trim_end();
    let start = text.trim_end_matches(is_part).len();
    if start < text.len() { return &text[start..] }
    ["|>", "->", "!?"].into_iter().find(|s| text.ends_with(s)).unwrap_or_else(|| text.char_indices().next_back().map_or("", |(i, _)| &text[i..]))
}

// ---- which values fit

/// How well a value fits where a type is written: not at all, as anything does, or exactly.
fn fit(want: Ty, have: Ty) -> u32 {
    let (want, have) = (want.now(), have.now());
    match (want.head, have.head) {
        (Head::Param(p), _) => return if p.bounds.iter().all(|b| !matches!(have.head, Head::Param(_)) && have.can(*b)) { 1 + (!p.bounds.is_empty()) as u32 } else { 0 },
        (_, Head::Param(_)) => return 1,
        (_, Head::Invalid | Head::Never) | (Head::Never, _) => return 0,
        // The call was not finished, so nobody found out what it is.
        (Head::Invalid, _) => return 1,
        (Head::Open, _) | (_, Head::Open) => return 1,
        (Head::Address(_), Head::Address(_)) => return if check::fits(want, have) { 3 } else { 0 },
        _ => {}
    }
    if want.is_whole() && have.is_whole() && (want.head == have.head || want.is(Head::Number) || have.is(Head::Number)) { return 3 }
    if want.head != have.head || want.args.len() != have.args.len() { return 0 }
    if want.args.iter().zip(&have.args).all(|(w, h)| fit(w, h) > 0) { 3 } else { 0 }
}

/// Nothing is known, or it says nothing.
fn is_vague(t: Ty) -> bool {
    matches!(t.head(), Head::Open | Head::Invalid | Head::Never | Head::Param(_) | Head::Unit)
}

fn type_of(thing: &Thing) -> Option<Ty> {
    Some(match thing {
        Thing::Var(v) => v.ty,
        Thing::State(s) => s.ty,
        Thing::Global(g, _) => g.ty.get().copied()?,
        Thing::Func(f) => f.ret,
        Thing::Field(_, _, t) => t,
        _ => return None,
    })
}

/// The actor that an address leads to.
fn home(t: Ty) -> Option<Ref<Actor>> {
    match t.head() { Head::Address(a) => a, _ => None }
}

/// What one of several is called: `users` has a `user`.
fn single(name: &str) -> Option<String> {
    let name = name.rsplit(['.', '_']).next()?;
    let one = if let Some(start) = name.strip_suffix("ies") { format!("{start}y") }
        else if ["sses", "xes", "ches", "shes"].iter().any(|e| name.ends_with(e)) { name[..name.len() - 2].into() }
        else { name.strip_suffix('s').filter(|n| !n.ends_with('s'))?.into() };
    (one.len() > 1 && one.starts_with(|c: char| c.is_alphabetic()) && !syntax::KEYWORDS.contains(&&*one)).then_some(one)
}

// ---- what is offered

/// Everything that is known while the list is made.
struct Making<'a> {
    text: &'a str,
    line: u32, // counted from 0
    editor: Editor,
    own: Option<Ref<Module>>,
    here: Here,
    word: &'a str,
    /// A bracket follows already, so only the name is missing.
    has_bracket: bool,
    is_pipe: bool,
    list: Vec<Value>,
}

/// A piece of code with places to fill in, in the way editors write that.
fn plain(text: &str) -> String {
    text.replace('\\', "\\\\").replace('$', "\\$").replace('}', "\\}")
}

impl Making<'_> {
    fn item(&self, label: &str, kind: u32, rank: &str, code: Option<String>) -> Value {
        let mut item = json!({ "label": label, "kind": kind, "sortText": format!("{rank}{label}") });
        if let Some(code) = code {
            // Without places to fill in, the name has to do.
            if self.editor.snippets { (item["insertText"], item["insertTextFormat"]) = (code.into(), 2.into()) }
        }
        item
    }

    fn described(&self, thing: &Thing, label: &str, rank: &str, code: Option<String>) -> Value {
        let is_open = code.as_ref().is_some_and(|c| c.contains("($"));
        let mut item = self.item(label, crate::lsp::kind_of(thing), rank, code);
        item["detail"] = thing.show().into();
        if let Some(about) = self.own.map(|m| thing.about(m)).filter(|a| !a.is_empty()) { item["documentation"] = json!({ "kind": "markdown", "value": crate::lsp::without_hidden(&about) }) }
        if is_open && self.editor.shows_calls { item["command"] = json!({ "title": "", "command": "editor.action.triggerParameterHints" }) }
        item
    }

    /// `name($0)`, or `name()` if there is nothing to say.
    fn called(&self, name: &str, takes: usize) -> Option<String> {
        if self.has_bracket { return None }
        Some(if takes == 0 { format!("{name}()") } else { format!("{name}($0)") })
    }

    fn code_of(&self, thing: &Thing) -> Option<String> {
        match thing {
            Thing::Func(f) => {
                let takes = if f.in_rust == Some("print") { 9 } else { f.params.len() };
                // Where a function is wanted, it stands without its brackets.
                let wants = self.here.want.map(|t| t.now()).filter(|t| t.head == Head::Function && t.args.len() == takes + 1);
                if wants.is_some() { None } else { self.called(f.name, takes - (self.is_pipe && takes > 0) as usize) }
            }
            Thing::Shape(s) if self.has_bracket || s.fields.is_empty() => None,
            Thing::Shape(s) if s.def.is_struct() => {
                let needed: Vec<_> = s.fields.iter().filter(|f| f.default.get().is_none() && f.node.is_none()).collect();
                let all = needed.iter().enumerate().map(|(i, f)| format!("{}: ${}", f.name, i + 1)).collect::<Vec<_>>().join(", ");
                Some(format!("{}({})", s.name, if all.is_empty() { "$0".into() } else { all }))
            }
            Thing::Shape(s) => Some(format!("{}({})", s.name, places(s.fields.iter().map(|f| f.name)))),
            Thing::Builtin(name) if *name != "None" && *name != "infinity" => self.called(name, 1),
            Thing::Registry(r) => self.called(r.name, 1),
            Thing::Annotation(a) if a.params.all().is_empty() => None,
            Thing::Annotation(a) => self.called(a.name, 1),
            _ => None,
        }
    }

    /// An import that comes along, if this file does not have it yet.
    fn with_import(&self, mut item: Value, m: Ref<Module>) -> Value {
        if m.is_library && self.own.is_some_and(|o| o != m && !o.is_library) && !imports(self.text, m.name) {
            let mut edits = item["additionalTextEdits"].as_array().cloned().unwrap_or_default();
            edits.push(import_edit(self.text, &[m.name]));
            item["additionalTextEdits"] = edits.into();
            item["labelDetails"] = json!({ "description": format!("import {}", m.name) });
        }
        item
    }

    fn words(&mut self, words: &[&str], rank: &str) {
        for w in words {
            let code = SNIPPETS.iter().find(|s| s.0 == *w).map(|s| s.1.to_string());
            let item = self.item(w, 14, rank, code);
            self.list.push(item);
        }
    }
}

/// `${1:name}, ${2:age}`
fn places<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.enumerate().map(|(i, n)| format!("${{{}:{n}}}", i + 1)).collect::<Vec<_>>().join(", ")
}

/// Words that begin something with more than one line.
const SNIPPETS: &[(&str, &str)] = &[
    ("if", "if ${1:condition} do\n  $0\nend"),
    ("match", "match ${1:value} do\n  $0\nend"),
    ("for", "for ${1:item} in ${2:list} do\n  $0\nend"),
    ("while", "while ${1:condition} do\n  $0\nend"),
    ("loop", "loop do\n  $0\nend"),
    ("return", "return $0"),
    ("spawn", "spawn $0"),
    ("call", "call $0"),
    ("cast", "cast $0"),
    ("not", "not $0"),
    ("defer", "defer $0"),
    ("delegate", "delegate $0"),
    ("next", "next with (${1:name}: $0)"),
    ("reply", "reply ${1:value} with (${2:name}: $0)"),
    ("else", "else"),
    ("elsif", "elsif ${1:condition} do\n  $0"),
];

/// What can stand at the left edge of a file.
const DECLARATIONS: &[(&str, &str, &str)] = &[
    ("fn", "a function", "fn ${1:name}($2) do\n  $0\nend"),
    ("import", "another module", "import $0"),
    ("struct", "values with several fields", "struct ${1:Name} do\n  ${2:name}: ${0:String}\nend"),
    ("type", "one of several variants", "type ${1:Name} =\n  | ${2:First}\n  | ${0:Second}"),
    ("actor", "state of its own, and messages", "actor ${1:Name} do\n  state ${2:count}: ${3:Int} = ${4:0}\n\n  $0\nend"),
    ("test", "a check for `eciton test`", "test \"${1:name}\" do\n  $0\nend"),
    ("pub", "for other modules too", "pub $0"),
    ("registry", "names for actors", "registry ${1:names}: ${0:Actor}"),
    ("supervisor", "restarts actors that crash", "supervisor ${1:Name} do\n  $0\nend"),
    ("protocol", "messages that several actors accept", "protocol ${1:Name} do\n  on ${0:Message}\nend"),
    ("trait", "functions that several types have", "trait ${1:Name} do\n  fn ${2:name}(${3:value}: Self) ${0:String}\nend"),
    ("impl", "the functions of a trait for a type", "impl ${1:Trait} for ${2:Type} do\n  $0\nend"),
    ("newtype", "a type of its own for one value", "newtype ${1:Name} = ${0:Int}"),
    ("alias", "another name for a type", "alias ${1:Name} = ${0:Type}"),
    ("annotation", "a note for types and fields", "annotation ${1:Name}(${0:value: String})"),
    ("extern", "functions of a C library", "extern $0"),
];

/// Words that a value can begin with, and those that only stand where a line begins.
const VALUES: &[&str] = &["true", "false", "None", "if", "match", "not", "call", "cast", "spawn", "self"];
const STATEMENTS: &[&str] = &["if", "match", "for", "while", "loop", "return", "call", "cast", "spawn", "defer"];

/// The types that programs need most, in this order.
const USUAL: &[&str] = &["String", "Int", "Bool", "List", "Option", "Map", "Result", "Float", "Address", "Decimal", "Bytes"];

/// Says what fits at a place. Null if nobody knows.
pub fn complete(path: &Path, open: &HashMap<PathBuf, String>, line: u32, col: u32, editor: Editor) -> Option<Value> {
    let text = open.get(path)?.clone();
    let lines: Vec<&str> = text.split('\n').collect();
    let (before, after) = split(lines.get(line as usize)?.trim_end_matches('\r'), col);
    let start = before.trim_end_matches(is_part);
    let word = &before[start.len()..];
    let nothing = || Some(json!([]));
    if word.starts_with(|c: char| c.is_ascii_digit()) { return nothing() }
    let starts = syntax::declarations(&text);
    let is_edge = start.is_empty();
    // The declaration around, without the line itself if it could begin another one.
    let from = starts.iter().rev().copied().find(|s| *s < line as usize || *s == line as usize && !is_edge).unwrap_or(0);
    let to = starts.iter().copied().find(|s| *s > line as usize).unwrap_or(lines.len());
    let head = lines[from..line as usize].iter().map(|l| format!("{l}\n")).collect::<String>() + start;
    let found = scan(&head);
    if found.in_text { return nothing() }
    let last = last_word(start);
    if editor.is_space && !["import", "call", "cast", "spawn", "on", "|>", "as"].contains(&last) { return Some(Value::Null) }
    let own_line = start.trim();
    let after_word = after.trim_start_matches(is_part);
    let mut make = Making { text: &text, line, editor, own: None, here: Here::default(), word, has_bracket: after_word.starts_with('('), is_pipe: false, list: vec![] };

    if own_line.starts_with("import ") || own_line == "import" { return Some(modules(&make, path, own_line).into()) }
    let is_quiet = |code: &str| syntax::is_readable(syntax::keep(code.to_string()));
    let whole = |piece: &str| {
        let mut all: Vec<&str> = lines[..from].to_vec();
        all.push(piece);
        all.extend(&lines[to..]);
        all.join("\n")
    };
    let look = |text: String| {
        let mut open = open.clone();
        open.insert(path.to_path_buf(), text);
        let mut p = project(path, &open);
        p.is_mended = true;
        let look = check::look(&p);
        let own = look.modules.iter().copied().find(|m| Some(m.file) == p.main.as_deref().or(p.tests.first().map(String::as_str)));
        (look, own)
    };
    // Without the line that is written now, for what the others leave out.
    let without = || {
        let rest: Vec<&str> = lines.iter().enumerate().map(|(i, l)| if i == line as usize { "" } else { l }).collect();
        look(rest.join("\n"))
    };

    if is_edge && !lines[line as usize].starts_with([' ', ')']) {
        make.clauses(&lines, line as usize, &look);
        for (i, (word, about, code)) in DECLARATIONS.iter().enumerate() {
            let mut item = make.item(word, 14, &format!("2{i:02}"), Some(code.to_string()));
            item["detail"] = (*about).into();
            make.list.push(item);
        }
        let is_start = path.ends_with("src/main.etn") && !lines.iter().any(|l| l.starts_with("fn main("));
        if is_start {
            let item = make.item("fn main", 3, "0", Some("fn main() do\n  $0\nend".into()));
            make.list.push(item);
        }
        return Some(make.list.into());
    }
    if own_line == "on" && crate::lsp::declares(&lines, line as usize) {
        let news = check::NEWS.iter().map(|(name, how, about)| json!({ "label": name, "kind": 23, "detail": format!("on {how}"), "insertText": how, "documentation": about }));
        return Some(news.collect::<Vec<_>>().into());
    }
    if own_line.is_empty() && crate::lsp::declares(&lines, line as usize) {
        for (word, about, code) in [("on", "accepts a message", "on ${1:Message}($2) do\n  $0\nend"), ("state", "what the actor remembers", "state ${1:name}: ${2:Int} = ${0:0}")] {
            let mut item = make.item(word, 14, "0", Some(code.into()));
            item["detail"] = about.into();
            make.list.push(item);
        }
        return Some(make.list.into());
    }

    // Who gets a message comes later, so what is offered says both.
    let is_said = matches!(last, "call" | "cast") && start.ends_with(' ') && !after.contains(" on ");
    let said = start.trim_end().strip_suffix(last).filter(|b| is_said && !b.trim_end().ends_with("|>"));
    let start_of = said.unwrap_or(start);
    let head = if said.is_some() { &head[..head.len() - (start.len() - start_of.len())] } else { &head };
    let is_member = start_of.ends_with('.') && !start_of.ends_with("..");

    let next = lines[line as usize + 1..].iter().copied().find(|l| !l.trim().is_empty()).unwrap_or("");
    // The code around the cursor, mended in every way that could help.
    let brackets = matches!(found.open.last(), Some(Open::Bracket('(', at, _)) if last_word(&head[..*at]) == "with" || syntax::is_upper(last_word(&head[..*at])));
    let is_part_start = brackets && matches!(last, "(" | ",");
    let tail = lines[line as usize + 1..to].iter().map(|l| format!("\n{l}")).collect::<String>();
    let names = if syntax::is_upper(word) { [HERE[1], HERE[0]] } else { HERE };
    let mut texts: Vec<(String, bool)> = vec![];
    let mut add = |piece: String, is_field: bool| if texts.len() < 2 * MOST_LOOKS && is_quiet(&piece) && !texts.iter().any(|t| t.0 == piece) { texts.push((piece, is_field)) };
    if is_part_start {
        add(format!("{head}{}: 0{after_word}{tail}", HERE[0]), true);
        add(format!("{head}{}: 0{}", HERE[0], close(&found.open, "")), true);
    }
    for name in names {
        for more in ["", " -> 0"] { add(format!("{head}{name}{more}{after_word}{tail}"), false) }
    }
    if own_line.starts_with('@') {
        // An annotation belongs to what follows.
        let next = if start.starts_with('@') { "\nstruct Eciton_is_there do\n  x: Int\nend" } else { "\n  x: Int" };
        for name in names { add(format!("{head}{name}{}", close(&found.open, next)), false) }
    }
    for name in names {
        for more in ["", " do\nend", " -> 0", " = 0", " do", ": Int"] { add(format!("{head}{name}{}", close(&found.open, more)), false) }
    }
    if is_member {
        // Nothing can stand here, but what a module has does not depend on that.
        let module = last_word(start_of.trim_end_matches('.'));
        if !module.is_empty() { add(format!("fn eciton_is_there() do\n  {module}.{}\nend", HERE[0]), false) }
    }

    for (piece, is_field) in texts.into_iter().take(MOST_LOOKS) {
        let (look, own) = look(whole(&piece));
        let Look { offers, words, here, modules, .. } = &look;
        (make.own, make.here) = (own, *here);
        let fields = offers.iter().any(|(_, t)| matches!(t, Thing::Field(..) | Thing::State(_)));
        if is_field && !fields { continue }
        if offers.is_empty() && here.before.is_none_or(is_vague) && words.is_none() { continue }
        if is_field {
            make.fields(offers);
        } else if said.is_some() {
            make.messages(offers, last, modules);
        } else if is_member {
            make.members(offers, modules, start_of, col - width(word));
        } else {
            make.names(offers, *words, &Around { head, last, is_line: own_line.is_empty(), open: &found.open, next, modules }, &without);
        }
        return Some(make.list.into());
    }
    // After a whole value, only a few words go on with it.
    if start.ends_with(' ') && last.ends_with(|c: char| is_part(c) || ")]}\"".contains(c)) && !syntax::KEYWORDS.iter().any(|w| *w == last && !["true", "false", "None", "self"].contains(w)) {
        let is_header = |w: &str| own_line.starts_with(w) && !own_line.contains(" do");
        if ["if ", "elsif ", "match ", "for ", "while ", "fn ", "pub fn ", "on "].iter().any(|w| is_header(w)) { make.words(&["do"], "0") }
        if !["fn ", "pub ", "on "].iter().any(|w| is_header(w)) { make.words(&["and", "or", "as", "with"], "1") }
        return Some(make.list.into());
    }
    let is_new_name = ["fn", "struct", "type", "actor", "state", "for", "trait", "protocol", "registry", "alias", "newtype", "supervisor"].contains(&last);
    let is_new_value = matches!(last, "(" | ",") && ["fn ", "pub fn ", "on "].iter().any(|w| own_line.starts_with(w));
    if is_member || is_new_name || is_new_value { nothing() } else { None }
}

struct Around<'a> {
    head: &'a str,
    last: &'a str,
    is_line: bool,
    open: &'a [Open],
    next: &'a str, // the next line that is not empty
    modules: &'a [Ref<Module>],
}

impl Making<'_> {
    /// The fields that are still missing, by name.
    fn fields(&mut self, offers: &[(Str, Thing)]) {
        for (i, (name, thing)) in offers.iter().enumerate().filter(|(_, o)| !HERE.contains(&o.0)) {
            let item = self.described(thing, name, &format!("0{i:02}"), Some(format!("{name}: $0")));
            self.list.push(item);
        }
        let needed: Vec<Str> = offers.iter().filter(|(_, t)| matches!(t, Thing::Field(f, ..) if f.node.is_none())).map(|o| o.0).collect();
        if needed.len() > 1 && self.editor.snippets && self.word.is_empty() {
            let code = needed.iter().enumerate().map(|(i, n)| format!("{n}: ${}", i + 1)).collect::<Vec<_>>().join(", ");
            let mut item = self.item(&needed.iter().map(|n| format!("{n}:")).collect::<Vec<_>>().join(", "), 15, "0 ", Some(code));
            item["detail"] = "all fields".into();
            self.list.push(item);
        }
    }

    /// Messages together with an address in reach that accepts them.
    fn messages(&mut self, offers: &[(Str, Thing)], said: &str, modules: &[Ref<Module>]) {
        let mut seen = HashSet::new();
        let mut add = |make: &mut Self, a: Ref<Actor>, to: Option<(&str, &str)>, near: usize| for h in a.handlers.all().iter().filter(|h| !h.is_news) {
            let f = h.func;
            // `call` waits for an answer, so messages without one come later.
            let fits = (said == "call") != f.ret.is(Head::Unit);
            let label = to.map_or(f.name.to_string(), |t| format!("{} on {}", f.name, t.0));
            if !seen.insert(label.clone()) { continue }
            let what = if f.params.is_empty() { f.name.to_string() } else { format!("{}({})", f.name, places(f.params.iter().map(|p| p.name))) };
            let code = to.map_or(what.clone(), |t| format!("{what} on {}", t.1));
            let mut item = make.described(&Thing::Handler(*h), &label, &format!("{}{near:02}", if fits { 0 } else { 1 }), Some(code));
            item["filterText"] = f.name.into();
            if item.get("insertText").is_none() { item["insertText"] = label.into() }
            make.list.push(item);
        };
        let near = offers.iter().rev().filter(|(_, t)| !matches!(t, Thing::Func(_))).filter_map(|(name, t)| Some((name, home(type_of(t)?)?)));
        for (i, (name, a)) in near.enumerate() {
            add(self, a, Some((name, name)), i.min(96))
        }
        for thing in offers.iter().map(|o| o.1) {
            if let Thing::Registry(r) = thing && let Some(a) = r.holds { add(self, a, Some((&format!("{}(...)", r.name), &format!("{}(${{9:name}})", r.name))), 98) }
        }
        if let Some(a) = self.here.actor { add(self, a, Some(("self", "self")), 97) }
        if !self.list.is_empty() { return }
        // No address is in reach. Then the messages of this program are the best guess.
        let own = |a: &Ref<Actor>| Some(a.module) == self.own;
        let all: Vec<_> = modules.iter().filter(|m| !m.is_library).flat_map(|m| m.all_actors.borrow().clone()).collect();
        let near: Vec<_> = all.iter().copied().filter(own).chain(all.iter().copied().filter(|a| a.is_pub && !own(a))).collect();
        for a in near { add(self, a, None, 99) }
    }

    /// What comes after a dot: fields, what a module has, or functions that take the value before it.
    fn members(&mut self, offers: &[(Str, Thing)], modules: &[Ref<Module>], start: &str, col: u32) {
        let before = self.here.before;
        let of_value = offers.iter().any(|(_, t)| matches!(t, Thing::Field(..) | Thing::Handler(_)));
        // `list |> lists.`
        self.is_pipe = !of_value && last_word(start.trim_end_matches('.').trim_end_matches(is_part)) == "|>";
        let home = if of_value || before.is_some() && !self.is_pipe { None } else { modules.iter().copied().find(|m| m.is_library && m.name == last_word(start.trim_end_matches('.'))) };
        let mut seen = HashSet::new();
        for (name, thing) in offers.iter().filter(|o| !HERE.contains(&o.0)) {
            if !seen.insert(*name) { continue }
            let rank = match (thing, before) {
                (Thing::Func(f), Some(t)) if self.is_pipe => match f.params.first().map_or(0, |p| fit(p.ty, t)) { 3 => "0", 0 => "2", _ => "1" },
                (Thing::Func(f), _) if self.wants(f.ret) => "0",
                _ => "1",
            };
            let code = self.code_of(thing);
            let mut item = self.described(thing, name, rank, code);
            if let Some(m) = home { item = self.with_import(item, m) }
            self.list.push(item);
        }
        self.list.sort_by(|a, b| a["label"].as_str().cmp(&b["label"].as_str()));
        if self.is_pipe || !self.editor.snippets { return }
        let Some(t) = before.filter(|t| !is_vague(t)) else { return };
        // `name.` becomes `strings.length(name)`.
        // Behind the name of a type stand its fields.
        let Some(value) = value_before(start).filter(|v| !syntax::is_upper(last_word(v))) else { return };
        let line = self.line;
        for (f, rank) in self.taking(t, modules, true) {
            let name = self.full_name(f);
            let more = if f.params.len() > 1 { ", $0" } else { "" };
            let mut item = self.described(&Thing::Func(f), &name, &format!("3{rank}"), Some(format!("{name}({}{more})", plain(value))));
            item["filterText"] = f.name.into();
            let end = json!({ "line": line, "character": col });
            item["additionalTextEdits"] = json!([{ "range": { "start": { "line": line, "character": col - width(value) - 1 }, "end": end }, "newText": "" }]);
            let item = self.with_import(item, f.module);
            self.list.push(item);
        }
    }

    fn wants(&self, t: Ty) -> bool {
        self.here.want.is_some_and(|w| !is_vague(w) && !is_vague(t) && fit(w, t) == 3)
    }

    /// How this file writes the name of a function.
    fn full_name(&self, f: Ref<check::Func>) -> String {
        if Some(f.module) == self.own { f.name.into() } else { format!("{}.{}", f.module.name, f.name) }
    }

    /// The functions that this file can reach.
    fn reach(&self, modules: &[Ref<Module>]) -> Vec<Ref<check::Func>> {
        let Some(own) = self.own else { return vec![] };
        let is_near = |m: &Ref<Module>| *m == own || m.is_library || own.imports.borrow().values().any(|i| i == m);
        let mut seen = HashSet::new();
        modules.iter().filter(|m| is_near(m) && m.texts.is_none()).flat_map(|m| m.all_funcs.borrow().iter().filter(|f| f.is_pub || *m == own).copied().collect::<Vec<_>>())
            .filter(|f| f.of.is_none() && f.name != "eciton_is_there" && seen.insert((f.module.name, f.name, f.params.len()))).collect()
    }

    /// The functions that take such a value first, and how near they are.
    fn taking(&self, t: Ty, modules: &[Ref<Module>], is_short: bool) -> Vec<(Ref<check::Func>, u32)> {
        let mut seen = HashSet::new();
        self.reach(modules).into_iter().filter_map(|f| {
            let how = fit(f.params.first()?.ty, t);
            let name = (f.module.is_library && Some(f.module) != self.own).then(|| (f.module.name, f.name));
            // These take anything, and are good to know.
            let is_common = matches!(name, Some(("strings", "from") | ("io", "print") | ("json", "write")));
            if how < 3 && !is_common || !seen.insert((f.module.name, f.name)) && is_short { return None }
            // Many functions take a text or a number that means something else to them, like a path.
            let is_home = check::home(t) == Some(f.module.name);
            if f.module.is_library && name.is_some() && !is_home && !is_common && t.def().is_none() && home(t).is_none() { return None }
            Some((f, if is_home { 0 } else if is_common { 3 } else if name.is_none() { 1 } else if imports(self.text, f.module.name) { 1 } else { 2 }))
        }).collect()
    }

    fn names(&mut self, offers: &[(Str, Thing)], words: Option<&'static [&'static str]>, at: &Around, without: &dyn Fn() -> (Look, Option<Ref<Module>>)) {
        if at.last == "spawn" { return self.actors(offers) }
        if let Some(words) = words {
            // Only this can stand here: a type, a variant, or what an annotation takes.
            if !self.arms(offers, at, without) { self.few(offers) }
            return self.words(words, if words.contains(&"true") { "0" } else { "5" });
        }
        if at.last == "@" { return self.few(offers) }
        if at.last == "|>" { self.steps(at.modules) }
        let want = self.here.want.filter(|t| !is_vague(t));
        if at.last != "|>" { self.lambda(at) }
        // A message that is said already says who can get it.
        let message = (at.last == "on").then(|| at.head.rsplit("call ").next().unwrap().rsplit("cast ").next().unwrap()).map(|rest| &rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())]);
        let accepts = |t: Ty| home(t).is_some_and(|a| message.is_none_or(|m| a.handlers.all().iter().any(|h| h.func.name == m)));
        let mut seen = HashSet::new();
        let mut near = 0;
        for (name, thing) in offers.iter().filter(|o| !HERE.contains(&o.0)).rev() {
            if !seen.insert(*name) { continue }
            let fits = match (thing, message) {
                (Thing::Registry(r), Some(m)) => r.holds.is_some_and(|a| a.handlers.all().iter().any(|h| h.func.name == m)),
                (thing, Some(_)) => type_of(thing).is_some_and(accepts),
                (Thing::Shape(s), _) => want.is_some_and(|w| w.def() == Some(s.def)),
                (Thing::Builtin(name), _) => want.is_some_and(|w| match w.head() { Head::Option => matches!(*name, "Some" | "None"), Head::Result => matches!(*name, "Ok" | "Err"), Head::Decimal | Head::Sized(_) => w.to_string() == *name, _ => false }),
                (thing, _) => type_of(thing).is_some_and(|t| self.wants(t)),
            };
            if matches!(thing, Thing::Var(_) | Thing::State(_)) { near = (near + 1).min(99) }
            let rank = match thing {
                Thing::Var(_) => format!("10{near:02}"),
                Thing::State(_) => format!("11{near:02}"),
                Thing::Global(..) => "13".into(),
                Thing::Func(f) if f.name == "main" => continue,
                Thing::Func(_) => "20".into(),
                Thing::Registry(_) => "21".into(),
                // Variants of a type say little on their own.
                Thing::Shape(s) if s.def.is_struct() => "22".into(),
                Thing::Shape(_) if at.is_line => "46".into(),
                Thing::Shape(_) => "24".into(),
                Thing::Module(m) if m.is_library && !imports(self.text, m.name) => "50".into(),
                Thing::Module(_) => "30".into(),
                Thing::Builtin("Some" | "None" | "Ok" | "Err") => if at.is_line { "46" } else { "25" }.into(),
                Thing::Builtin("panic") => "45".into(),
                Thing::Builtin(_) => "60".into(),
                Thing::Trait(_) => "40".into(),
                _ => continue,
            };
            let rank = if fits { format!("0{rank}") } else { rank };
            let code = self.code_of(thing);
            let mut item = self.described(thing, name, &rank, code);
            if let Thing::Module(m) = thing { item = self.with_import(item, *m) }
            self.list.push(item);
        }
        self.search(at.modules);
        let is_block = |w: &str| at.open.iter().any(|o| matches!(o, Open::Block(l) if at.head[*l..].trim_start().starts_with(w)));
        if at.is_line {
            self.words(STATEMENTS, "35");
            if ["for ", "while ", "loop "].iter().any(|w| is_block(w)) { self.words(&["break", "continue"], "35") }
            if self.here.actor.is_some() { self.words(&["next", "reply", "stop", "delegate"], "34") }
            if is_block("if ") || is_block("elsif ") { self.words(&["else", "elsif"], "36") }
            self.words(&["end"], "37");
        } else {
            let is_truth = want.is_some_and(|t| t.is(Head::Bool));
            for w in VALUES {
                if *w == "self" && self.here.actor.is_none() || seen.contains(w) { continue }
                // Nobody writes `if true`.
                let is_asked = matches!(at.last, "if" | "elsif" | "while" | "not" | "and" | "or");
                let rank = if matches!(*w, "true" | "false") { if is_truth && !is_asked { "00" } else { "47" } } else { "35" };
                self.words(&[w], rank);
            }
        }
    }

    /// Only what was found, in its own order.
    fn few(&mut self, offers: &[(Str, Thing)]) {
        let mut seen = HashSet::new();
        for (name, thing) in offers.iter().filter(|o| !HERE.contains(&o.0)) {
            if !seen.insert(*name) { continue }
            let rank = match thing {
                Thing::Type(d) if Some(d.module) == self.own => "1".to_string(),
                Thing::Alias(_) => "1".into(),
                // The usual ones first, as they stand in the list.
                Thing::BuiltinType(n) if !check::TYPES.contains(n) => "0".into(),
                Thing::BuiltinType(n) => format!("2{:02}", USUAL.iter().position(|t| t == n).unwrap_or(50)),
                Thing::Type(_) => "3".into(),
                _ => "0".into(),
            };
            let takes = match thing { Thing::BuiltinType(n) => check::built_in(n).map_or(0, |b| b.1), Thing::Type(d) => d.params.len(), _ => 0 };
            let code = if takes > 0 && !self.has_bracket { Some(format!("{name}[{}]", if takes == 1 { "$0".into() } else { (1..=takes).map(|i| format!("${i}")).collect::<Vec<_>>().join(", ") })) } else { self.code_of(thing) };
            let mut item = self.described(thing, name, &rank, code);
            if let Thing::Module(m) = thing { item = self.with_import(item, *m) }
            self.list.push(item);
        }
        self.list.sort_by(|a, b| a["label"].as_str().cmp(&b["label"].as_str()));
    }

    /// After `spawn`: actors that can be started, and functions.
    fn actors(&mut self, offers: &[(Str, Thing)]) {
        let Some(own) = self.own else { return };
        let mut all: Vec<(String, Ref<Actor>)> = own.all_actors.borrow().iter().map(|a| (a.name.to_string(), *a)).collect();
        let mut near: Vec<_> = own.imports.borrow().values().copied().collect();
        near.sort_by_key(|m| m.name);
        let others: Vec<Ref<Actor>> = near.iter().flat_map(|m| m.all_actors.borrow().iter().filter(|a| a.is_pub).copied().collect::<Vec<_>>()).collect();
        for a in &others {
            let is_clear = !all.iter().any(|(_, o)| o.module == own && o.name == a.name) && others.iter().filter(|o| o.name == a.name).count() == 1;
            let name = if is_clear { a.name.to_string() } else { format!("{}.{}", a.module.name, a.name) };
            all.push((name, *a));
        }
        for (name, a) in all.into_iter().filter(|(_, a)| !a.is_protocol()) {
            let code = self.called(&name, a.params.all().len());
            let mut item = self.described(&Thing::Actor(a), &name, if a.module == own { "0" } else { "1" }, code);
            item["filterText"] = a.name.into();
            self.list.push(item);
        }
        let mut seen = HashSet::new();
        for (name, thing) in offers.iter().filter(|o| !HERE.contains(&o.0) && seen.insert(o.0)) {
            let rank = match thing { Thing::Func(f) if f.name == "main" => continue, Thing::Func(f) if f.module == own => "2", Thing::Module(m) if own.imports.borrow().contains_key(m.name) => "3", _ => continue };
            let item = self.described(thing, name, rank, self.code_of(thing));
            self.list.push(item);
        }
    }

    /// After `|>`: functions that take what comes along.
    fn steps(&mut self, modules: &[Ref<Module>]) {
        self.is_pipe = true;
        self.words(&["call", "cast"], "4");
        let Some(t) = self.here.before.filter(|t| !is_vague(t)) else { return };
        for (f, rank) in self.taking(t, modules, true) {
            let name = self.full_name(f);
            let code = self.called(&name, f.params.len() - 1);
            let mut item = self.described(&Thing::Func(f), &name, &format!("0{rank}"), code);
            item["filterText"] = f.name.into();
            let item = self.with_import(item, f.module);
            self.list.push(item);
        }
    }

    /// Where a function is wanted, one without a name, with names that say what it gets.
    fn lambda(&mut self, at: &Around) {
        let Some(want) = self.here.want.map(|t| t.now()).filter(|t| t.head == Head::Function && self.editor.snippets) else { return };
        let takes = &want.args[..want.args.len() - 1];
        let first = match at.open.last() {
            Some(Open::Bracket('(', i, _)) => at.head[i + 1..].split(',').next().unwrap_or("").trim(),
            _ => "",
        };
        let one = single(if first.is_empty() { at.head.rsplit("|>").nth(1).map_or("", |l| last_word(l)) } else { first }).filter(|n| n.chars().all(is_part));
        let names: Vec<String> = match takes {
            [] => vec![],
            [t] if t.is(Head::Tuple) => (0..t.now().args.len()).map(|i| ["key", "value", "third", "fourth"].get(i).map_or(format!("part{i}"), |n| n.to_string())).collect(),
            [_] => vec![one.unwrap_or("item".into())],
            [a, _] if check::same_type(a, want.args[2]) => vec!["result".into(), one.unwrap_or("item".into())],
            all => (0..all.len()).map(|i| ["a", "b", "c", "d"].get(i).map_or(format!("p{i}"), |n| n.to_string())).collect(),
        };
        let show = if names.len() == 1 { names[0].clone() } else { format!("({})", names.join(", ")) };
        let code = if names.len() == 1 { format!("${{1:{}}}", names[0]) } else { format!("({})", places(names.iter().map(String::as_str))) };
        let mut item = self.item(&format!("{show} -> ..."), 15, "00", Some(format!("{code} -> $0")));
        item["detail"] = format!("fn({})", takes.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(", ")).into();
        self.list.push(item);
    }

    /// Functions of the library by the beginning of their own name.
    fn search(&mut self, modules: &[Ref<Module>]) {
        if self.word.chars().count() < 2 || syntax::is_upper(self.word) || self.is_pipe { return }
        let has = |name: &str| name.starts_with(self.word) || name.split('_').any(|p| p.starts_with(self.word));
        let mut seen = HashSet::new();
        let mut found: Vec<_> = self.reach(modules).into_iter().filter(|f| Some(f.module) != self.own && has(f.name) && seen.insert((f.module.name, f.name))).collect();
        found.sort_by_key(|f| (!self.wants(f.ret), !f.name.starts_with(self.word), !imports(self.text, f.module.name), f.module.name, f.name));
        for f in found.into_iter().take(MOST_FOUND) {
            let name = self.full_name(f);
            let wants = self.here.want.map(|t| t.now()).is_some_and(|t| t.head == Head::Function && t.args.len() == f.params.len() + 1);
            let code = if wants { Some(name.clone()) } else { self.called(&name, if f.in_rust == Some("print") { 1 } else { f.params.len() }) };
            let rank = if self.wants(f.ret) { "030" } else if imports(self.text, f.module.name) { "38" } else { "55" };
            let mut item = self.described(&Thing::Func(f), &name, rank, code);
            item["filterText"] = f.name.into();
            let item = self.with_import(item, f.module);
            self.list.push(item);
        }
    }

    // ---- patterns

    /// The variants that no branch of this `match` has yet. Says whether this is where a branch begins.
    fn arms(&mut self, offers: &[(Str, Thing)], at: &Around, without: &dyn Fn() -> (Look, Option<Ref<Module>>)) -> bool {
        let Some(Open::Block(from)) = at.open.last().filter(|_| at.is_line) else { return false };
        if !at.head[*from..].lines().next().unwrap_or("").contains("match ") { return false }
        let (look, own) = without();
        let up = at.head[*from..].matches('\n').count() as u32;
        let line = self.line - up;
        let left = look.errors.iter().filter(|e| own.is_some_and(|m| m.file == e.file) && e.error.loc.line == line + 1).find_map(|e| e.error.message.strip_prefix("match is not exhaustive: ")).map(rows);
        // Without any branch, all of them are missing.
        let is_new = !at.head[*from..].lines().skip(1).any(|l| l.contains("->")) && at.next.trim() == "end";
        let is_left = |name: &str| left.as_ref().is_none_or(|l| l.iter().any(|p| p == "_" || p.split(|c| !is_part(c)).next() == Some(name)));
        let mut all = vec![];
        for (name, thing) in offers.iter().filter(|o| !HERE.contains(&o.0) && is_left(o.0)) {
            let of: Vec<Str> = match thing { Thing::Shape(s) => s.fields.iter().map(|f| f.name).collect(), Thing::Builtin("Err") => vec!["error"], Thing::Builtin("Some" | "Ok") => vec!["value"], _ => vec![] };
            let pattern = if of.is_empty() || self.has_bracket { name.to_string() } else { format!("{name}({})", places(of.iter().copied())) };
            all.push((name.to_string(), of));
            let item = self.described(thing, name, &format!("0{:02}", all.len()), Some(format!("{pattern} -> $0")));
            self.list.push(item);
        }
        if all.len() > 1 && (left.is_some() || is_new) && self.word.is_empty() && self.editor.snippets {
            let mut n = 0;
            let mut next = |name: &str| { n += 1; if name.is_empty() { format!("${n}") } else { format!("${{{n}:{name}}}") } };
            let code: Vec<String> = all.iter().map(|(name, of)| {
                let parts: Vec<String> = of.iter().map(|f| next(f)).collect();
                format!("{name}{} -> {}", if parts.is_empty() { String::new() } else { format!("({})", parts.join(", ")) }, next(""))
            }).collect();
            let mut item = self.item(&format!("all {} variants", all.len()), 15, "0 ", Some(code.join("\n")));
            item["detail"] = all.iter().map(|a| a.0.as_str()).collect::<Vec<_>>().join(", ").into();
            self.list.push(item);
        }
        true
    }

    /// Below the clauses of a function, those that are missing.
    fn clauses(&mut self, lines: &[&str], line: usize, look: &dyn Fn(String) -> (Look, Option<Ref<Module>>)) {
        let name_in = |l: &str| l.trim_start_matches("pub ").strip_prefix("fn ").map(|r| r[..r.find(|c| !is_part(c)).unwrap_or(r.len())].to_string());
        let Some((at, name)) = lines[..line].iter().enumerate().rev().find_map(|(i, l)| Some((i, name_in(l)?))) else { return };
        let with = |new: &str| look(lines.iter().enumerate().map(|(i, l)| if i == line { new } else { l }).collect::<Vec<_>>().join("\n"));
        let types = lines[at].trim_end();
        let is_first = !types.ends_with(" do") && !types.contains(" do:") && types.contains('(') && lines[at + 1..line].iter().all(|l| l.trim().is_empty());
        if is_first {
            // Only the line with the types is there. Its first value says how the clauses could begin.
            let takes = { let s = scan(types); if s.in_text || !s.open.is_empty() { return } else { crate::lsp::parameters(types.trim_start_matches("pub ").trim_start_matches("fn ")).len() } };
            if takes == 0 { return }
            let clause = |first: &str, rest: &str| format!("fn {name}({first}{}) do", rest.repeat(takes - 1));
            let (found, own) = with(&format!("{} end", clause(HERE[1], ", _")));
            self.own = own;
            let shapes: Vec<&(Str, Thing)> = if found.words.is_some() { found.offers.iter().filter(|o| !HERE.contains(&o.0)).collect() } else { vec![] };
            for (i, (shape, thing)) in shapes.iter().enumerate() {
                let of: Vec<Str> = match thing { Thing::Shape(s) => s.fields.iter().map(|f| f.name).collect(), Thing::Builtin("None") => vec![], Thing::Builtin("Err") => vec!["error"], _ => vec!["value"] };
                let pattern = if of.is_empty() { shape.to_string() } else { format!("{shape}({})", places(of.iter().copied())) };
                let code = format!("fn {name}({pattern}{}) do\n  $0\nend", (1..takes).map(|k| format!(", ${{{}:_}}", of.len() + k)).collect::<String>());
                let mut item = self.item(&clause(shape, ", _").replace(" do", ""), 3, &format!("0{i}"), Some(code));
                item["detail"] = "a clause of it".into();
                self.list.push(item);
            }
            if shapes.is_empty() {
                let mut item = self.item(&format!("fn {name}(...)"), 3, "0", Some(format!("fn {name}({}) do\n  $0\nend", (1..=takes).map(|k| format!("${{{k}:_}}")).collect::<Vec<_>>().join(", "))));
                item["detail"] = "a clause of it".into();
                self.list.push(item);
            }
            return;
        }
        let (look, own) = with("");
        let begins = format!("`{name}` is not exhaustive: ");
        let left = look.errors.iter().filter(|e| own.is_some_and(|m| m.file == e.file)).find_map(|e| e.error.message.strip_prefix(&begins)).map(rows).unwrap_or_default();
        for (i, row) in left.iter().enumerate() {
            let mut n = 0;
            let shown: String = row.replace("..", "_").split_inclusive('_').map(|p| match p.strip_suffix('_') {
                Some(start) if !start.ends_with(is_part) => { n += 1; format!("{}${{{n}:_}}", plain(start)) }
                _ => plain(p),
            }).collect();
            let mut item = self.item(&format!("fn {row}"), 3, &format!("0{i}"), Some(format!("fn {shown} do\n  $0\nend")));
            item["detail"] = "a clause that is missing".into();
            self.list.push(item);
        }
    }
}

/// The patterns in "`Some(_)`, `None` not covered".
fn rows(message: &str) -> Vec<String> {
    message.trim_end_matches(" not covered").split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// The value that ends right before the dot at the end of a line, like `users[0].name` in `io.print(users[0].name.`.
fn value_before(start: &str) -> Option<&str> {
    let line = start.strip_suffix('.')?;
    let mut at = line.len();
    loop {
        let rest = &line[..at];
        let c = rest.chars().next_back()?;
        if let Some(open) = match c { ')' => Some('('), ']' => Some('['), _ => None } {
            let mut depth = 0;
            at = rest.char_indices().rev().find(|(_, d)| {
                depth += (*d == c) as i32 - (*d == open) as i32;
                depth == 0
            })?.0;
            if line[..at].ends_with(is_part) || line[..at].ends_with([')', ']']) { continue }
        } else if c == '"' {
            at = rest[..at - 1].rfind('"')?;
        } else {
            at = rest.trim_end_matches(is_part).len();
            if at == rest.len() { return None }
        }
        match line[..at].strip_suffix('.') { Some(more) => at = more.len(), None => break }
    }
    (!line[at..].is_empty()).then(|| &line[at..])
}

// ---- imports

/// The modules that this file can still import.
fn modules(make: &Making, path: &Path, line: &str) -> Vec<Value> {
    let (root, own) = crate::home_of(path);
    let name = crate::name_of(root);
    let before = line.strip_prefix("import").unwrap().trim();
    let mut all: Vec<(String, u32, String)> = vec![];
    let first = |code: &str| code.lines().next().and_then(|l| l.strip_prefix("# ")).unwrap_or("").to_string();
    let src = root.join("src");
    let is_flat = !src.is_dir();
    let mut files = vec![];
    fn walk(dir: &Path, under: String, deep: usize, out: &mut Vec<(String, PathBuf)>) {
        let Ok(list) = dir.read_dir() else { return };
        for e in list.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            if let Some(name) = file.strip_suffix(".etn") { out.push((format!("{under}{name}"), path)) }
            else if deep < 4 && !file.starts_with('.') && !["packages", "tests", "target"].contains(&&*file) && path.is_dir() { walk(&path, format!("{under}{file}."), deep + 1, out) }
        }
    }
    walk(if is_flat { root } else { &src }, String::new(), 0, &mut files);
    files.sort();
    for (module, file) in files {
        if file == *path || module == "main" && own != "src/main.etn" { continue }
        all.push((format!("{name}.{module}"), 0, first(&std::fs::read_to_string(&file).unwrap_or_default())));
    }
    let mut packages: Vec<String> = root.join("packages").read_dir().into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    packages.extend(crate::packages::places(root).keys().filter_map(|k| k.strip_prefix("packages/")).filter(|k| !k.contains('/')).map(str::to_string));
    packages.sort();
    packages.dedup();
    for p in packages { all.push((p, 1, "a package".into())) }
    if root.join("locales").is_dir() { all.push(("texts".into(), 1, "the texts in `locales`".into())) }
    for (module, code) in check::LIBRARY { all.push((module.to_string(), 2, first(code))) }
    all.into_iter().filter(|(m, ..)| !imports(make.text, m)).filter_map(|(module, rank, about)| {
        let rest = module.strip_prefix(before)?;
        let mut item = make.item(rest, 9, &rank.to_string(), None);
        if !about.is_empty() { item["detail"] = about.into() }
        Some(item)
    }).collect()
}

#[test]
fn finds_what_is_open() {
    let of = |code: &str| {
        let s = scan(code);
        (s.in_text, close(&s.open, "|"))
    };
    let some = |rest: &str| (false, rest.to_string());
    assert_eq!(of("fn f() do\n  x = lists.map([1, "), some("])|\nend"));
    assert_eq!(of("fn f(), do: g("), some(")|"));
    assert_eq!(of("fn f() do\n  if a do\n    1\n  end\n  \"a #{b(\"c\", "), some(")}\"|\nend"));
    assert_eq!(of("x = \"do ( #{y} "), (true, "|".into()));
    assert_eq!(of("x = 1 # do ("), (true, "|".into()));
    assert_eq!(of("r\"\\\" + ("), some(")|"));
    assert_eq!(of("x = 1 # do (\n["), some("]|"));
    let of = |line: &str| value_before(line).map(str::to_string);
    for (line, want) in [("a.", Some("a")), ("f(a.b.", Some("a.b")), ("x = f(1, (2)).c[0].", Some("f(1, (2)).c[0]")), ("\"a b\".", Some("\"a b\"")), ("[1, 2].", Some("[1, 2]")), (".", None), ("1 + .", None)] {
        assert_eq!(of(line).as_deref(), want, "{line}");
    }
    assert_eq!([single("users"), single("shop.categories"), single("boxes"), single("class"), single("n")], [Some("user".into()), Some("category".into()), Some("box".into()), None, None]);
}
