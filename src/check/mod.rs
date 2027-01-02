//! Finds out what every name and every expression in a program means, and reports
//! what cannot be right before the program runs.

mod assets;
mod body;
mod builtins;
mod c;
mod call;
mod expr;
mod html;
mod marks;
mod module;
mod notes;
mod pattern;
mod talk;
mod texts;
#[cfg(test)]
mod tests;
mod traits;
mod tree;
mod types;

pub use assets::Assets;
pub use builtins::{builtin, home, is_library, names as builtin_names, LIBRARY, NEWS, TYPES};
pub use marks::{signature, Mark, Thing, HERE};
pub use module::{library_file, warm_up, Problem};
pub use notes::{is_written_out, FORMATS};
pub use pattern::each_way;
pub use talk::{Before, Gift, Heard, Step, Talk};
pub use tree::*;
pub use types::*;

use crate::coverage::Point;
use crate::syntax::{self, Error, Kind as Syntax, Loc, Str, N};
use crate::watch::{Look as Watched, Seen};
pub use body::UNUSED;
use body::Body;
use module::Loader;
use marks::is_here;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Says where the files of a program are.
#[derive(Default)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,         // imports of the project's own files start with it
    pub main: Option<String>, // the file with main, or none to only look at the tests
    pub tests: Vec<String>,
    pub also: Vec<String>, // files to look at that nobody has to import
    pub own: Vec<String>, // more of them, with a warning if nobody imports one
    pub open: HashMap<String, String>, // what an editor has of a file, by its path from the root
    pub is_mended: bool, // what cannot be read is left out, and the rest is looked at
    pub is_part: bool, // main need not have a function `main`
    pub shows: bool, // an example, where a value can stand alone to say what it is
    pub calls_c: Option<Vec<String>>, // the packages that may, if anybody asks
    pub assets: Option<Assets>, // all there are, instead of those on the disk
    pub folders: OnceCell<BTreeMap<String, PathBuf>>, // see `places`
    pub seen: Option<RefCell<Vec<Seen>>>, // what the compiler looked at, for `--watch`
    pub measures: bool, // the program notes where it comes by, for `--coverage`
}

impl Project {
    /// Comes before every look at something on the disk.
    pub fn sees(&self, path: &Path, kind: Watched) {
        if let Some(seen) = &self.seen { seen.borrow_mut().push(Seen::now(path.into(), kind)) }
    }

    /// The folders that stand for something in `packages/`. Everything here keeps calling their files
    /// `packages/<name>/...`, so only what opens a file or shows its name has to know.
    fn places(&self) -> &BTreeMap<String, PathBuf> {
        self.folders.get_or_init(|| crate::packages::places(&self.root))
    }

    /// Where a file is that is called like this from the root.
    pub fn place(&self, file: &str) -> PathBuf {
        for (at, dir) in self.places() {
            let Some(rest) = file.strip_prefix(at.as_str()) else { continue };
            // What a folder needs in another version than the project stands in the project.
            if rest.is_empty() { return dir.clone() }
            if let Some(rest) = rest.strip_prefix('/') && rest != "packages" && !rest.starts_with("packages/") { return dir.join(rest) }
        }
        self.root.join(file)
    }

    /// Everything that a file is called here.
    pub fn names_of(&self, path: &Path) -> Vec<String> {
        let own = path.strip_prefix(&self.root).ok().and_then(Path::to_str).map(str::to_string);
        let inside = self.places().iter().filter_map(|(at, dir)| Some(format!("{at}/{}", path.strip_prefix(dir).ok()?.to_str()?)));
        own.into_iter().chain(inside.filter(|name| self.place(name) == path)).collect()
    }

    /// How a mistake calls a file: the way to it from the root.
    pub fn shown(&self, file: &str) -> String {
        let path = self.place(file);
        if path == self.root.join(file) { file.into() } else { crate::packages::relative(&self.root, &path) }
    }
}

/// What an editor wants to know about a program, mistakes or not.
#[derive(Default)]
pub struct Look {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
    pub modules: Vec<Ref<Module>>,
    pub marks: Vec<Mark>,
    pub offers: Vec<(Str, Thing)>, // what could stand at the name HERE
    pub words: Option<&'static [&'static str]>, // the only words that could too, if it is clear
    pub here: Here,
    pub is_whole: bool, // nothing had to be left out
}

/// What the checker knew at the name HERE.
#[derive(Default, Clone, Copy)]
pub struct Here {
    pub want: Option<Ty>, // of the value that belongs there
    pub before: Option<Ty>, // of what stands before the dot or `|>`
    pub actor: Option<Ref<Actor>>, // whose handler it is in
}

/// A program without mistakes.
pub struct Program {
    pub modules: Vec<Ref<Module>>, // imported ones first
    pub main: Option<Ref<Func>>,
    pub tests: Vec<Ref<Func>>,
    pub constants: Vec<Constant>, // in the order they are worked out
    pub registries: Vec<Ref<Registry>>,
    pub warnings: Vec<Problem>,
    pub shown: HashMap<Str, String>, // files with another name for people
    #[cfg_attr(not(test), allow(dead_code))]
    pub assets: Assets, // the same as in the code
    pub points: Vec<Point>,
}

const MOST_ERRORS: usize = 20;

/// Looks at a whole program. What belongs to one function is in b.
struct Checker<'a> {
    project: &'a Project,
    assets: Assets, // those that are used
    errors: Vec<Problem>,
    warnings: Vec<Problem>,
    unused: Vec<(Ref<Module>, Problem)>, // names nobody uses
    modules: Vec<Ref<Module>>,
    work: Vec<(Ref<Module>, &'static [N])>, // what is looked at: all of it, or what `eciton repl` has just read
    line: Option<Ref<Func>>, // what stands alone in there
    before: usize, // so many constants have their values already
    registries: Vec<Ref<Registry>>,
    constants: Vec<Constant>,
    tests: Vec<Ref<Func>>,
    builtins: HashMap<Str, builtins::Builtin>,
    marks: RefCell<Vec<Mark>>,
    offers: Vec<(Str, Thing)>,
    words: Option<&'static [&'static str]>,
    here: Here,
    is_whole: bool,
    wanted: Option<Ty>, // where the name stands that is looked at
    is_note: bool, // inside of an annotation
    missing: RefCell<Vec<Missing>>,
    unread: Option<Vec<(Ref<Module>, Loc, Ty)>>, // types that data is read into, as long as nobody knows all defaults
    calls_c: Option<Vec<String>>,
    points: Vec<Point>,
    point_at: HashMap<(Str, Loc), usize>,
    m: Ref<Module>, // whose names are in reach
    b: Body,
}

/// A module of the library that a file uses and does not import.
struct Missing {
    module: Ref<Module>,
    library: Ref<Module>,
    what: Str, // the name that was used: that of the library, or of something in it
    loc: Loc,
}

