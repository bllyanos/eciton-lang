//! Pieces of code in a text. Each is made into a whole program, which has to be right:
//!
//! - Imports of the library may be left out, and so may `fn main`: what is no declaration goes there.
//! - A line that starts with `#| ` belongs to the program, and nobody sees it.
//! - `# => value` at the end of a line says what comes out, and the program is run to compare.
//!   So does a block called `output` after it, with all that is printed.
//! - `# error: message` says that the line does not compile, and why.

use crate::check::{self, Assets, Look, Project, UNUSED};
use crate::syntax::{is_upper, Loc};
use std::collections::HashMap;
use std::path::PathBuf;

const FILE: &str = "src/shown_in_docs.terium";
const TEST: &str = "tests/shown_in_docs_test.terium"; // where tests have to stand
const HIDDEN: &str = "#| ";
const GIVES: &str = "# => ";
const FAILS: &str = "# error: ";

/// The words a declaration starts with.
const DECLARES: &[&str] = &[
    "import", "fn", "pub", "extern", "struct", "type", "alias", "newtype", "annotation", "protocol", "actor", "supervisor", "trait", "impl", "registry", "test",
];

/// A line of the program, and which line of the snippet it is.
struct Line {
    text: String,
    from: Option<usize>, // counts from 0, among those that can be seen
    shift: u32,          // what was put in front of it
}

pub struct Snippet {
    pub shown: Vec<String>,
    lines: Vec<Line>,
    imports: Vec<String>,
    gives: Vec<String>,
    fails: Vec<(usize, String)>,
    has_tests: bool,
}

/// The files that code can have in `assets` if it belongs to no project.
pub fn samples() -> Assets {
    let all: [(&str, &[u8]); 7] = [
        ("templates/page.html", b"<h1>Hello {name}</h1>"), ("migrations/1_users.sql", b"create table users (name text) strict"), ("migrations/2_notes.sql", b"create table notes (body text) strict"),
        ("public/index.html", b"<h1>Hello</h1>"), ("public/app.css", b"h1 { color: green }"), ("public/logo.png", b"\x89PNG"), ("public/docs/index.html", b"<h1>Docs</h1>"),
    ];
    all.into_iter().map(|(name, data)| (name.into(), data)).collect()
}

/// Where the project is whose names the code can use.
#[derive(Clone, Default)]
pub struct Home {
    pub root: PathBuf,
    pub name: String,
}

fn code_of(line: &str) -> &str {
    let end = [GIVES, FAILS].iter().filter_map(|m| line.find(m)).min().unwrap_or(line.len());
    line[..end].trim_end()
}

/// Whether the line goes on with what was before it.
fn goes_on(line: &str) -> bool {
    line.starts_with([' ', '|', ')', ']', '}']) || line.split(|c: char| !c.is_alphanumeric()).next() == Some("end") || line.starts_with("else") || line.starts_with("elsif")
}

fn declares(line: &str) -> bool {
    let word = line.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap();
    let is_constant = is_upper(word) && !word.chars().any(char::is_lowercase) && line[word.len()..].starts_with([' ', ':']);
    line.starts_with('@') || is_constant || DECLARES.contains(&word)
}

/// `x` in `x = 1` and in `x: Int = 1`.
fn bound(line: &str) -> Option<&str> {
    let name = line.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().filter(|n| !n.is_empty() && !is_upper(n))?;
    let rest = line[name.len()..].trim_start();
    (rest.starts_with("= ") || rest.starts_with(": ") && rest.contains(" = ")).then_some(name)
}

impl Snippet {
    pub fn new(text: &str) -> Snippet {
        let mut shown: Vec<String> = vec![];
        let mut all: Vec<Line> = vec![];
        let (mut gives, mut fails) = (vec![], vec![]);
        for line in text.trim_end().split('\n') {
            let (text, from) = match line.strip_prefix(HIDDEN).or(line.strip_prefix(HIDDEN.trim_end())) {
                Some(text) => (text, None),
                None => {
                    shown.push(line.into());
                    (line, Some(shown.len() - 1))
                }
            };
            all.push(Line { text: text.into(), from, shift: 0 });
        }
        let has_tests = all.iter().any(|l| l.text.starts_with("test \""));
        let is_whole = has_tests || all.iter().any(|l| l.text.starts_with("fn main("));
        let (mut top, mut body) = (vec![], vec![]);
        let (mut depth, mut is_top, mut waiting) = (0, true, vec![]);
        for mut line in all {
            let mut after = None;
            let text = line.text.clone();
            let code = code_of(&text);
            if let Some(i) = line.from && !code.trim_start().starts_with('#') {
                if let Some((_, value)) = text.split_once(GIVES) {
                    gives.push(value.trim().to_string());
                    if !is_whole && !code.contains("io.print(") { (line, after) = asks(line, code) }
                }
                if let Some((_, why)) = text.split_once(FAILS) { fails.push((i, why.trim().into())) }
            }
            if is_whole {
                top.push(line);
                top.extend(after);
                continue;
            }
            if text.trim().is_empty() || text.starts_with('#') && !text.starts_with("#{") {
                waiting.push(line);
                continue;
            }
            if depth == 0 && !goes_on(&text) { is_top = declares(&text) }
            let to = if is_top { &mut top } else { &mut body };
            to.append(&mut waiting);
            if !text.starts_with(' ') {
                let plain = code.split(" #").next().unwrap().trim_end();
                if plain.starts_with("end") && depth > 0 { depth -= 1 }
                if plain.ends_with(" do") { depth += 1 }
            }
            to.push(line);
            to.extend(after);
        }
        top.append(&mut waiting);
        let own = |text: &str| Line { text: text.into(), from: None, shift: 0 };
        // Imports always stand on top, also if there is something hidden before them.
        let (imports, rest): (Vec<_>, Vec<_>) = top.into_iter().partition(|l| l.text.starts_with("import "));
        let mut lines = imports;
        lines.extend(rest);
        if !is_whole {
            let leaves = body.iter().any(|l| code_of(&l.text).split(" #").next().unwrap().contains('?') && !l.text.contains("!?"));
            lines.push(own(if leaves { "fn shown_in_docs() Result[Void, String] do" } else { "fn main() do" }));
            lines.append(&mut body);
            if leaves {
                for text in ["Ok()", "end", "fn main() do", "match shown_in_docs() do", "Ok() -> io.write(\"\")", "Err(why) -> panic(why)", "end"] { lines.push(own(text)) }
            }
            lines.push(own("end"));
        }
        Snippet { shown, lines, imports: vec![], gives, fails, has_tests }
    }

