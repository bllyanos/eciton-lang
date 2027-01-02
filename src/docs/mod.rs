//! `eciton docs`: pages about a project and the library. Each one is Markdown first, whether
//! somebody wrote it or it was made from comments, and then goes the same way: its code is
//! checked, its links have to lead somewhere, and it becomes HTML.

mod library;
mod lookup;
mod paint;
mod run;
mod serve;
mod snippets;

use crate::check::{self, library_modules, Look, Module, Ref, Thing};
use crate::syntax::{is_upper, keep, pieces, Loc, Str, TokenKind};
use paint::{escape, paint, Spot};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};
use serde_json::{json, Value};
use snippets::{Home, Snippet};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Lies in a folder that was written by this, so it can be written again.
const MARK: &str = ".eciton-docs";
const STYLE: &str = include_str!("style.css");
/// Also in `page.html`, where it takes the color of the page.
const LOGO: &str = include_str!("../../logo/eciton.svg");
const SCRIPT: &str = include_str!("script.js");
/// The letters of headings, made of `font/archivo.woff2`. It stands in the text, so all files of a site are texts.
const FONT: &str = include_str!("font.css");

/// Where the library is described, for pages that only have a part of it.
const ELSEWHERE: &str = "https://eciton.editiano.com/";

/// The page in front of all others. It has the whole width, and `home.css` and `home.js` beside it.
const FRONT: &str = "docs/home.md";

struct Page {
    path: String, // without its ending, from the root of the site
    title: String,
    text: String,
    file: Option<String>, // where somebody wrote it
}

/// A part of the site, with a menu of its own.
struct Section {
    title: String,
    pages: Vec<Entry>,
}

/// A line of a menu.
struct Entry {
    title: String,
    path: String,   // empty for the name of a group
    number: String, // like `3.` for a chapter, and `3.1.` for a page in it
}

impl Entry {
    fn page(title: &str, path: &str) -> Entry { Entry { title: title.into(), path: path.into(), number: String::new() } }
    fn group(title: &str) -> Entry { Entry::page(title, "") }
    fn is_head(&self) -> bool { self.path.is_empty() || self.number.matches('.').count() == 1 }
}

/// The library by what somebody wants to do.
const GROUPS: &[(&str, &[&str])] = &[
    ("Values", &["strings", "lists", "maps", "sets", "queues", "options", "results", "math", "random", "ids", "bytes", "time", "locales", "regex", "reflection"]),
    ("Actors", &["actors", "tasks", "cron", "tables", "topics", "cluster"]),
    ("Data", &["json", "yaml", "toml", "xml", "csv", "validations", "files", "paths", "archives", "assets", "sqlite", "kv", "jobs"]),
    ("The web", &["http", "urls", "html", "sessions", "openapi", "mail", "tcp", "udp", "dns", "crypto", "jwt", "totp"]),
    ("Programs", &["io", "args", "terminal", "system", "processes", "log", "metrics", "traces", "assert", "clib"]),
];

struct Site {
    name: String,
    root: PathBuf,
    home: Home,
    pages: Vec<Page>,
    menu: Vec<Section>,
    library: Vec<Ref<Module>>,
    own: HashMap<Str, String>, // the page of a file of the project
    described: Vec<Ref<Module>>, // the modules with those pages
    problems: Vec<String>,
    links: Vec<(String, String, String)>, // where it stands, the page, and where it leads
    anchors: BTreeSet<String>,            // `page` and `page#part`
    index: Vec<Value>,
    listings: HashMap<String, u32>, // how many a chapter has so far
    known: BTreeSet<String>, // pieces of code that were run before, and were right
    right: BTreeSet<String>,
}

pub use lookup::lookup;
pub use run::{piece, PIECE};

pub fn run(args: &[String], only_checks: bool, serves: bool) -> i32 {
    let folder = args.first().map_or(".", |a| a);
    let Ok(root) = Path::new(folder).canonicalize() else {
        eprintln!("there is no {folder}");
        return 1;
    };
    if let Err(why) = crate::packages::ensure(&root) {
        eprintln!("{why}");
        return 1;
    }
    if serves { return serve::serve(&root) }
    let mut site = Site::new(root.clone());
    let to = args.get(1).map_or(root.join("_site"), PathBuf::from);
    // Only what changed is run again, but a check is always a whole one.
    if !only_checks { site.known = std::fs::read_to_string(to.join(MARK)).unwrap_or_default().lines().map(str::to_string).collect() }
    let pages = site.make();
    if !only_checks {
        if let Err(why) = write(&to, &pages, &site.right) {
            eprintln!("cannot write {}: {why}", to.display());
            return 1;
        }
        println!("{} pages in {}", site.pages.len(), to.display());
    }
    for p in &site.problems { eprintln!("{p}") }
    !site.problems.is_empty() as i32
}

fn write(to: &Path, pages: &BTreeMap<String, String>, right: &BTreeSet<String>) -> std::io::Result<()> {
    if to.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        if !to.join(MARK).is_file() { return Err(std::io::Error::other("something else is in there")) }
        std::fs::remove_dir_all(to)?;
    }
    std::fs::create_dir_all(to)?;
    std::fs::write(to.join(MARK), right.iter().map(|r| format!("{r}\n")).collect::<String>())?;
    for (path, text) in pages {
        let file = to.join(path);
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::write(file, text)?;
    }
    Ok(())
}

/// The way from one page to a place in the site.
fn relative(from: &str, to: &str) -> String {
    if let Some(part) = to.strip_prefix(from).filter(|p| p.starts_with('#')) { return part.into() }
    let (page, part) = to.split_once('#').map_or((to, String::new()), |(p, a)| (p, format!("#{a}")));
    let ending = if page.rsplit('/').next().unwrap().contains('.') { "" } else { ".html" };
    format!("{}{page}{ending}{part}", "../".repeat(from.matches('/').count()))
}

/// Takes `..` out of a path.
fn plain(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => { out.pop(); }
            _ => out.push(part),
        }
    }
    out.join("/")
}

/// The anchor of a heading.
fn slug(title: &str) -> String {
    let words: Vec<String> = title.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words.join("-")
}