/// How a mistake says that an import is missing. Editors offer to add it.
const ADD: &str = "add `import ";

/// The import that would mend a mistake.
pub fn missing_import(message: &str) -> Option<&str> {
    message.rsplit_once(ADD)?.1.strip_suffix('`')
}

/// Reads and checks a program.
pub fn check(project: &Project) -> Result<Program, Vec<Problem>> {
    let (mut c, main) = look_at(project).map_err(|p| unreadable(project, p))?;
    if !c.errors.is_empty() {
        c.errors.truncate(MOST_ERRORS);
        return Err(c.errors);
    }
    let shown = c.modules.iter().filter(|m| m.file.starts_with("packages/")).map(|m| (m.file, project.shown(m.file))).collect();
    Ok(Program { shown, assets: c.assets, modules: c.modules, main, tests: c.tests, constants: c.constants, registries: c.registries, warnings: c.warnings, points: c.points })
}

/// A program is only checked when all of it can be read. So if one file cannot, this looks for all mistakes of that kind at once, in the
/// other files of the project too.
fn unreadable(project: &Project, first: Problem) -> Vec<Problem> {
    let code_of = |file: &str| project.open.get(file).cloned().or_else(|| std::fs::read_to_string(project.place(file)).ok());
    let in_file = |file: Str| -> Vec<Problem> { code_of(file).map(|code| syntax::mistakes(syntax::keep(code))).unwrap_or_default().into_iter().map(|error| Problem { file, error }).collect() };
    // Texts are in files of another kind.
    let mut all = if first.file.ends_with(".etn") { in_file(first.file) } else { vec![] };
    // It is about something else, like an import.
    if all.is_empty() { return vec![first] }
    let mut files: Vec<String> = project.main.iter().chain(&project.also).chain(&project.own).chain(&project.tests).cloned().collect();
    files.sort();
    files.dedup();
    for file in files { if file != first.file { all.extend(in_file(syntax::keep(file))) } }
    all.truncate(MOST_ERRORS);
    all
}

/// Reads and checks a program for an editor.
pub fn look(project: &Project) -> Look {
    match look_at(project) {
        Ok((c, _)) => Look { errors: c.errors, warnings: c.warnings, modules: c.modules, marks: c.marks.into_inner(), offers: c.offers, words: c.words, here: c.here, is_whole: c.is_whole },
        Err(p) => Look { errors: unreadable(project, p), ..Look::default() },
    }
}

/// The modules of the library, looked at.
pub fn library_modules() -> Vec<Ref<Module>> {
    let look = look(&Project { root: "/dev/null/eciton".into(), main: Some("main.etn".into()), open: HashMap::from([("main.etn".to_string(), "fn main() do\nend\n".to_string())]), ..Project::default() });
    let mut all: Vec<_> = look.modules.into_iter().filter(|m| m.is_library).collect();
    all.sort_by_key(|m| m.name);
    all
}

fn look_at(project: &Project) -> Result<(Checker<'_>, Option<Ref<Func>>), Problem> {
    let mut library = module::library();
    let is_library = module::own_library(project, &mut library)?;
    let mut l = Loader::new(project, library);
    let nowhere = Loc::default();
    let main = match &project.main {
        Some(file) if !is_library => Some(l.load(file.trim_end_matches(".etn"), "", nowhere)?),
        _ => None,
    };
    for file in &project.also { l.load(file.trim_end_matches(".etn"), "", nowhere)?; }
    for file in &project.tests { l.load(file.trim_end_matches(".etn"), "", nowhere)?.is_test.set(true) }
    let own: Vec<Ref<Module>> = project.own.iter().map(|file| l.load(file.trim_end_matches(".etn"), "", nowhere)).collect::<Result<_, _>>()?;
    l.order.extend(l.library.iter());
    let near = module::within_reach(&l.order);
    module::read_whole(&near);
    let mut c = Checker::new(project, l.order.clone());
    let main = c.run(main, project.is_part, near);
    c.report_missing();
    for m in own {
        // What has a `main` is a program of its own, for `eciton run src/import.etn`.
        let is_used = m.funcs.borrow().contains_key("main") || l.order.iter().any(|o| o.imports.borrow().values().any(|i| *i == m));
        if is_used { continue }
        match c.errors.iter_mut().filter(|p| p.file == m.file).min_by_key(|p| p.error.loc) {
            Some(p) => p.error.message += " (nobody imports this file)",
            None => c.warnings.push(Problem { file: m.file, error: Error { loc: Loc { line: 1, col: 1 }, message: "nobody imports this file, so it is in no program".into() } }),
        }
    }
    // What was left out is not missing.
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    c.errors.retain(|p| !l.lost.iter().any(|name| p.error.message.split(|c| !is_word(c)).any(|w| w == *name)));
    c.is_whole = l.broken.is_empty();
    c.errors.append(&mut l.broken);
    c.report_unused();
    for p in &mut c.errors { if let Some(better) = with_import(&l, p) { p.error.message = better } }
    for list in [&mut c.errors, &mut c.warnings] {
        list.sort_by(|a, b| (a.file, a.error.loc, &a.error.message).cmp(&(b.file, b.error.loc, &b.error.message)));
        list.dedup();
    }
    Ok((c, main))
}

/// Says how to import a module of the project that a mistake is about.
fn with_import(l: &Loader, p: &Problem) -> Option<String> {
    let message = &p.error.message;
    if let Some(start) = message.strip_suffix(" and is not imported here") {
        let name = start.strip_suffix('`')?.rsplit('`').next()?;
        return Some(format!("{message}: {ADD}{}`", l.import_for(p.file, name)?));
    }
    // A function of the library can have the same name.
    let (name, rest) = message.strip_prefix('`')?.split_once('`')?;
    if !rest.starts_with(" is not defined") && !rest.starts_with(" belongs to module ") { return None }
    let module = l.order.iter().find(|m| m.file == p.file)?;
    let line = module.code.split('\n').nth(p.error.loc.line as usize - 1)?;
    if !line.contains(&format!("{name}.")) { return None }
    Some(format!("`{name}` is not imported here: {ADD}{}`", l.import_for(p.file, name)?))
}

/// Finds a type or another name for one, and whether it is public.
#[allow(clippy::type_complexity)]
fn type_named(name: Str) -> impl Fn(Ref<Module>) -> Option<(Result<Ref<TypeDef>, Ref<Alias>>, bool)> {
    move |m| {
        let alias = m.aliases.borrow().get(name).map(|a| (Err(*a), a.node.is_pub));
        alias.or_else(|| m.types.borrow().get(name).map(|d| (Ok(*d), d.is_pub)))
    }
}