    fn code(&self) -> String {
        let imports: String = self.imports.iter().map(|i| format!("import {i}\n")).collect();
        imports + &self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n") + "\n"
    }

    fn project(&self, home: &Home) -> Project {
        let nowhere = home.name.is_empty();
        let root = if nowhere { "/dev/null/terium".into() } else { home.root.clone() };
        let file = if self.has_tests { TEST } else { FILE }.to_string();
        let open = HashMap::from([(file.clone(), self.code())]);
        let (main, tests) = if self.has_tests { (None, vec![file]) } else { (Some(file), vec![]) };
        Project { root, name: home.name.clone(), main, tests, open, shows: true, assets: nowhere.then(samples), ..Project::default() }
    }

    /// Checks the code, adds the imports it needs, and says what is wrong with it.
    pub fn look(&mut self, home: &Home) -> (Look, Vec<(Option<usize>, String)>) {
        loop {
            let look = check::look(&self.project(home));
            let mut missing: Vec<String> = look.errors.iter().filter_map(|p| check::missing_import(&p.error.message)).map(str::to_string).collect();
            missing.sort();
            missing.dedup();
            missing.retain(|m| !self.imports.contains(m));
            if !missing.is_empty() {
                self.imports.extend(missing);
                continue;
            }
            let mut wrong = vec![];
            let mut left = self.fails.clone();
            for p in &look.errors {
                let line = self.shown_at(p.error.loc).map(|l| l.0);
                if let Some(i) = left.iter().position(|(l, why)| Some(*l) == line && p.error.message.contains(why.as_str())) {
                    left.remove(i);
                } else if !self.fails.iter().any(|(l, why)| Some(*l) == line && p.error.message.contains(why.as_str())) && !p.error.message.contains(UNUSED) {
                    wrong.push((line, p.error.message.clone()));
                }
            }
            wrong.extend(left.into_iter().map(|(line, why)| (Some(line), format!("this should not compile, and say: {why}"))));
            return (look, wrong);
        }
    }

    /// Where something in the program stands in what is shown.
    pub fn shown_at(&self, at: Loc) -> Option<(usize, Loc)> {
        let line = self.lines.get((at.line as usize).checked_sub(1 + self.imports.len())?)?;
        let from = line.from?;
        Some((from, Loc { line: from as u32 + 1, col: at.col.checked_sub(line.shift).filter(|c| *c > 0)? }))
    }

    /// A short text that is only the same for the same code, what it gives, and this very Tetramorium.
    pub fn print(&self, output: Option<&str>) -> String {
        use std::hash::{Hash, Hasher};
        let made = std::env::current_exe().and_then(|f| f.metadata()).and_then(|m| m.modified()).ok();
        let mut hash = std::hash::DefaultHasher::new();
        (made, self.code(), &self.gives, output).hash(&mut hash);
        format!("{:016x}", hash.finish())
    }

    /// Runs it if it says what comes out, and gives what is different.
    pub fn compare(&self, home: &Home, output: Option<&str>) -> Option<String> {
        if !self.fails.is_empty() { return None }
        if self.has_tests {
            let (code, got) = super::run::apart(&self.project(home), true);
            return (code != 0).then(|| got);
        }
        let want = match output {
            Some(text) => text.trim_end().to_string(),
            None if self.gives.is_empty() => return None,
            None => self.gives.join("\n"),
        };
        let (_, got) = super::run::apart(&self.project(home), false);
        if got.trim_end() == want { return None }
        let (_, got) = super::run::apart(&self.project(home), true);
        Some( format!("this prints\n{}\nand not\n{want}", got.trim_end()))
    }
}

/// Lets a line show the value it makes.
fn asks(line: Line, code: &str) -> (Line, Option<Line>) {
    let start = code.len() - code.trim_start().len();
    let inner = &code[start..];
    if inner.starts_with("io.") { return (line, None) }
    let mut after = None;
    let (text, shift) = if inner.starts_with("|>") {
        (format!("{code} |> io.inspect"), 0)
    } else if let Some(name) = bound(inner) {
        after = Some(Line { text: format!("io.inspect({name})"), from: None, shift: 0 });
        (code.to_string(), 0)
    } else {
        (format!("{}io.inspect({inner})", &code[..start]), 11)
    };
    (Line { text, shift, ..line }, after)
}