/// What stands behind the three backticks: `eciton src/main.etn "What it shows"` is a listing with the name of a file
/// and a number, and both can be left out.
fn listing(info: &str) -> (&str, &str, &str) {
    if info == "eciton signature" { return (info, "", "") }
    let (info, caption) = info.split_once('"').map_or((info, ""), |(i, c)| (i, c.trim_end().trim_end_matches('"')));
    let (kind, file) = info.trim().split_once(' ').unwrap_or((info.trim(), ""));
    (kind, file.trim(), caption)
}

/// A part of another Markdown file, from its heading to the next one like it.
fn section_of(text: &str, title: &str) -> Option<String> {
    let mut out = vec![];
    let mut level = 0;
    let mut in_code = false;
    for line in text.lines() {
        if line.starts_with("```") { in_code = !in_code }
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        let is_heading = !in_code && hashes > 0 && line[hashes..].starts_with(' ');
        if level > 0 {
            if is_heading && hashes <= level { break }
            out.push(line);
        } else if is_heading && line[hashes..].trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim() == title {
            level = hashes;
        }
    }
    (level > 0).then(|| out.join("\n"))
}

impl Site {
    fn new(root: PathBuf) -> Site {
        let name = crate::name_of(&root);
        let is_project = root.join("eciton.toml").is_file();
        let home = if is_project { Home { root: root.clone(), name: name.clone() } } else { Home::default() };
        let mut site = Site {
            name, root, home, pages: vec![], menu: vec![], library: library_modules(), own: HashMap::new(), described: vec![],
            problems: vec![], links: vec![], anchors: BTreeSet::new(), index: vec![], listings: HashMap::new(), known: BTreeSet::new(), right: BTreeSet::new(),
        };
        site.written();
        if is_project { site.project() }
        site.library_pages();
        site.examples();
        site
    }

    /// The pages of `docs/contents.md` that are made from a module, like `library/sqlite.md`.
    fn asked_for(&self, part: &str) -> Vec<String> {
        self.menu.iter().flat_map(|s| &s.pages).filter_map(|p| p.path.strip_prefix(part)).map(str::to_string).collect()
    }

    /// All of the library, or only the modules that the contents ask for.
    fn library_pages(&mut self) {
        let site = self;
        let asked = site.asked_for("library/");
        for name in &asked {
            if !site.library.iter().any(|m| m.name == name) { site.problems.push(format!("docs/contents.md: there is no module `{name}` in the library")) }
        }
        if !asked.is_empty() {
            for m in site.library.clone().into_iter().filter(|m| asked.iter().any(|a| a == m.name)) { site.library_page(m) }
            return;
        }
        let mut list = "# The library\n\nWhat comes with Eciton. A file imports the modules it uses, like `import io`.\n\nWhat is there in every file stands under [Without a module](builtins.md).\n".to_string();
        let mut all = vec![Entry::page("Overview", "library/index"), Entry::page("Without a module", "library/builtins")];
        for (group, names) in GROUPS {
            all.push(Entry::group(group));
            list += &format!("\n## {group}\n\n| | |\n| --- | --- |\n");
            for m in names.iter().filter_map(|n| site.library.iter().find(|m| m.name == *n)) {
                all.push(Entry::page(m.name, &format!("library/{}", m.name)));
                list += &format!("| [`{0}`]({0}.md) | {1} |\n", m.name, library::first_sentence(&m.about()));
            }
        }
        for m in site.library.clone() { site.library_page(m) }
        site.pages.push(Page { path: "library/index".into(), title: "The library".into(), text: list, file: None });
        site.pages.push(Page { path: "library/builtins".into(), title: "Without a module".into(), text: library::builtins(), file: None });
        site.menu.push(Section { title: "Library".into(), pages: all });
    }

    fn library_page(&mut self, m: Ref<Module>) {
        let path = format!("library/{}", m.name);
        self.source_page(m, &path);
        self.pages.push(Page { text: library::markdown(m, m.name, &path), path, title: m.name.into(), file: None });
    }

    /// The pages in docs/, in the order of docs/contents.md, or else only the README.
    fn written(&mut self) {
        let Ok(list) = std::fs::read_to_string(self.root.join("docs/contents.md")) else {
            let text = std::fs::read_to_string(self.root.join("README.md")).unwrap_or_else(|_| format!("# {}\n", self.name));
            self.menu.push(Section { title: String::new(), pages: vec![Entry::page(&self.name, "index")] });
            self.pages.push(Page { path: "index".into(), title: self.name.clone(), text, file: Some("README.md".into()) });
            return;
        };
        self.menu.push(Section { title: String::new(), pages: vec![] });
        if let Ok(text) = std::fs::read_to_string(self.root.join(FRONT)) {
            self.menu[0].pages.push(Entry::page("Home", "index"));
            self.pages.push(Page { path: "index".into(), title: self.name.clone(), text, file: Some(FRONT.into()) });
        }
        let (mut chapter, mut part, mut is_in_chapter) = (0, 0, false);
        for line in list.lines() {
            if let Some(name) = line.strip_prefix("# ") { self.name = name.trim().into() }
            if let Some(title) = line.strip_prefix("## ") {
                self.menu.push(Section { title: title.trim().into(), pages: vec![] });
                (chapter, part, is_in_chapter) = (0, 0, false);
            }
            // The name of a group is a chapter if it leads to a page.
            let is_chapter = line.starts_with("### [");
            if !is_chapter && let Some(title) = line.strip_prefix("### ") {
                self.menu.last_mut().unwrap().pages.push(Entry::group(title.trim()));
                is_in_chapter = false;
            }
            let Some((title, file)) = line.strip_prefix("### [").or(line.strip_prefix("- [")).and_then(|l| l.trim_end().strip_suffix(')')).and_then(|l| l.split_once("](")) else { continue };
            let path = file.trim_end_matches(".md").to_string();
            let number = if is_chapter {
                (chapter, part, is_in_chapter) = (chapter + 1, 0, true);
                format!("{chapter}.")
            } else if is_in_chapter {
                part += 1;
                format!("{chapter}.{part}.")
            } else { String::new() };
            self.menu.last_mut().unwrap().pages.push(Entry { title: title.into(), path: path.clone(), number });
            // Those are made from the comments of a module.
            if path.starts_with("library/") || path.starts_with("modules/") { continue }
            let file = format!("docs/{file}");
            match std::fs::read_to_string(self.root.join(&file)) {
                Ok(text) => {
                    let text = self.with_parts(&file, &text);
                    self.pages.push(Page { path, title: title.into(), text, file: Some(file) });
                }
                Err(why) => self.problems.push(format!("docs/contents.md: cannot read {file}: {why}")),
            }
        }
        // The name stands in the list that was read after the front page.
        if let Some(front) = self.pages.iter_mut().find(|p| p.file.as_deref() == Some(FRONT)) { front.title = self.name.clone() }
        let mut forgotten = vec![];
        all_files(&self.root.join("docs"), "docs", ".md", &mut forgotten);
        for file in forgotten.iter().filter(|f| *f != "docs/contents.md" && *f != "docs/llms.md" && *f != FRONT && !self.pages.iter().any(|p| p.file.as_ref() == Some(f))) {
            self.problems.push(format!("docs/contents.md: {file} is not in there, so nobody finds it"));
        }
    }