/// Something that runs, without parameters and without a value.
fn new_func(name: Str, module: Ref<Module>, loc: Loc) -> Func {
    Func {
        name, module, is_pub: false, type_params: vec![], params: vec![], ret: basic(Head::Unit), body: Later::new(), loc, node: None, in_rust: None, in_c: None, is_test: false, of: None,
        calls: Default::default(), reads: Default::default(),
    }
}

fn new_var(name: Str, ty: Ty, loc: Loc, used: bool) -> Ref<Var> {
    Ref::new(Var { name, ty, loc, used: Cell::new(used), shape: Cell::new(None) })
}

fn invalid() -> Ty {
    basic(Head::Invalid)
}

fn quoted(name: &str) -> String {
    format!("`{name}`")
}

impl<'a> Checker<'a> {
    /// Adds a mistake and gives an expression that fits everywhere, so nothing else is
    /// said about it.
    fn report(&mut self, loc: Loc, message: impl Into<String>) -> Expr {
        self.errors.push(Problem { file: self.m.file, error: Error { loc, message: message.into() } });
        self.nothing(loc)
    }

    /// Knows these modules, and looks at all of them.
    fn new(project: &'a Project, modules: Vec<Ref<Module>>) -> Checker<'a> {
        let first = modules[0];
        let mut c = Checker {
            project, assets: Assets::new(),
            errors: vec![], warnings: vec![], unused: vec![], work: modules.iter().map(|m| (*m, &m.get().program.get().body[..])).collect(), line: None, before: 0, modules, registries: vec![], constants: vec![], tests: vec![],
            builtins: HashMap::new(), marks: Default::default(), offers: vec![], words: None, here: Here::default(), is_whole: true, wanted: None, is_note: false, missing: Default::default(), unread: None, calls_c: project.calls_c.clone(), points: vec![], point_at: HashMap::new(), m: first, b: Body::new(Ref::new(new_func("", first, Loc::default()))),
        };
        c.builtins = c.read_builtins();
        c.marks.borrow_mut().clear(); // these stand in no file
        c
    }

    fn nothing(&self, loc: Loc) -> Expr {
        Expr { loc, ty: invalid(), kind: Kind::Nothing }
    }

    fn warn(&mut self, loc: Loc, message: String) {
        self.warnings.push(Problem { file: self.m.file, error: Error { loc, message } });
    }

    /// Names nobody uses are mistakes too, unless their line ends with `# --ignore`. Another
    /// mistake can be the reason that one is not used, so those come first.
    fn report_unused(&mut self) {
        let unused = std::mem::take(&mut self.unused);
        if !self.errors.is_empty() { return }
        let mut ignored: HashMap<Str, Vec<u32>> = HashMap::new();
        for (m, p) in unused {
            let lines = ignored.entry(m.file).or_insert_with(|| syntax::ignored_lines(m.code));
            if !lines.contains(&p.error.loc.line) { self.errors.push(p) }
        }
    }

    fn each(&mut self, mut f: impl FnMut(&mut Self, N)) {
        for (m, nodes) in self.work.clone() {
            self.m = m;
            for n in nodes { f(self, n) }
        }
    }

    /// Looks at all declarations, and into the functions and actors of what is `near`.
    fn run(&mut self, main: Option<Ref<Module>>, is_part: bool, near: Vec<Ref<Module>>) -> Option<Ref<Func>> {
        self.each(Self::declare_trait);
        self.each(Self::declare_type);
        self.each(Self::declare_fields);
        self.each(Self::declare_listed);
        self.each(Self::declare_impl);
        self.each(Self::declare_rest);
        self.check_registries();
        self.each(|c, n| if let Syntax::Type(d) = &n.kind && let Some(def) = c.own_type(d, n.loc) { c.notes_on(d, def) });
        self.unread = Some(vec![]);
        // Those of the library first, as others can need them.
        self.work.sort_by_key(|(m, _)| !m.is_library);
        self.each(|c, n| if let Syntax::Let(l) = &n.kind { c.constant(l, n.loc) });
        // Those can use all constants.
        self.each(Self::defaults);
        for (m, loc, t) in self.unread.take().unwrap_or_default() {
            self.m = m;
            self.reads_into(loc, t);
        }
        let is_new = |f: &Ref<Func>| f.in_rust.is_none() && f.in_c.is_none() && f.body.get().is_none();
        for (m, _) in self.work.clone() {
            if !near.contains(&m) { continue }
            self.m = m;
            let funcs = m.all_funcs.borrow().clone();
            for f in funcs.into_iter().filter(is_new) { self.function(f, None, &f.node.unwrap().body) }
            for i in m.impls.borrow().clone() {
                for f in i.funcs.all().iter().filter(|f| is_new(f)) { self.function(*f, None, &f.node.unwrap().body) }
            }
        }
        self.each(|c, n| match &n.kind {
            _ if !near.contains(&c.m) => {}
            Syntax::Server(s) => if let Some(a) = c.own_actor(s.name, n) { c.server(a, s) },
            Syntax::Supervisor(s) => if let Some(a) = c.own_actor(s.name, n) { c.supervisor(a, s) },
            Syntax::Test(name, body) => {
                if !c.m.is_test.get() {
                    let name = c.m.name;
                    c.report(n.loc, format!("tests have files of their own: this one goes into tests/{name}_test.etn"));
                }
                let t = Ref::new(Func { is_test: true, ..new_func(name, c.m, n.loc) });
                c.function(t, None, body);
                c.tests.push(t);
            }
            _ => {}
        });
        let main = main.filter(|m| !is_part || m.funcs.borrow().contains_key("main")).and_then(|m| {
            self.m = m;
            self.find_main()
        });
        self.order_of_constants();
        // Their values may need functions that nobody looked into.
        self.constants.retain(|k| near.contains(&k.module));
        for (i, k) in self.constants.iter().enumerate() {
            for (g, _) in &k.globals { g.order.set(self.before + i) }
        }
        main
    }

    fn find_main(&mut self) -> Option<Ref<Func>> {
        let found = self.m.funcs.borrow().get("main").map(|all| all[0]);
        match found {
            None => { self.report(Loc { line: 1, col: 1 }, "there is no `main` function to start with"); }
            Some(f) if !f.params.is_empty() => { self.report(f.loc, "`main` takes no arguments"); }
            Some(f) if f.ret.is(Head::Result) && f.ret.now().args[0].is(Head::Unit) => {}
            Some(f) if !f.ret.is(Head::Unit) => { self.report(f.loc, format!("`main` returns nothing, or `Result[Void, String]` if it can fail. Nobody is there to look at {}", f.ret)); }
            _ => {}
        }
        found
    }

    // ---- declarations

    /// The actor that was made from this declaration, if its name was free.
    fn own_actor(&self, name: &str, n: N) -> Option<Ref<Actor>> {
        self.m.actors.borrow().get(name).copied().filter(|a| std::ptr::eq(a.node, n))
    }

    /// Reports a second declaration of a type.
    fn is_taken(&mut self, name: Str, loc: Loc) -> bool {
        let m = self.m;
        if m.types.borrow().contains_key(name) || m.aliases.borrow().contains_key(name) || m.actors.borrow().contains_key(name) || m.traits.borrow().contains_key(name) {
            self.report(loc, format!("`{name}` is declared twice"));
        } else if has_built_in(name) {
            self.report(loc, format!("`{name}` is built into eciton"));
        } else {
            return false;
        }
        true
    }

    fn type_params(&mut self, params: &[syntax::TypeParam], loc: Loc) -> Vec<Ref<TypeParam>> {
        let mut out: Vec<Ref<TypeParam>> = vec![];
        for p in params {
            if out.iter().any(|q| q.name == p.name) { self.report(loc, format!("two type parameters are called `{}`", p.name)); }
            let bounds = p.bounds.iter().filter_map(|(b, at)| {
                if let Some(ability) = Ability::named(b) { return Some(ability) }
                match self.find_trait(b, loc) {
                    Ok(Some(t)) => {
                        self.mark(*at, b, Thing::Trait(t));
                        return Some(Ability::Has(t));
                    }
                    Ok(None) => { self.report(loc, format!("`{b}` is nothing a type can do. There is Ord, Num, and every trait")); }
                    Err(_) => {}
                }
                None
            }).collect();
            out.push(Ref::new(TypeParam { name: p.name, bounds }));
        }
        out
    }

    fn declare_type(&mut self, n: N) {
        let (m, loc) = (self.m, n.loc);
        let (name, is_pub) = match &n.kind {
            Syntax::Alias(a) => {
                if !self.is_taken(a.name, loc) {
                    let alias = Ref::new(Alias { node: a, loc, module: m, busy: Cell::new(false) });
                    self.mark(loc, a.name, Thing::Alias(alias));
                    m.aliases.borrow_mut().insert(a.name, alias);
                }
                return;
            }
            Syntax::Type(t) => {
                if !self.is_taken(t.name, loc) {
                    let params = self.type_params(&t.params, loc);
                    let def = TypeDef { name: t.name, module: m, is_pub: t.is_pub, form: t.form, params, is_twice: Cell::new(false), shapes: Later::new(), shared: Later::new(), loc, notes_begin: t.notes.first().map_or(loc, |n| n.loc), notes: Later::new(), defaults: Ref::new(new_func(t.name, m, loc)) };
                    let def = Ref::new(def);
                    for other in self.modules.iter().filter(|o| **o != m && !o.is_library && !m.is_library) {
                        let Some(other) = other.types.borrow().get(t.name).copied() else { continue };
                        other.is_twice.set(true);
                        def.is_twice.set(true);
                    }
                    self.mark(loc, t.name, Thing::Type(def));
                    m.types.borrow_mut().insert(t.name, def);
                }
                return;
            }
            Syntax::Annotation(a) => return self.declare_annotation(a, loc),
            Syntax::C(c) => return c.types.iter().for_each(|t| self.declare_type(t)),
            Syntax::Server(s) => (s.name, s.is_pub),
            Syntax::Supervisor(s) => (s.name, s.is_pub),
            Syntax::Protocol(p) => (p.name, p.is_pub),
            _ => return,
        };
        if !self.is_taken(name, loc) {
            let a = Ref::new(Actor {
                name, module: m, is_pub, loc, node: n, params: Later::new(), state: Later::new(), handlers: Later::new(), sup: Later::new(), is_twice: Cell::new(false),
            });
            for other in self.modules.iter().filter(|o| **o != m && !o.is_library && !m.is_library) {
                let Some(other) = other.actors.borrow().get(name).copied() else { continue };
                other.is_twice.set(true);
                a.is_twice.set(true);
            }
            self.mark(loc, name, Thing::Actor(a));
            m.actors.borrow_mut().insert(name, a);
            m.all_actors.borrow_mut().push(a);
        }
    }

    fn own_type(&self, t: &syntax::TypeDecl, loc: Loc) -> Option<Ref<TypeDef>> {
        self.m.types.borrow().get(t.name).copied().filter(|d| d.loc == loc)
    }

    fn declare_fields(&mut self, n: N) {
        let (m, loc) = (self.m, n.loc);
        if let Syntax::Annotation(a) = &n.kind { return self.params_of_annotation(a, loc) }
        if let Syntax::C(c) = &n.kind { return c.types.iter().for_each(|t| self.declare_fields(t)) }
        let Syntax::Type(d) = &n.kind else { return };
        let Some(def) = self.own_type(d, loc) else { return };
        if d.form == syntax::TypeForm::C {
            def.shapes.set(vec![]);
            return;
        }
        if self.has_no_shapes(d, loc) {
            def.shapes.set(vec![]);
            return;
        }
        let mut all: Vec<Ref<Shape>> = vec![];
        for s in &d.shapes {
            let name = s.name;
            let mut fields: Vec<Ref<Field>> = vec![];
            for f in &s.fields {
                if fields.iter().any(|g| g.name == f.name) { self.report(loc, format!("`{name}` has two fields called `{}`", f.name)); }
                let ty = match &f.ann {
                    Some(ann) => self.type_of(ann, &def.params, loc),
                    None if f.name.starts_with(char::is_uppercase) => self.report(loc, format!("a field needs a name in front of its type: `{name}({}: {})`", if s.fields.len() == 1 { "value" } else { "first" }, f.name)).ty,
                    None => self.report(loc, format!("`{}` in `{}` needs a type", f.name, d.name)).ty,
                };
                fields.push(Ref::new(Field { name: f.name, begins: f.loc, ty, node: f.default, notes: Later::new(), default: Later::new() }));
            }
            let shape = Ref::new(Shape { name, begins: s.loc, def, index: all.len(), fields, notes: Later::new() });
            all.push(shape);
            self.mark(shape.starts(), name, Thing::Shape(shape));
            for f in &shape.fields { self.mark(f.begins, f.name, Thing::Field(*f, shape, f.ty)) }
            let other = m.shapes.borrow().get(name).copied();
            let is_type = m.types.borrow().get(name).is_some_and(|t| *t != def) || name != d.name && has_built_in(name);
            if let Some(other) = other {
                self.report(loc, if other.def == def {
                    format!("`{}` has two variants called `{name}`", d.name)
                } else {
                    format!("`{name}` is the name of a variant of `{}` already", other.def.name)
                });
            } else if is_type {
                self.report(loc, format!("`{name}` is the name of a type already"));
            } else {
                m.shapes.borrow_mut().insert(name, shape);
            }
        }
        def.shared.set(all[0].fields.iter().copied().filter(|f| {
            all.iter().all(|s| s.fields.iter().any(|g| g.name == f.name && same_type(g.ty, f.ty)))
        }).collect());
        def.shapes.set(all);
        if def.is_new() && is_unending(def) {
            self.report(loc, format!("`{}` holds itself, so no value of it could ever be made", d.name));
        }
    }

    /// Catches `type UserId = Int`, which looks like another name for a type.
    fn has_no_shapes(&mut self, d: &syntax::TypeDecl, loc: Loc) -> bool {
        let is_type = |name: Str| built_in(name).is_some() || name != d.name && self.m.types.borrow().contains_key(name);
        if d.form != syntax::TypeForm::Shapes || d.shapes.iter().any(|s| !s.fields.is_empty() || !is_type(s.name)) { return false }
        let (own, name) = (d.name, d.shapes[0].name);
        self.report(loc, if d.shapes.len() > 1 {
            format!("these are types, and not variants of `{own}`. Give each variant a name of its own, with the type inside")
        } else {
            format!("`{name}` is a type, and not a variant of `{own}`. To give it another name, write `alias {own} = {name}` or `newtype {own} = {name}`")
        });
        true
    }

    fn params(&mut self, name: Str, loc: Loc, params: &[syntax::Param], types: &[Ref<TypeParam>], has_versions: bool) -> Vec<Ref<Var>> {
        let mut out: Vec<Ref<Var>> = vec![];
        let mut missing = false;
        for p in params {
            let at = p.loc.unwrap_or(loc);
            let ty = if p.name == "self" {
                self.report(at, "`self` is no parameter: functions stand on their own").ty
            } else if let Some(ann) = &p.ann {
                self.type_of(ann, types, at)
            } else if !has_versions {
                self.report(at, format!("`{}` in `{name}` needs a type", p.name)).ty
            } else {
                if !missing { self.report(loc, format!("`{name}` needs its types in a line above its clauses")); }
                missing = true;
                invalid()
            };
            if p.name != "_" && !has_versions && out.iter().any(|q| q.name == p.name) {
                self.report(at, format!("two parameters are called `{}`", p.name));
            }
            let v = new_var(p.name, ty, at, true);
            if !has_versions { self.mark(at, p.name, Thing::Var(v)) }
            out.push(v);
        }
        out
    }

    fn signature(&mut self, f: &'static syntax::Fn) -> Func {
        let type_params = self.type_params(&f.type_params, f.loc);
        let has_versions = matches!(f.body[..], [syntax::Node { kind: Syntax::Versions(..), .. }]);
        let params = self.params(f.name, f.loc, &f.params, &type_params, has_versions);
        let ret = f.ret.as_ref().map_or(basic(Head::Unit), |t| self.type_of(t, &type_params, f.loc));
        Func { type_params, params, ret, is_pub: f.is_pub, node: Some(f), ..new_func(f.name, self.m, f.loc) }
    }

    fn declare_rest(&mut self, n: N) {
        let (m, loc) = (self.m, n.loc);
        let has_func = |name| m.funcs.borrow().contains_key(name);
        let has_global = |name| m.globals.borrow().contains_key(name);
        match &n.kind {
            Syntax::Import(path) => {
                let name = path.rsplit('.').next().unwrap();
                let found = m.imports.borrow().get(name).copied();
                if let Some(other) = found { self.mark(loc, name, Thing::Module(other)) }
            }
            Syntax::Type(_) | Syntax::Alias(_) | Syntax::Test(..) | Syntax::Trait(_) | Syntax::Impl(_) | Syntax::Annotation(_) => {}
            Syntax::Extern(f) if m.is_library => self.declare_extern(f),
            Syntax::Extern(_) => { self.report(loc, "a function of C stands with its library: extern \"libz.so.1\" do ... end"); }
            Syntax::C(c) => self.declare_c(c, loc),
            Syntax::Fn(f) => {
                let f = self.signature(f);
                self.add_func(f);
            }
            Syntax::Let(l) => for name in l.names.iter().copied().filter(|n| *n != "_") {
                if has_func(name) || has_global(name) {
                    self.report(loc, format!("`{name}` is declared twice"));
                } else {
                    let g = Ref::new(Global { name, is_pub: l.is_pub.get(), ty: Later::new(), loc, order: Cell::new(usize::MAX) });
                    self.mark(loc, name, Thing::Global(g, m));
                    m.globals.borrow_mut().insert(name, g);
                }
            },
            Syntax::Registry(name, ann, across) => {
                if self.registry(name).is_some() && !m.is_talk() {
                    self.report(loc, format!("the registry `{name}` is declared twice"));
                    return;
                }
                let holds = ann.as_ref().and_then(|t| self.actor(t).ok().flatten());
                match ann {
                    None => { self.report(loc, format!("the registry `{name}` needs a type: the actor it holds")); }
                    Some(t) if holds.is_none() => { self.report(loc, format!("a registry holds actors, and `{}` is not one", t.name)); }
                    _ => {}
                }
                let r = Ref::new(Registry { module: m, name, holds, across: *across, loc, index: self.registries.len() });
                self.mark(loc, name, Thing::Registry(r));
                if let (Some(a), Some(t)) = (holds, ann) { self.mark(t.loc, a.name, Thing::Actor(a)) }
                self.registries.push(r);
            }
            Syntax::Server(s) => if let Some(a) = self.own_actor(s.name, n) { self.messages(a, s) },
            Syntax::Protocol(p) => if let Some(a) = self.own_actor(p.name, n) { self.promised(a, p) },
            Syntax::Supervisor(s) => if let Some(a) = self.own_actor(s.name, n) {
                a.params.set(self.params(s.name, loc, &s.params, &[], false));
            },
            _ => { self.report(loc, "only declarations and constants stand outside functions. Statements go in `main`"); }
        }
    }

    fn add_func(&mut self, f: Func) {
        let (m, f) = (self.m, Ref::new(f));
        self.mark_versions(f.node.unwrap(), Thing::Func(f));
        if m.funcs.borrow().get(f.name).is_some_and(|all| all.iter().any(|o| o.params.len() == f.params.len())) {
            self.report(f.loc, format!("`{}` is defined twice", f.name));
            return;
        }
        if m.globals.borrow().contains_key(f.name) { self.report(f.loc, format!("`{}` is declared twice", f.name)); }
        m.funcs.borrow_mut().entry(f.name).or_default().push(f);
        m.all_funcs.borrow_mut().push(f);
    }

    fn registry(&self, name: &str) -> Option<Ref<Registry>> {
        self.own_registries().find(|r| r.name == name)
    }

    /// Those of this project or this package. Whoever uses a package does not have to know what it names inside.
    fn own_registries(&self) -> impl Iterator<Item = Ref<Registry>> + '_ {
        let package = module::package_of(self.m.file);
        // The last one first, as `eciton repl` can have several with a name.
        self.registries.iter().rev().copied().filter(move |r| module::package_of(r.module.file) == package)
    }

    fn messages(&mut self, a: Ref<Actor>, s: &'static syntax::Server) {
        a.params.set(self.params(s.name, a.loc, &s.params, &[], false));
        let mut state: Vec<Ref<State>> = vec![];
        for v in &s.state {
            let ty = match &v.ann {
                Some(ann) => self.type_of(ann, &[], v.loc),
                None => self.report(v.loc, format!("`{}` needs a type", v.name)).ty,
            };
            if state.iter().any(|o| o.name == v.name) || a.params.all().iter().any(|o| o.name == v.name) {
                self.report(v.loc, format!("`{}` is declared twice", v.name));
            }
            let s = Ref::new(State { loc: v.loc, name: v.name, ty, first: Later::new() });
            self.mark(v.loc, v.name, Thing::State(s));
            state.push(s);
        }
        a.state.set(state);
        let mut handlers: Vec<Ref<Handler>> = vec![];
        for h in &s.handlers {
            let is_down = h.f.name == "Down";
            let is_start = h.f.name == "Start";
            // The actors of the library keep to themselves how they work inside.
            let is_news = is_down || is_start || self.m.is_library && ["Ready", "Look", "Begin", "Finish", "Leave", "Drain", "Shutdown"].contains(&h.f.name);
            let func = if is_down {
                if h.f.ret.is_some() || h.f.params.len() != 2 || h.f.params.iter().any(|p| p.ann.is_some()) {
                    self.report(h.f.loc, "news about an actor arrive as `on Down(who, reason)`, without types");
                    continue;
                }
                let types = [basic(Head::Address(None)), basic(Head::Text)];
                let has_versions = matches!(h.f.body[..], [syntax::Node { kind: Syntax::Versions(..), .. }]);
                let params = h.f.params.iter().zip(types).map(|(p, t)| {
                    let v = new_var(p.name, t, p.loc.unwrap_or(h.f.loc), true);
                    if !has_versions { self.mark(v.loc, p.name, Thing::Var(v)) }
                    v
                }).collect();
                Func { params, node: Some(&h.f), ..new_func("Down", self.m, h.f.loc) }
            } else {
                if h.f.name == "Shutdown" && !h.f.params.is_empty() {
                    self.report(h.f.loc, "`on Shutdown` takes nothing, as Eciton sends it when the program is asked to end");
                }
                if is_start && (!h.f.params.is_empty() || h.f.ret.is_some()) {
                    self.report(h.f.loc, "`on Start` takes nothing and replies nothing, as nobody sends it: it runs once when the actor starts. Give it another name if it is a message");
                    continue;
                }
                self.signature(&h.f)
            };
            if let Some((name, loc)) = h.f.from {
                if is_news || h.f.name == "Shutdown" { self.report(loc, format!("nobody waits for a reply to {}", h.f.name)); }
                if !h.f.type_params.is_empty() { self.report(loc, format!("{} leaves types open, so its actor cannot keep who waits: a state has one type", h.f.name)); }
                if func.params.iter().any(|p| p.name == name) { self.report(loc, format!("`{name}` is a value of the message already")); }
            }
            if handlers.iter().any(|o| o.func.is_same_message(&func)) {
                self.report(h.f.loc, format!("{} handles {} twice", a.name, func.name));
                continue;
            }
            let handler = Ref::new(Handler { func: Ref::new(func), is_news });
            self.mark_versions(&h.f, Thing::Handler(handler));
            handlers.push(handler);
        }
        a.handlers.set(handlers);
    }