    /// `<!-- from ../file.md: Heading -->` stands for that part of another file.
    fn with_parts(&mut self, file: &str, text: &str) -> String {
        let mut out = vec![];
        for (i, line) in text.split('\n').enumerate() {
            let Some((other, title)) = line.strip_prefix("<!-- from ").and_then(|l| l.trim_end().strip_suffix(" -->")).and_then(|l| l.split_once(": ")) else {
                out.push(line.to_string());
                continue;
            };
            let path = plain(&format!("{file}/../{other}"));
            match std::fs::read_to_string(self.root.join(&path)).ok().and_then(|t| section_of(&t, title)) {
                Some(part) => out.push(part),
                None => self.problems.push(format!("{file}:{}: there is no \"{title}\" in {path}", i + 1)),
            }
        }
        out.join("\n")
    }

    /// The modules of the project itself, and those of its packages that the contents ask for.
    fn project(&mut self) {
        let asked = self.asked_for("modules/");
        let is_named = |file: Str, name: &String| [format!("packages/{name}/{name}.etn"), format!("packages/{name}/src/{name}.etn")].iter().any(|f| f == file);
        let mut own = vec![];
        if self.root.join("src").is_dir() {
            let look = check::look(&self.files_of(&self.root));
            for p in &look.errors { self.problems.push(format!("{}:{}: {}", p.file, p.error.loc.line, p.error.message)) }
            own.extend(look.modules.iter().filter(|m| m.file.starts_with("src/")).copied());
        }
        if !asked.is_empty() {
            let look = Snippet::new(&asked.iter().map(|m| format!("import {m}\n")).collect::<String>()).look(&self.home).0;
            own.extend(look.modules.iter().filter(|m| asked.iter().any(|a| is_named(m.file, a))).copied());
        }
        let mut pages = vec![];
        for m in own {
            let inner = if m.file.starts_with("packages/") { m.name } else { m.file.trim_start_matches("src/").trim_end_matches(".etn") };
            let name = inner.replace('/', ".");
            let path = format!("modules/{inner}");
            let text = library::markdown(m, &name, &path);
            if !text.contains("\n## ") { continue }
            self.source_page(m, &path);
            self.own.insert(m.file, path.clone());
            self.described.push(m);
            if !asked.iter().any(|a| a == inner) { pages.push(Entry::page(&name, &path)) }
            self.pages.push(Page { path, title: name, text, file: None });
        }
        for name in asked {
            if !self.pages.iter().any(|p| p.path == format!("modules/{name}")) { self.problems.push(format!("docs/contents.md: there is no module `{name}` in this project or its packages")) }
        }
        pages.sort_by(|a, b| a.title.cmp(&b.title));
        if !pages.is_empty() { self.menu.push(Section { title: "Modules".into(), pages }) }
        // Whoever writes their own contents says there what belongs into them.
        if !self.root.join("docs/contents.md").is_file() { self.packages() }
    }

    /// The modules of the packages that the project uses, which are nowhere else for the version it has.
    fn packages(&mut self) {
        let mut pages: Vec<Entry> = vec![];
        let mut last = String::new();
        for (package, path, m) in package_modules(&self.home) {
            let title = path.replace('/', ".");
            let page = format!("packages/{path}");
            let text = library::markdown(m, &title, &page);
            if !text.contains("\n## ") { continue }
            if last != package { pages.push(Entry::group(&package)) }
            last = package;
            self.source_page(m, &page);
            self.own.insert(m.file, page.clone());
            self.described.push(m);
            pages.push(Entry::page(&title, &page));
            self.pages.push(Page { path: page, title, text, file: None });
        }
        if !pages.is_empty() { self.menu.push(Section { title: "Packages".into(), pages }) }
    }

    /// The code of a module as it is, for whoever wants to know how something is done.
    fn source_page(&mut self, m: Ref<Module>, path: &str) {
        let lines: Vec<String> = paint(m.code.trim_end(), &[]).into_iter().enumerate().map(|(i, l)| format!("<span id=\"L{}\">{l}</span>", i + 1)).collect();
        let name = path.split_once('/').map_or(path, |p| p.1);
        let text = format!("# {name}.etn\n\n[What it is for]({}{path}.md)\n\n<pre class=\"code numbered\"><code>{}</code></pre>\n", "../".repeat(path.matches('/').count() + 1), lines.join("\n").replace("\n\n", "\n&#8203;\n"));
        self.pages.push(Page { path: format!("source/{path}"), title: format!("{name}.etn"), text, file: None });
    }

    fn files_of(&self, root: &Path) -> check::Project {
        crate::names::whole(&root.join("src/main.etn"), &HashMap::new())
    }