    fn promised(&mut self, a: Ref<Actor>, p: &'static syntax::Protocol) {
        let mut messages: Vec<Ref<Handler>> = vec![];
        for h in &p.messages {
            if h.f.name == "Down" {
                self.report(h.f.loc, "Down comes from `monitor`, so no protocol lists it");
                continue;
            }
            if h.f.name == "Start" {
                self.report(h.f.loc, "Start runs by itself when an actor starts, and nobody sends it. So no protocol lists it");
                continue;
            }
            if messages.iter().any(|o| o.func.name == h.f.name && o.func.params.len() == h.f.params.len()) {
                self.report(h.f.loc, format!("{} lists {} twice", a.name, h.f.name));
                continue;
            }
            let handler = Ref::new(Handler { func: Ref::new(self.signature(&h.f)), is_news: false });
            self.mark(h.f.loc, h.f.name, Thing::Handler(handler));
            messages.push(handler);
        }
        a.params.set(vec![]);
        a.state.set(vec![]);
        a.handlers.set(messages);
    }

    fn check_registries(&mut self) {
        for r in self.registries.clone() {
            // Whoever sends to it may be on another node.
            for h in r.holds.filter(|_| r.across).iter().flat_map(|a| a.handlers.all()) {
                let types = h.func.params.iter().map(|p| p.ty).chain([h.func.ret]);
                let Some(t) = types.into_iter().find_map(|t| builtins::stays_here(t, &mut vec![])) else { continue };
                self.m = r.holds.unwrap().module;
                self.report(h.func.loc, format!("{} is in `{}`, which is `across nodes`, and {t} cannot leave its node", r.holds.unwrap().name, r.name));
            }
            for m in self.modules.clone().into_iter().filter(|m| !m.is_library && module::package_of(m.file) == module::package_of(r.module.file)) {
                let func = m.funcs.borrow().get(r.name).map(|all| ("function", all[0].loc.line));
                let Some((what, line)) = func.or_else(|| m.globals.borrow().get(r.name).map(|g| ("constant", g.loc.line))) else { continue };
                self.m = r.module;
                self.report(r.loc, format!("`{}` is a registry, and also a {what} in {}:{line}. One of them needs another name", r.name, m.file));
            }
        }
    }

    // ---- types that are written down

    /// Finds something in this module or one that it imports: what it is, and whether it
    /// is public. The error says that something was reported.
    fn reach<T>(&mut self, what: &str, find: impl Fn(Ref<Module>) -> Option<(T, bool)>, loc: Loc) -> Result<Option<T>, Expr> {
        if let Some((x, _)) = find(self.m) { return Ok(Some(x)) }
        let mut found = None;
        let mut homes = vec![];
        let mut hidden: Option<(Str, bool)> = None;
        for m in self.modules.clone() {
            let Some((x, is_pub)) = find(m).filter(|_| !m.is_library) else { continue };
            let is_imported = self.m.imports.borrow().get(m.name) == Some(&m);
            if is_imported && is_pub {
                homes.push(format!("`{}.{what}`", m.name));
                found = Some(x);
            } else if is_imported || hidden.is_none() {
                hidden = Some((m.name, is_imported));
            }
        }
        // The library has some names twice too. Of those only what is imported counts.
        if found.is_none() && !self.m.is_library && !matches!(hidden, Some((_, true))) {
            homes = self.modules.iter().filter(|m| m.is_library && self.imports(**m) && find(**m).is_some_and(|x| x.1)).map(|m| format!("`{}.{what}`", m.name)).collect();
        }
        if homes.len() > 1 {
            homes.sort();
            // A trait always goes by its own name.
            let is_trait = self.modules.iter().any(|m| m.traits.borrow().contains_key(what));
            let way = if is_trait { ", and a trait has no module in front".into() } else { format!(": write {}", homes.join(" or ")) };
            return Err(self.report(loc, format!("more than one module has a `{what}`{way}")));
        }
        // The types of the library come last, so a program can have its own with the same name.
        if found.is_none() && !matches!(hidden, Some((_, true))) {
            let mut library: Vec<_> = self.modules.iter().copied().filter(|m| m.is_library).collect();
            library.sort_by_key(|m| !self.imports(*m));
            let found = library.iter().find_map(|m| find(*m).filter(|l| l.1).map(|l| (*m, l.0)));
            // So can a trait of that name. One in a file that is not imported gives way to a
            // module that is.
            let has_trait = |m: &Ref<Module>| !m.is_library && m.traits.borrow().contains_key(what);
            let is_near = |m: &Ref<Module>| *m == self.m || self.imports(*m);
            let is_trait = |of: Ref<Module>| self.modules.iter().any(|m| has_trait(m) && (is_near(m) || !self.imports(of)));
            if let Some((m, x)) = found.filter(|(m, _)| !is_trait(*m)) {
                self.uses(m, syntax::keep(what.into()), loc);
                return Ok(Some(x));
            }
        }
        match hidden {
            Some((name, true)) if found.is_none() => Err(self.report(loc, format!("`{what}` is private to module `{name}`"))),
            Some((name, false)) if found.is_none() => Err(self.report(loc, format!("`{what}` belongs to module `{name}` and is not imported here"))),
            _ => Ok(found),
        }
    }