    /// Whole projects in examples/, with all of their code.
    fn examples(&mut self) {
        let mut names: Vec<String> = self.root.join("examples").read_dir().into_iter().flatten().flatten()
            .filter(|e| e.path().join("eciton.toml").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        let mut pages = vec![];
        for name in names {
            let look = check::look(&self.files_of(&self.root.join("examples").join(&name)));
            for p in &look.errors { self.problems.push(format!("examples/{name}/{}:{}: {}", p.file, p.error.loc.line, p.error.message)) }
            let mut own: Vec<_> = look.modules.iter().filter(|m| !m.is_library && m.texts.is_none()).copied().collect();
            own.sort_by_key(|m| (m.file != "src/main.etn", m.file.starts_with("tests/"), m.file));
            let path = format!("examples/{name}");
            let mut text = format!("# {name}\n\n{}\n", own.first().map(|m| m.about()).unwrap_or_default().split("\n\n").next().unwrap());
            for m in &own {
                let shown = self.source(&look, *m, &path);
                // As one block, or empty lines would end it.
                text += &format!("\n## {} {{#{}}}\n\n<pre class=\"code\"><code>{}</code></pre>\n", m.file, slug(m.file), shown.join("\n").replace("\n\n", "\n&#8203;\n"));
            }
            pages.push(Entry::page(&name, &path));
            self.pages.push(Page { path, title: name, text, file: None });
        }
        if !pages.is_empty() { self.menu.push(Section { title: "Examples".into(), pages }) }
    }

    /// The code of a file, where every name leads to its declaration.
    fn source(&mut self, look: &Look, m: Ref<Module>, page: &str) -> Vec<String> {
        let line_of = |file: Str, line: u32| format!("{}-{line}", slug(file));
        let mut declared = BTreeSet::new();
        for k in &look.marks {
            if let Some((home, loc, name)) = k.thing.declared(k.module) && home == m && let Some(at) = home.place(loc, name) { declared.insert(at.line); }
        }
        let spots: Vec<Spot> = look.marks.iter().filter(|k| k.module == m).filter_map(|k| {
            let mut spot = self.spot(page, k.module.place(k.loc, k.name)?, k.name, &k.thing, k.module);
            if let Some((home, loc, name)) = k.thing.declared(k.module).filter(|d| !d.0.is_library) {
                let part = if matches!(k.thing, Thing::Module(_)) { slug(home.file) } else { line_of(home.file, home.place(loc, name)?.line) };
                spot.href = Some(format!("#{part}"));
            }
            Some(spot)
        }).collect();
        let lines = paint(m.code.trim_end(), &spots);
        lines.into_iter().enumerate().map(|(i, l)| if declared.contains(&(i as u32 + 1)) { format!("<span id=\"{}\">{l}</span>", line_of(m.file, i as u32 + 1)) } else { l }).collect()
    }

    fn spot(&self, page: &str, place: Loc, name: &str, thing: &Thing, used_in: Ref<Module>) -> Spot {
        let class = match thing {
            Thing::Func(_) | Thing::Handler(_) => "f",
            Thing::Module(_) => "m",
            _ if is_upper(name) => "t",
            _ => "",
        };
        let href = self.page_of(thing, used_in).map(|to| self.way(page, &to));
        Spot { place, length: name.chars().count(), class, href, title: thing.show() }
    }

    /// Where something is described.
    fn page_of(&self, thing: &Thing, used_in: Ref<Module>) -> Option<String> {
        if let Thing::Builtin(name) | Thing::BuiltinType(name) = thing {
            if *name == "infinity" { return Some("library/time#infinity".into()) }
            let is_type = matches!(thing, Thing::BuiltinType(_));
            let all = check::builtin_names();
            if !all.iter().any(|(n, t)| n == name && (*t || !is_type)) { return None }
            let is_both = !is_type && all.contains(&(name, true)) && all.contains(&(name, false));
            return Some(format!("library/builtins#{}{name}", if is_both { "make-" } else { "" }));
        }
        let (m, _, name) = thing.declared(used_in)?;
        let page = if m.is_library { format!("library/{}", m.name) } else { self.own.get(m.file)?.clone() };
        let (is_pub, part) = match thing {
            Thing::Module(m) if m.is_trait => return None,
            Thing::Module(_) => return Some(page),
            Thing::Func(f) => match f.of {
                Some((t, _)) => (t.is_pub, t.name),
                None => (f.is_pub, name),
            },
            Thing::Handler(h) => m.all_actors.borrow().iter().find(|a| a.handlers.all().contains(h)).map(|a| (a.is_pub, a.name))?,
            Thing::Shape(s) | Thing::Field(_, s, _) => (s.def.is_pub, s.def.name),
            Thing::Type(d) => (d.is_pub, name),
            Thing::Alias(a) => (a.node.is_pub, name),
            Thing::Actor(a) => (a.is_pub, name),
            Thing::Trait(t) => (t.is_pub, name),
            Thing::Annotation(a) => (a.is_pub, name),
            Thing::Global(g, _) => (g.is_pub, name),
            _ => return None,
        };
        is_pub.then(|| format!("{page}#{part}"))
    }

    /// What a name leads to that stands in a sentence or in a signature.
    fn named(&self, page: &str, text: &str) -> Option<String> {
        let text = text.strip_suffix("()").unwrap_or(text);
        let is_name = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_');
        let own = page.strip_prefix("library/").and_then(|n| self.library.iter().find(|m| m.name == n))
            .or_else(|| self.described.iter().find(|m| self.own.get(m.file).is_some_and(|p| p == page))).copied();
        let part = |m: Ref<Module>, name: &str| {
            let f = m.funcs.borrow().get(name).and_then(|all| all.iter().find(|f| f.is_pub)).map(|f| Thing::Func(*f));
            let t = || m.types.borrow().get(name).map(|t| Thing::Type(*t));
            let s = || m.shapes.borrow().get(name).map(|s| Thing::Shape(*s));
            let a = || m.actors.borrow().get(name).map(|a| Thing::Actor(*a));
            let n = || m.annotations.borrow().get(name).map(|a| Thing::Annotation(*a));
            f.or_else(t).or_else(a).or_else(s).or_else(n).and_then(|t| self.page_of(&t, m))
        };
        if let Some((module, name)) = text.split_once('.') {
            if (module, name) == ("time", "infinity") { return Some("library/time#infinity".into()) }
            return part(*self.library.iter().chain(&self.described).find(|m| m.name == module)?, name).filter(|_| is_name(name));
        }
        if !is_name(text) { return None }
        if let Some(to) = own.and_then(|m| part(m, text)) { return Some(to) }
        if let Some((_, is_type)) = check::builtin_names().iter().find(|(n, _)| *n == text) {
            let name = keep(text.into());
            return self.page_of(&if *is_type { Thing::BuiltinType(name) } else { Thing::Builtin(name) }, self.library[0]);
        }
        if let Some(m) = self.library.iter().find(|m| m.name == text) { return Some(format!("library/{}", m.name)) }
        if let Some(to) = self.described.iter().find(|m| m.name == text).and_then(|m| self.own.get(m.file)) { return Some(to.clone()) }
        if !is_upper(text) { return None }
        self.library.iter().chain(&self.described).find_map(|m| part(*m, text))
    }

    /// What an AI agent reads first: where the pages are, as Markdown. See https://llmstxt.org.
    fn for_agents(&self) -> String {
        let mut out = format!("# {}\n\nEvery page is there as Markdown.\n", self.name);
        if let Ok(text) = std::fs::read_to_string(self.root.join("docs/llms.md")) { out = text }
        for section in &self.menu {
            let pages: Vec<&Entry> = section.pages.iter().filter(|p| !p.path.is_empty() && !p.path.starts_with("examples/") && self.pages.iter().any(|q| q.path == p.path)).collect();
            if pages.is_empty() { continue }
            if !section.title.is_empty() { out += &format!("\n## {}\n", section.title) }
            out.push('\n');
            for p in pages { out += &format!("- [{}]({}.md)\n", p.title, p.path) }
        }
        out
    }

    fn make(&mut self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for page in std::mem::take(&mut self.pages) {
            let html = self.page(&page);
            out.insert(format!("{}.html", page.path), html);
            let is_code = page.path.starts_with("examples/") || page.path.starts_with("source/");
            // Lines that nobody sees are only there to check the code.
            let text: Vec<&str> = page.text.split('\n').filter(|l| !l.starts_with("#| ") && *l != "#|").collect();
            if !is_code { out.insert(format!("{}.md", page.path), text.join("\n")); }
            self.pages.push(page);
        }
        for (at, page, to) in std::mem::take(&mut self.links) {
            let part = if let Some(part) = to.strip_prefix('#') { format!("{page}#{part}") } else { to };
            if !self.anchors.contains(&part) { self.problems.push(format!("{at}: nothing is at {part}")) }
        }
        out.insert("icon.svg".into(), LOGO.into());
        out.insert("style.css".into(), format!("{FONT}{STYLE}"));
        out.insert("script.js".into(), SCRIPT.into());
        for file in ["home.css", "home.js"] {
            if let Ok(text) = std::fs::read_to_string(self.root.join("docs").join(file)) { out.insert(file.into(), text); }
        }
        out.insert("llms.txt".into(), self.for_agents());
        out.insert("search.js".into(), format!("window.PAGES = {};\n", Value::from(std::mem::take(&mut self.index))));
        out
    }

    fn page(&mut self, page: &Page) -> String {
        let at = page.path.as_str();
        let all: Vec<(Event, std::ops::Range<usize>)> =
            Parser::new_ext(&page.text, Options::ENABLE_TABLES | Options::ENABLE_HEADING_ATTRIBUTES | Options::ENABLE_STRIKETHROUGH).into_offset_iter().collect();
        let line_of = |at: usize| page.text[..at].matches('\n').count() + 1;
        let place = |line: usize| match &page.file {
            Some(file) => format!("{file}:{line}"),
            None => format!("{} on the page {}", page.text.split('\n').take(line).filter(|l| l.starts_with("### ")).last().unwrap_or("the top"), page.path),
        };
        self.anchors.insert(at.into());
        let mut parts: Vec<(HeadingLevel, String, String)> = vec![]; // for the list at the side
        let mut words: Vec<(String, String, String)> = vec![(page.title.clone(), at.into(), String::new())]; // for the search
        let mut out: Vec<Event> = vec![];
        let mut i = 0;
        let mut in_link = false;
        let mut listings = 0;
        while i < all.len() {
            let (event, range) = &all[i];
            i += 1;
            match event {
                Event::Start(Tag::Heading { level, id, .. }) => {
                    let end = (i..all.len()).find(|j| matches!(all[*j].0, Event::End(TagEnd::Heading(_)))).unwrap();
                    let title: String = all[i..end].iter().filter_map(|(e, _)| if let Event::Text(t) | Event::Code(t) = e { Some(t.as_ref()) } else { None }).collect();
                    let mut id = id.as_ref().map_or(slug(&title), |i| i.to_string());
                    while !self.anchors.insert(format!("{at}#{id}")) { id += "-2" }
                    if *level != HeadingLevel::H1 {
                        parts.push((*level, id.clone(), title.clone()));
                        words.push((title, format!("{at}#{id}"), String::new()));
                    }
                    out.push(Event::Html(format!("<{level} id=\"{id}\">").into()));
                    while i < end {
                        out.push(all[i].0.clone());
                        i += 1;
                    }
                    out.push(Event::Html(format!("{}</{level}>\n", if *level == HeadingLevel::H1 { String::new() } else { format!(" <a class=\"here\" href=\"#{id}\" aria-label=\"Link to this part\">#</a>") }).into()));
                    i = end + 1;
                }
                Event::Start(Tag::CodeBlock(kind)) => {
                    let mut code = String::new();
                    while let Event::Text(t) = &all[i].0 {
                        code += t;
                        i += 1;
                    }
                    i += 1;
                    let kind = if let CodeBlockKind::Fenced(k) = kind { k.as_ref() } else { "" };
                    let (kind, file, caption) = listing(kind);
                    let output = matches!(&all.get(i), Some((Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(k))), _)) if k.as_ref() == "output").then(|| &all[i + 1].0);
                    let output = if let Some(Event::Text(t)) = output { Some(t.to_string()) } else { None };
                    let html = match kind {
                        "eciton" => self.snippet(at, &code, output.as_deref(), &place, line_of(range.start)),
                        "eciton signature" => {
                            words.last_mut().unwrap().2 += code.lines().next().unwrap_or("");
                            self.signature(at, code.trim_end())
                        }
                        // It stands in several files, so it cannot be checked on its own.
                        "shown" => format!("<pre class=\"code\"><code>{}</code></pre>\n", paint(code.trim_end(), &[]).join("\n")),
                        "sh" => format!("<pre class=\"code shell\"><code>{}</code></pre>\n", code.trim_end().lines().map(|l| match l.strip_prefix("$ ") {
                            Some(l) => format!("<span class=\"typed\">{}</span>", escape(l)),
                            None => escape(l),
                        }).collect::<Vec<_>>().join("\n")),
                        _ => format!("<pre class=\"{}\"><code>{}</code></pre>\n", if kind == "output" { "output" } else { "code" }, escape(code.trim_end())),
                    };
                    let html = if file.is_empty() && caption.is_empty() { html } else {
                        let file = if file.is_empty() { String::new() } else { format!("<div class=\"file\">{}</div>\n", escape(file)) };
                        let caption = if caption.is_empty() { String::new() } else {
                            listings += 1;
                            let chapter = self.entry(at).map_or(String::new(), |e| e.number.split('.').next().unwrap().to_string());
                            let number = if chapter.is_empty() { listings.to_string() } else { format!("{chapter}-{}", self.listing(&chapter)) };
                            format!("<figcaption>Listing {number}: {}</figcaption>", escape(caption))
                        };
                        format!("<figure class=\"listing\">{file}{html}{caption}</figure>\n")
                    };
                    out.push(Event::Html(html.into()));
                }
                Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                    in_link = true;
                    let to = self.resolve(page, dest_url, &place(line_of(range.start)));
                    out.push(Event::Start(Tag::Link { link_type: *link_type, dest_url: to.into(), title: title.clone(), id: id.clone() }));
                }
                Event::End(TagEnd::Link) => {
                    in_link = false;
                    out.push(event.clone());
                }
                Event::Code(text) => {
                    words.last_mut().unwrap().2 += &format!("{text} ");
                    match self.named(at, text).filter(|to| !in_link && !to.split_once('#').is_some_and(|(p, a)| p == at && parts.last().is_some_and(|l| l.1 == a))) {
                        Some(to) => {
                            out.push(Event::Start(Tag::Link { link_type: LinkType::Inline, dest_url: self.way(at, &to).into(), title: CowStr::from(""), id: CowStr::from("") }));
                            out.push(event.clone());
                            out.push(Event::End(TagEnd::Link));
                        }
                        None => out.push(event.clone()),
                    }
                }
                Event::Text(t) => {
                    let text = &mut words.last_mut().unwrap().2;
                    text.push_str(t);
                    text.push(' ');
                    out.push(event.clone());
                }
                Event::SoftBreak => {
                    words.last_mut().unwrap().2.push(' ');
                    out.push(event.clone());
                }
                _ => out.push(event.clone()),
            }
        }
        let mut body = String::new();
        pulldown_cmark::html::push_html(&mut body, out.into_iter());
        for (title, url, text) in words {
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
            self.index.push(json!([title, page.title, relative("", &url), text]));
        }
        self.frame(page, &body, &parts)
    }

    fn entry(&self, at: &str) -> Option<&Entry> { self.menu.iter().flat_map(|s| &s.pages).find(|p| p.path == at) }

    /// The number of the next listing of a chapter. Its pages come one after the other.
    fn listing(&mut self, chapter: &str) -> u32 {
        let n = self.listings.entry(chapter.into()).or_default();
        *n += 1;
        *n
    }

    /// Where a link in a page leads. Those to other pages are written as links to their files.
    fn resolve(&mut self, page: &Page, to: &str, at: &str) -> String {
        if to.contains("://") || to.starts_with("mailto:") { return to.into() }
        if to.starts_with('#') {
            self.links.push((at.into(), page.path.clone(), to.into()));
            return to.into();
        }
        let (file, part) = to.split_once('#').map_or((to, String::new()), |(f, p)| (f, format!("#{p}")));
        let target = plain(&format!("{}/../{file}", page.path));
        let Some(target) = target.strip_suffix(".md") else {
            self.problems.push(format!("{at}: {to} is no page"));
            return to.into();
        };
        let target = format!("{target}{part}");
        if !self.is_elsewhere(&target) { self.links.push((at.into(), page.path.clone(), target.clone())) }
        self.way(&page.path, &target)
    }

    /// Whether it is a part of the library that has no page here.
    fn is_elsewhere(&self, to: &str) -> bool {
        let page = to.split('#').next().unwrap();
        let asked = self.asked_for("library/");
        page.strip_prefix("library/").is_some_and(|name| !asked.is_empty() && !asked.iter().any(|a| a == name) && (name == "index" || name == "builtins" || self.library.iter().any(|m| m.name == name)))
    }

    fn way(&self, from: &str, to: &str) -> String {
        if self.is_elsewhere(to) { format!("{ELSEWHERE}{}", relative("", to)) } else { relative(from, to) }
    }

    fn signature(&self, page: &str, code: &str) -> String {
        let here = page.strip_prefix("library/").or(page.strip_prefix("modules/"));
        let spots: Vec<Spot> = pieces(keep(code.into())).into_iter().filter(|(_, text, kind)| *kind == Some(TokenKind::Type) && text.len() > 1).filter_map(|(place, text, _)| {
            let href = self.named(page, text).filter(|to| here.is_none() || !code.lines().next().unwrap().contains(&format!(" {text}")) || !to.starts_with(page))?;
            Some(Spot { place, length: text.chars().count(), class: "t", href: Some(self.way(page, &href)), title: String::new() })
        }).collect();
        format!("<pre class=\"signature\"><code>{}</code></pre>\n", paint(code, &spots).join("\n"))
    }

    fn snippet(&mut self, page: &str, code: &str, output: Option<&str>, place: &dyn Fn(usize) -> String, line: usize) -> String {
        let mut s = Snippet::new(code);
        // The library is the same everywhere, whoever's pages these are.
        let home = if page.starts_with("library/") { Home::default() } else { self.home.clone() };
        let (look, mut wrong) = s.look(&home);
        // The pages of packages are made from their comments, which are a matter of whoever wrote them.
        let is_foreign = page.starts_with("packages/");
        if is_foreign { wrong.clear() }
        // Hidden lines count too, when somebody looks for a mistake.
        let lines: Vec<usize> = code.lines().enumerate().filter(|(_, l)| !l.starts_with("#| ") && *l != "#|").map(|(i, _)| i).collect();
        let mut bad = vec![];
        for (at, why) in &wrong {
            let at = at.and_then(|i| lines.get(i)).map_or(line, |i| line + 1 + i);
            bad.push(why.clone());
            self.problems.push(format!("{}: {why}", place(at)));
        }
        let print = s.print(output);
        // What stands in the library was run when Eciton was made, in the folder that it is about.
        let is_tried = page.starts_with("library/") && !self.root.join("src/library").is_dir();
        if wrong.is_empty() && !is_tried && !is_foreign && !self.known.contains(&print) && let Some(why) = s.compare(&home, output) {
            self.problems.push(format!("{}: {why}", place(line)));
            bad.push(why);
        }
        if bad.is_empty() { self.right.insert(print); }
        let shown = s.shown.join("\n");
        let is_seen = |k: &&check::Mark| k.module.file.contains("/shown_in_docs");
        let spots: Vec<Spot> = look.marks.iter().filter(is_seen).filter_map(|k| {
            let (_, at) = s.shown_at(k.module.place(k.loc, k.name)?)?;
            Some(self.spot(page, at, k.name, &k.thing, k.module))
        }).collect();
        let bad: String = bad.iter().map(|b| format!("<p class=\"wrong\">{}</p>\n", escape(b))).collect();
        format!("<pre class=\"code\"><code>{}</code></pre>\n{bad}", paint(&shown, &spots).join("\n"))
    }

    /// Stands behind the names of styles and scripts, so a browser does not take old ones for a new page.
    fn stamp(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut hash = std::hash::DefaultHasher::new();
        (FONT, STYLE, SCRIPT).hash(&mut hash);
        for file in ["home.css", "home.js"] { std::fs::read(self.root.join("docs").join(file)).ok().hash(&mut hash) }
        format!("{:08x}", hash.finish() as u32)
    }

    fn frame(&self, page: &Page, body: &str, parts: &[(HeadingLevel, String, String)]) -> String {
        let at = page.path.as_str();
        let to = |path: &str| relative(at, path);
        let link = |p: &Entry| {
            let number = if p.number.is_empty() { String::new() } else { format!("<b>{}</b> ", p.number) };
            format!("<a href=\"{}\"{}>{number}{}</a>", to(&p.path), if p.path == at { " aria-current=\"page\"" } else { "" }, escape(&p.title))
        };
        // The code of a module belongs to where the module is described.
        let home = at.strip_prefix("source/").unwrap_or(at);
        let current = self.menu.iter().find(|s| s.pages.iter().any(|p| p.path == home));
        let is_now = |s: &Section| current.is_some_and(|c| std::ptr::eq(c, s));
        let (mut tabs, mut menu, mut crumb) = (String::new(), String::new(), current.map_or(String::new(), |s| escape(&s.title)));
        for s in self.menu.iter().filter(|s| !s.title.is_empty()) {
            let Some(first) = s.pages.iter().find(|p| !p.path.is_empty()) else { continue };
            let mark = if is_now(s) { " aria-current=\"true\"" } else { "" };
            // What it begins with, and then its chapters or groups.
            let heads: Vec<String> = s.pages.iter().enumerate().filter_map(|(i, p)| {
                let is_early = !p.path.is_empty() && p.number.is_empty() && !s.pages[..i].iter().any(Entry::is_head);
                if is_early || p.number.matches('.').count() == 1 { return Some(link(p)) }
                let first = s.pages[i..].iter().find(|p| !p.path.is_empty()).filter(|_| p.path.is_empty())?;
                Some(format!("<a href=\"{}\">{}</a>", to(&first.path), escape(&p.title)))
            }).collect();
            let has_more = s.pages.iter().any(Entry::is_head);
            let drop = if has_more { format!("<div class=\"drop\"><div>{}</div></div>", heads.concat()) } else { String::new() };
            tabs += &format!("<div class=\"tab\"><a href=\"{}\"{mark}>{}</a>{drop}</div>", to(&first.path), escape(&s.title));
            // Whoever is on a phone has all parts in one list, and the current one is open.
            menu += &format!("<details name=\"part\"{}><summary{mark}>{}</summary><div class=\"pages\">", if is_now(s) { " open" } else { "" }, escape(&s.title));
            if is_now(s) {
                let mut is_open = false;
                for (i, p) in s.pages.iter().enumerate() {
                    if p.is_head() || i == 0 {
                        if is_open { menu += "</ul>" }
                        if p.is_head() { menu += &format!("<h2>{}</h2>", if p.path.is_empty() { escape(&p.title) } else { link(p) }) }
                        menu += "<ul>";
                        is_open = true;
                    }
                    if !p.is_head() { menu += &format!("<li>{}</li>", if p.path == home { link(p).replacen("<a ", if at == home { "<a " } else { "<a aria-current=\"page\" " }, 1) } else { link(p) }) }
                }
                if is_open { menu += "</ul>" }
            } else if has_more {
                menu += &format!("<ul>{}</ul>", heads.iter().map(|h| format!("<li>{h}</li>")).collect::<String>());
            } else {
                menu += &format!("<ul>{}</ul>", s.pages.iter().map(|p| format!("<li>{}</li>", link(p))).collect::<String>());
            }
            menu += "</div></details>";
        }
        let own = current.map_or(&[][..], |s| &s.pages);
        if let Some(i) = own.iter().position(|p| p.path == home) {
            let head = own[..=i].iter().rfind(|p| p.is_head());
            if own[i].is_head() { crumb += &format!(" • Chapter {}", own[i].number.trim_end_matches('.')) }
            else if let Some(h) = head { crumb += &format!(" • {}", escape(&h.title)) }
        }
        let order: Vec<&Entry> = self.menu.iter().flat_map(|s| &s.pages).filter(|p| !p.path.is_empty()).collect();
        let crumb = if crumb.is_empty() || current.is_some_and(|c| c.title.is_empty()) { String::new() } else { format!("<p class=\"crumb\">{crumb}</p>") };
        let kind = match at {
            _ if page.file.as_deref() == Some(FRONT) => "front",
            _ if at.starts_with("library/") || at.starts_with("modules/") => "names",
            _ if at.starts_with("examples/") || at.starts_with("source/") => "code",
            _ => "text",
        };
        let side: String = parts.iter().filter(|p| p.0 <= HeadingLevel::H3).map(|(level, id, title)| format!("<li class=\"{level}\"><a href=\"#{id}\">{}</a></li>", escape(title))).collect();
        let side = if parts.is_empty() { String::new() } else { format!("<nav class=\"parts\" aria-label=\"On this page\"><h2>On this page</h2><ul><li><a href=\"#content\">{}</a></li>{side}</ul></nav>", escape(&page.title)) };
        let here = order.iter().position(|p| p.path == at);
        let step = |i: Option<usize>, class: &str| i.and_then(|i| order.get(i)).map_or(String::new(), |p| format!("<a class=\"{class}\" href=\"{}\">{}</a>", to(&p.path), escape(&p.title)));
        let steps = format!("{}{}", step(here.and_then(|h| h.checked_sub(1)), "before"), step(here.map(|h| h + 1), "after"));
        let source = if kind == "code" { String::new() } else { format!("<a class=\"as-text\" href=\"{}\">View as Markdown</a>", to(&format!("{at}.md"))) };
        let title = if page.title == self.name { escape(&self.name) } else { format!("{} · {}", escape(&page.title), escape(&self.name)) };
        let beside = |file: &str, tag: &str| if kind == "front" && self.root.join("docs").join(file).is_file() { tag.to_string() } else { String::new() };
        include_str!("page.html")
            .replace("{look}", &beside("home.css", "<link rel=\"stylesheet\" href=\"home.css?{stamp}\">")).replace("{moves}", &beside("home.js", "<script src=\"home.js?{stamp}\" defer></script>"))
            .replace("{title}", &title).replace("{name}", &escape(&self.name)).replace("{root}", &"../".repeat(at.matches('/').count()))
            .replace("{tabs}", &tabs).replace("{crumb}", &crumb).replace("{kind}", kind).replace("{alone}", if own.len() < 2 { " alone" } else { "" }).replace("{menu}", &menu).replace("{side}", &side).replace("{steps}", &steps).replace("{source}", &source)
            .replace("{stamp}", &self.stamp()).replace("{version}", env!("CARGO_PKG_VERSION")).replace("{body}", body)
    }
}