    /// `users.`, in front of a type or a pattern.
    pub fn module_called(&mut self, name: Str, loc: Loc) -> Result<Ref<Module>, Expr> {
        let found = self.m.imports.borrow().get(name).copied().or_else(|| self.library(name));
        let Some(m) = found else { return Err(self.report(loc, format!("there is no module `{name}` here"))) };
        self.uses(m, name, loc);
        self.mark(loc, name, Thing::Module(m));
        Ok(m)
    }

    /// The actor that is written as a type. The error says that something was reported.
    fn actor(&mut self, t: &syntax::Type) -> Result<Option<Ref<Actor>>, Expr> {
        let find = |m: Ref<Module>| m.actors.borrow().get(t.name).map(|a| (*a, a.is_pub));
        match t.module {
            None => self.reach(t.name, find, t.loc),
            Some((m, at)) => {
                let m = self.module_called(m, at)?;
                self.inside(m, t.name, find, t.loc)
            }
        }
    }

    /// The same as `reach` for something with its module in front.
    fn inside<T>(&mut self, m: Ref<Module>, what: &str, find: impl Fn(Ref<Module>) -> Option<(T, bool)>, loc: Loc) -> Result<Option<T>, Expr> {
        match find(m) {
            Some((_, false)) => Err(self.report(loc, format!("`{what}` is private to module `{}`", m.name))),
            found => Ok(found.map(|f| f.0)),
        }
    }

    fn type_of(&mut self, t: &syntax::Type, params: &[Ref<TypeParam>], loc: Loc) -> Ty {
        let m = match t.module {
            None => None,
            Some((name, at)) => match self.module_called(name, at) {
                Ok(m) => Some(m),
                Err(e) => return e.ty,
            },
        };
        self.type_in(m, t, params, loc)
    }

    pub fn type_in(&mut self, m: Option<Ref<Module>>, t: &syntax::Type, params: &[Ref<TypeParam>], loc: Loc) -> Ty {
        let name = t.name;
        if let Some(m) = m {
            if is_here(name) { self.offer_module(m, true) }
            let args: Vec<Ty> = t.args.iter().map(|a| self.type_of(a, params, loc)).collect();
            return match self.inside(m, name, type_named(name), t.loc) {
                Ok(Some(found)) => self.declared_type(found, name, args, t.loc),
                Ok(None) if m.actors.borrow().contains_key(name) => self.report(t.loc, format!("`{0}.{name}` is an actor. What leads to it is an Address[{0}.{name}]", m.name)).ty,
                Ok(None) => self.missing(m, name, t.loc).ty,
                Err(e) => e.ty,
            };
        }
        if is_here(name) { self.offer_types(params) }
        if name == "Tuple" && t.args.len() == 1 { return self.type_of(&t.args[0], params, loc) }
        if name == "Address" && !t.args.is_empty() {
            if is_here(t.args[0].name) && t.args[0].module.is_none() { self.offer_actors() }
            let actor = if t.args.len() == 1 { self.actor(&t.args[0]) } else { Ok(None) };
            return match actor {
                Ok(Some(a)) => {
                    self.mark(t.loc, name, Thing::BuiltinType(name));
                    self.mark(t.args[0].loc, a.name, Thing::Actor(a));
                    basic(Head::Address(Some(a)))
                }
                Ok(None) => self.report(loc, "an Address leads to an actor, as in Address[Counter]").ty,
                Err(e) => e.ty,
            };
        }
        if let Some(p) = params.iter().find(|p| p.name == name) {
            if !t.args.is_empty() { self.report(loc, format!("`{name}` takes no types")); }
            return basic(Head::Param(*p));
        }
        let args: Vec<Ty> = t.args.iter().map(|a| self.type_of(a, params, loc)).collect();
        let (head, takes) = match name {
            "Tuple" => (Head::Tuple, args.len()),
            "Function" => (Head::Function, args.len()),
            "Address" => {
                self.mark(t.loc, name, Thing::BuiltinType(name));
                (Head::Address(None), 0)
            }
            _ => match built_in(name) {
                Some(found) => {
                    self.mark(t.loc, name, Thing::BuiltinType(name));
                    found
                }
                None => {
                    match self.reach(name, type_named(name), loc) {
                        Ok(Some(found)) => return self.declared_type(found, name, args, t.loc),
                        Err(e) => return e.ty,
                        Ok(None) if self.m.actors.borrow().contains_key(name) => {
                            let what = if self.m.actors.borrow()[name].is_protocol() { "a protocol" } else { "an actor" };
                            return self.report(loc, format!("`{name}` is {what}. What leads to it is an Address[{name}]")).ty;
                        }
                        Ok(None) => {
                            let message = match self.find_trait(name, loc) {
                                Ok(Some(_)) => format!("`{name}` is a trait, and not a type of a value. Take any type that has it: T: {name}"),
                                Ok(None) if name == "Unit" => "Eciton calls it `Void`".into(),
                                Ok(None) if name == "Any" => "there is no type called `Any`. A function for every type has a parameter for it, as in `fn first[T](list: List[T]) Option[T]`".into(),
                                Ok(None) => {
                                    let known: Vec<Str> = self.m.types.borrow().keys().copied().collect();
                                    let hint = syntax::foreign_type(name).map(|t| format!(": write `{t}`"));
                                    format!("there is no type called `{name}`{}", hint.unwrap_or_else(|| builtins::did_you_mean(name, "", known.into_iter())))
                                }
                                Err(e) => return e.ty,
                            };
                            return self.report(loc, message).ty;
                        }
                    }
                }
            },
        };
        self.applied(head, name, args, takes, loc)
    }