/// What can be imported from the packages of a project: the package, its module as in `game/physics`, and what is in there.
fn package_modules(home: &Home) -> Vec<(String, String, Ref<Module>)> {
    let mut out = vec![];
    for (name, dir) in crate::packages::installed(&home.root) {
        let mut files = vec![];
        all_files(&dir.join("src"), &name, ".etn", &mut files);
        files.retain(|f| *f != format!("{name}/main.etn"));
        // `game/src/game.etn` is the module `game`, and `game/src/physics.etn` is `game.physics`.
        let mut paths: Vec<String> = files.iter().map(|f| f.trim_end_matches(".etn").to_string()).map(|p| if p == format!("{name}/{name}") { name.clone() } else { p }).collect();
        paths.sort();
        let code: String = paths.iter().map(|p| format!("import {}\n", p.replace('/', "."))).collect();
        let look = Snippet::new(&code).look(home).0;
        for path in paths {
            let inner = path.strip_prefix(&format!("{name}/")).unwrap_or(&name);
            let files = [format!("packages/{name}/src/{inner}.etn"), format!("packages/{name}/{inner}.etn")];
            if let Some(m) = look.modules.iter().find(|m| files.iter().any(|f| f == m.file)) { out.push((name.clone(), path, *m)) }
        }
    }
    out
}