    fn declared_type(&mut self, found: Result<Ref<TypeDef>, Ref<Alias>>, name: Str, args: Vec<Ty>, loc: Loc) -> Ty {
        match found {
            Ok(def) => {
                self.mark(loc, name, Thing::Type(def));
                self.applied(Head::Def(def), name, args, def.params.len(), loc)
            }
            Err(alias) => {
                self.mark(loc, name, Thing::Alias(alias));
                self.expand(alias, &args, loc)
            }
        }
    }

    fn applied(&mut self, head: Head, name: Str, args: Vec<Ty>, takes: usize, loc: Loc) -> Ty {
        if args.len() == takes { return of(head, args) }
        self.report(loc, if takes == 0 {
            format!("`{name}` takes no types")
        } else {
            format!("`{name}` takes {}, not {}", counted(takes, "type"), args.len())
        }).ty
    }

    fn expand(&mut self, a: Ref<Alias>, args: &[Ty], loc: Loc) -> Ty {
        let name = a.node.name;
        let takes = a.node.params.len();
        if a.busy.get() { return self.report(a.loc, format!("`{name}` stands for itself")).ty }
        if args.len() != takes { return self.report(loc, format!("`{name}` takes {}, not {}", counted(takes, "type"), args.len())).ty }
        a.busy.set(true);
        let here = std::mem::replace(&mut self.m, a.module);
        let params: Vec<_> = a.node.params.iter().map(|p| Ref::new(TypeParam { name: p.name, bounds: vec![] })).collect();
        let t = self.type_of(&a.node.to, &params, a.loc).fill(&params, args);
        self.m = here;
        a.busy.set(false);
        t
    }

    // ---- constants

    fn defaults(&mut self, n: N) {
        let Syntax::Type(d) = &n.kind else { return };
        let Some(def) = self.own_type(d, n.loc) else { return };
        for f in def.shapes.all().iter().flat_map(|s| &s.fields) {
            let Some(node) = f.node else { continue };
            let around = self.enter(def.defaults);
            f.default.set(self.fitting(node, f.ty, &quoted(f.name)));
            self.leave(around);
        }
    }

    fn constant(&mut self, l: &'static syntax::Let, loc: Loc) {
        let uses = Ref::new(new_func("a constant", self.m, loc));
        let around = self.enter(uses);
        let made = self.let_be(l, loc);
        let mut globals = vec![];
        for (name, v) in &self.b.scopes[0] {
            v.used.set(true);
            let Some(g) = self.m.globals.borrow().get(name).copied().filter(|g| g.loc == loc) else { continue };
            g.ty.set(v.ty);
            g.order.set(self.before + self.constants.len());
            globals.push((g, *v));
        }
        globals.sort_by_key(|(g, _)| g.name);
        self.leave(around);
        self.constants.push(Constant { module: self.m, made, globals, uses });
    }

    /// Finds constants that need another one before it has its value.
    fn order_of_constants(&mut self) {
        let mut problems = vec![];
        for (i, k) in self.constants.iter().enumerate().map(|(i, k)| (self.before + i, k)) {
            let mut seen = std::collections::HashSet::from([k.uses]);
            let mut left = vec![k.uses];
            while let Some(f) = left.pop() {
                for g in f.reads.borrow().iter().filter(|g| g.order.get() >= i && f != k.uses) {
                    problems.push((k.module, k.uses.loc, format!("this needs `{}`, which gets its value later (used in `{}`)", g.name, f.name)));
                }
                let calls = f.calls.borrow();
                // A function of a trait can be that of any impl.
                let behind = calls.iter().filter_map(|g| g.of).flat_map(|(t, i)| t.impls.borrow().iter().filter_map(|m| m.funcs.all().get(i).copied()).collect::<Vec<_>>());
                // `validations` finds the rules of a type by itself.
                let rules = calls.iter().filter(|g| g.in_rust == Some("validations_steps")).flat_map(|g| g.module.traits.borrow()["Rules"].impls.borrow().iter().flat_map(|m| m.funcs.all().to_vec()).collect::<Vec<_>>());
                left.extend(calls.iter().copied().chain(behind).chain(rules).filter(|g| seen.insert(*g)));
            }
        }
        for (m, loc, message) in problems {
            self.m = m;
            self.report(loc, message);
        }
    }

    // ---- actors and supervisors

    fn server(&mut self, a: Ref<Actor>, s: &'static syntax::Server) {
        for (v, state) in s.state.iter().zip(a.state.all()) {
            let around = self.enter(Ref::new(new_func(a.name, self.m, v.loc)));
            self.b.actor = Some(a);
            state.first.set(self.fitting(v.value, state.ty, &quoted(v.name)));
            self.leave(around);
        }
        for h in a.handlers.all() { self.function(h.func, Some(a), &h.func.node.unwrap().body) }
    }

    fn supervisor(&mut self, a: Ref<Actor>, s: &'static syntax::Supervisor) {
        let around = self.enter(Ref::new(new_func(a.name, self.m, a.loc)));
        self.b.around = Some(a);
        let children = s.children.iter().filter_map(|c| {
            let start = self.start(c.loc, c.value, c.address).ok()?;
            Some(Child { loc: c.loc, start, restart: c.restart })
        }).collect();
        self.leave(around);
        a.sup.set(Super { strategy: s.strategy, limit: s.limit, children });
    }
}

/// Finds newtypes that are made of nothing but themselves.
fn is_unending(def: Ref<TypeDef>) -> bool {
    let mut seen = vec![];
    let mut at = Some(def);
    while let Some(d) = at.filter(|d| d.is_new()) {
        if seen.contains(&d) { return true }
        seen.push(d);
        at = d.shapes.all().first().and_then(|s| s.fields[0].ty.def());
    }
    false
}

fn has_built_in(name: &str) -> bool {
    built_in(name).is_some() || matches!(name, "Some" | "None" | "Ok" | "Err" | "Down")
}