fn all_files(folder: &Path, name: &str, ending: &str, out: &mut Vec<String>) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        let name = format!("{name}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() { all_files(&entry.path(), &name, ending, out) } else if name.ends_with(ending) { out.push(name) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_is_in_one_group() {
        std::thread::Builder::new().stack_size(crate::STACK).spawn(|| {
            for m in library_modules() { assert_eq!(GROUPS.iter().flat_map(|g| g.1).filter(|n| **n == m.name).count(), 1, "{} in GROUPS of src/docs/mod.rs", m.name) }
        }).unwrap().join().unwrap();
    }

    /// Whoever adds something for others says what it is.
    #[test]
    fn everything_public_has_a_comment() {
        std::thread::Builder::new().stack_size(crate::STACK).spawn(|| {
            for m in library_modules() {
                assert!(!m.about().is_empty(), "{} says nothing about itself", m.name);
                let text = library::markdown(m, m.name, m.name);
                let parts: Vec<&str> = text.split("\n### ").skip(1).collect();
                for part in parts {
                    let about = part.split("```").nth(2).unwrap_or("").split("\n## ").next().unwrap();
                    assert!(!about.trim().is_empty(), "{}: {} has no comment", m.name, part.lines().next().unwrap());
                }
            }
        }).unwrap().join().unwrap();
    }

    #[test]
    fn every_keyword_is_in_the_reference() {
        let text = std::fs::read_to_string("docs/reference/keywords.md").unwrap();
        for word in crate::syntax::KEYWORDS.iter().chain(&["alias", "newtype", "annotation", "call", "cast", "on", "child", "restart", "within", "after"]) {
            assert!(text.contains(&format!("| `{word}` |")), "{word} is not in docs/reference/keywords.md");
        }
    }

    #[test]
    fn makes_ways_between_pages() {
        assert_eq!(relative("guide/a", "library/lists#map"), "../library/lists.html#map");
        assert_eq!(relative("library/lists", "library/lists#map"), "#map");
        assert_eq!(relative("index", "style.css"), "style.css");
        assert_eq!(plain("guide/a/../../library/lists.md"), "library/lists.md");
        assert_eq!(listing("eciton src/main.etn \"What it shows\""), ("eciton", "src/main.etn", "What it shows"));
        assert_eq!((listing("sh"), listing("toml eciton.toml")), (("sh", "", ""), ("toml", "eciton.toml", "")));
        assert_eq!(slug("Which kind of actor?"), "which-kind-of-actor");
        assert_eq!(section_of("# a\n## 2. Rules\nx\n### y\nz\n## 3. No", "Rules").unwrap(), "x\n### y\nz");
    }
}
