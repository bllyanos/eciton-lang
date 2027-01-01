use super::texts;
use super::tree::{Module, Texts};
use super::types::Ref;
use super::{builtins::LIBRARY, Project};
use crate::syntax::{self, keep, Kind, Loc, Str};
use crate::watch::Look;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// A mistake or a warning, with the file it is in: its path from the project root.
#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    pub file: Str,
    pub error: syntax::Error,
}

/// Finds and reads files. Modules end up in the order they depend on each other.
pub struct Loader<'a> {
    project: &'a Project,
    modules: HashMap<String, Ref<Module>>,
    path: Vec<String>,
    pub library: Vec<Ref<Module>>,
    pub order: Vec<Ref<Module>>,
    /// Mistakes that an editor looks past, and the names of what they leave out.
    pub broken: Vec<Problem>,
    pub lost: Vec<Str>,
}

fn fail<T>(file: Str, loc: Loc, message: String) -> Result<T, Problem> {
    Err(Problem { file, error: syntax::Error { loc, message } })
}

fn last_part(base: &str) -> &str {
    base.rsplit('/').next().unwrap()
}

fn read(base: &str, code: Str) -> Result<Module, Problem> {
    made(base, keep(format!("{base}.etn")), code, false)
}

/// Reads the library before anybody needs it.
pub fn warm_up() { library(); }

/// The modules that come with Eciton. They have no file, so a crash in there belongs to
/// whoever called. The bodies of their functions are missing until `read_whole`, as most programs need few of them.
pub fn library() -> Vec<Ref<Module>> {
    // Whoever looks at many programs reads it only once.
    thread_local!(static READ: Vec<&'static syntax::Program> = LIBRARY.iter().map(|(_, code)| read_library(keep(without_bodies(code)))).collect());
    READ.with(|all| LIBRARY.iter().zip(all).map(|((name, code), program)| Ref::new(new(name, "", code, program, true))).collect())
}

fn read_library(code: Str) -> &'static syntax::Program {
    Box::leak(Box::new(syntax::parse(code).expect("a module of the library")))
}

/// Puts the bodies into the functions of these modules, if they are from the library.
pub fn read_whole(modules: &[Ref<Module>]) {
    thread_local!(static READ: RefCell<HashMap<Str, &'static syntax::Program>> = Default::default());
    for m in modules.iter().filter(|m| m.is_library && m.file.is_empty() && !m.is_trait) {
        m.program.set(READ.with(|all| *all.borrow_mut().entry(m.name).or_insert_with(|| read_library(m.code))));
    }
}

/// The same lines, but those inside of functions are empty. The library is formatted, so a function ends with the first
/// `end` at the start of a line.
pub fn without_bodies(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut is_inside = false;
    for line in code.split_inclusive('\n') {
        if is_inside && line.trim_end() == "end" { is_inside = false }
        out.push_str(if is_inside { "\n" } else { line });
        if line.starts_with("fn ") || line.starts_with("pub fn ") { is_inside = line.trim_end().ends_with(" do") }
    }
    out
}

/// The modules that a program can come to. The library is large, and most programs need little of it, so nobody looks
/// into the functions of the others. One module too many does no harm.
pub fn within_reach(all: &[Ref<Module>]) -> Vec<Ref<Module>> {
    let (library, mut found): (Vec<_>, Vec<_>) = all.iter().copied().partition(|m| m.is_library && m.file.is_empty());
    // Written with a type, and not with its name.
    found.extend(library.iter().filter(|m| m.name == "reflection"));
    let homes = homes(&library);
    let mut next = 0;
    while let Some(m) = found.get(next).copied() {
        next += 1;
        for m in mentioned(m, &library, &homes) { if !found.contains(&m) { found.push(m) } }
    }
    found
}

/// Whether others can use it without its module in front, and its name.
fn type_in(n: syntax::N) -> Option<(bool, Str)> {
    Some(match &n.kind {
        Kind::Type(t) => (t.is_pub, t.name),
        Kind::Alias(a) => (a.is_pub, a.name),
        Kind::Server(s) => (s.is_pub, s.name),
        Kind::Supervisor(s) => (s.is_pub, s.name),
        Kind::Protocol(p) => (p.is_pub, p.name),
        Kind::Trait(t) => (t.is_pub, t.name),
        _ => return None,
    })
}

/// The modules that have a type or an actor with this name.
type Homes = HashMap<Str, Vec<Ref<Module>>>;

pub fn homes(library: &[Ref<Module>]) -> Homes {
    let mut homes = Homes::new();
    for m in library {
        for n in &m.get().program.get().body {
            if let Some((true, name)) = type_in(n) { homes.entry(name).or_default().push(*m) }
        }
    }
    homes
}

/// The modules of the library that stand in the code of this one: `lists.map`, `import lists`, or one of their types.
pub fn mentioned(m: Ref<Module>, library: &[Ref<Module>], homes: &Homes) -> Vec<Ref<Module>> {
    // A type of its own hides that of another. In a program that is not certain, as it can have mistakes.
    let own: Vec<Str> = if m.is_library { m.program.get().body.iter().filter_map(|n| type_in(n)).map(|t| t.1).collect() } else { vec![] };
    let mut found = vec![];
    for line in m.texts.as_ref().map_or(m.code, |t| t.source).lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let is_import = line.starts_with("import ");
        let mut rest = line;
        while let Some(start) = rest.find(|c: char| c.is_alphanumeric() || c == '_') {
            let from = &rest[start..];
            let end = from.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(from.len());
            let word = &from[..end];
            rest = &from[end..];
            // `html"..."` needs its module too, and a dot can stand in the next line.
            let after = rest.trim_start();
            if is_import || after.is_empty() || after.starts_with(['.', '"', '#']) { found.extend(library.iter().filter(|l| l.name == word)) }
            if !own.contains(&word) { found.extend(homes.get(word).into_iter().flatten()) }
        }
    }
    found
}

/// Marks a folder with a copy of the library, which editors show.
const IS_LIBRARY: &str = ".eciton-library";

/// A file with a module of the library, for somebody who wants to read it: the one that this
/// Eciton was built from, or else a copy of what is in here.
pub fn library_file(name: &str) -> Option<PathBuf> {
    let code = LIBRARY.iter().find(|l| l.0 == name)?.1;
    let is_same = |file: &Path| std::fs::read_to_string(file).is_ok_and(|text| text == code);
    let file = format!("src/library/{name}.etn");
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join(&file);
    if is_same(&own) { return Some(own) }
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    // Another Eciton has its own copy, so none changes under an editor.
    let mut hash = std::hash::DefaultHasher::new();
    LIBRARY.hash(&mut hash);
    let root = cache.join(format!("eciton/library-{:016x}", hash.finish()));
    let copy = root.join(&file);
    if is_same(&copy) { return Some(copy) }
    std::fs::create_dir_all(copy.parent()?).ok()?;
    std::fs::write(root.join(IS_LIBRARY), "").ok()?;
    let part = copy.with_extension(format!("part{}", std::process::id()));
    std::fs::write(&part, code).ok()?;
    let mut rights = std::fs::metadata(&part).ok()?.permissions();
    rights.set_readonly(true); // changes would do nothing
    std::fs::set_permissions(&part, rights).ok()?;
    std::fs::rename(part, &copy).ok()?;
    Some(copy)
}

/// Reads a module of the library from its file instead, if the project is Eciton itself and
/// starts there. Then somebody works on it.
pub fn own_library(project: &Project, library: &mut [Ref<Module>]) -> Result<bool, Problem> {
    let Some(file) = &project.main else { return Ok(false) };
    let name = file.strip_prefix("src/library/").and_then(|f| f.strip_suffix(".etn"));
    let Some(m) = library.iter_mut().find(|m| Some(m.name) == name) else { return Ok(false) };
    if !project.root.join("src/rt/library.rs").is_file() && !project.root.join(IS_LIBRARY).is_file() { return Ok(false) }
    let file = keep(file.clone());
    let code = match project.open.get(file) {
        Some(text) => text.clone(),
        None => std::fs::read_to_string(project.root.join(file)).or_else(|e| fail(file, Loc::default(), format!("cannot read {file}: {e}")))?,
    };
    *m = Ref::new(made(m.name, file, keep(code), true)?);
    Ok(true)
}

/// A file without anything in it.
pub fn nothing() -> &'static syntax::Program {
    thread_local!(static NOTHING: &'static syntax::Program = Box::leak(Box::new(syntax::Program { body: vec![] })));
    NOTHING.with(|n| *n)
}

/// What stands before the dot when a function of a trait is called.
pub fn of_trait(name: Str, home: Ref<Module>) -> Module {
    Module { is_trait: true, code: home.code, ..new(name, home.file, "", nothing(), home.is_library) }
}

fn made(base: &str, file: Str, code: Str, is_library: bool) -> Result<Module, Problem> {
    let program = syntax::parse(code).map_err(|error| Problem { file, error })?;
    Ok(new(keep(last_part(base).into()), file, code, Box::leak(Box::new(program)), is_library))
}

pub fn new(name: Str, file: Str, code: Str, program: &'static syntax::Program, is_library: bool) -> Module {
    Module {
        name, file, code, program: Cell::new(program), is_library, is_test: Cell::new(false), imports: Default::default(), funcs: Default::default(),
        all_funcs: Default::default(), types: Default::default(), aliases: Default::default(), shapes: Default::default(), annotations: Default::default(),
        actors: Default::default(), all_actors: Default::default(), globals: Default::default(), traits: Default::default(), impls: Default::default(), is_trait: false, texts: None,
    }
}

/// A module that the compiler wrote, and what it is made of.
pub fn made_from(name: Str, file: Str, code: Str, program: &'static syntax::Program, source: Str, files: Vec<(Str, Str)>) -> Module {
    Module { texts: Some(Texts { source, files }), ..new(name, file, code, program, false) }
}

/// The folder of the package that a file belongs to. Empty for the project itself.
pub fn package_of(base: &str) -> String {
    let parts: Vec<&str> = base.split('/').collect();
    let deep = (0..).step_by(2).take_while(|i| parts.len() > i + 2 && parts[*i] == "packages").count();
    parts[..deep * 2].join("/")
}

impl<'a> Loader<'a> {
    pub fn new(project: &'a Project, library: Vec<Ref<Module>>) -> Self {
        Loader { project, modules: HashMap::new(), path: vec![], library, order: vec![], broken: vec![], lost: vec![] }
    }

    pub fn load(&mut self, base: &str, from: Str, loc: Loc) -> Result<Ref<Module>, Problem> {
        if let Some(i) = self.path.iter().position(|b| b == base) {
            let names: Vec<&str> = self.path[i..].iter().map(String::as_str).chain([base]).map(last_part).collect();
            return fail(from, loc, format!("import cycle: {}. Modules cannot import each other", names.join(" -> ")));
        }
        if let Some(m) = self.modules.get(base) { return Ok(*m) }
        let path = format!("{base}.etn");
        let bytes = match self.project.open.get(&path) {
            Some(text) => Ok(text.clone().into_bytes()),
            None => {
                let there = self.project.place(&path);
                self.project.sees(&there, Look::File);
                std::fs::read(there)
            }
        };
        let code = match bytes {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(code) => keep(code),
                Err(e) => {
                    let good = String::from_utf8_lossy(&e.as_bytes()[..e.utf8_error().valid_up_to()]).into_owned();
                    let loc = Loc { line: good.matches('\n').count() as u32 + 1, col: good.rsplit('\n').next().unwrap().encode_utf16().count() as u32 + 1 };
                    return fail(keep(format!("{base}.etn")), loc, "this file is no UTF-8 text".into());
                }
            },
            Err(e) => return fail(from, loc, format!("cannot read {base}.etn: {e}")),
        };
        let m = match read(base, code) {
            Err(problem) if self.project.is_mended => {
                let Some(b) = syntax::recover(code) else { return Err(problem) };
                self.broken.extend(b.errors.into_iter().map(|error| Problem { file: problem.file, error }));
                self.lost.extend(b.lost);
                new(keep(last_part(base).into()), problem.file, code, Box::leak(Box::new(b.program)), false)
            }
            other => other?,
        };
        let m = Ref::new(m);
        self.path.push(base.into());
        for n in &m.program.get().body {
            let Kind::Import(name) = n.kind else { continue };
            let other = match self.imported(name, base, m.file, n.loc) {
                // Somebody still writes this line, and the rest has nothing to do with it.
                Err(problem) if self.project.is_mended => {
                    self.broken.push(problem);
                    self.lost.push(name.rsplit('.').next().unwrap());
                    continue;
                }
                other => other?,
            };
            if m.imports.borrow_mut().insert(other.name, other).is_some_and(|o| o != other) {
                return fail(m.file, n.loc, format!("two imports are called `{}`", other.name));
            }
        }
        self.path.pop();
        self.modules.insert(base.into(), m);
        self.order.push(m);
        Ok(m)
    }

    /// What an import stands for, in a file with this name.
    pub fn imported(&mut self, name: Str, base: &str, file: Str, loc: Loc) -> Result<Ref<Module>, Problem> {
        if let Some(l) = self.library.iter().find(|l| l.name == name) { return Ok(*l) }
        if name == texts::NAME {
            let home = package_of(base);
            if texts::there(self.project, &home) { return self.texts(&home) }
        }
        let target = self.find(name, base, file, loc)?;
        let other = self.load(&target, file, loc)?;
        if LIBRARY.iter().any(|l| l.0 == other.name) { return fail(file, loc, format!("`{}` is a module of Eciton itself, so this file needs another name", other.name)) }
        Ok(other)
    }

    /// The texts of the project or a package, which are not in a file of Eciton.
    fn texts(&mut self, home: &str) -> Result<Ref<Module>, Problem> {
        // No file is called like that.
        let base = format!("{home}/{}/", texts::FOLDER);
        if let Some(m) = self.modules.get(&base) { return Ok(*m) }
        let m = Ref::new(texts::module(self.project, home)?);
        let locales = *self.library.iter().find(|l| l.name == texts::FOLDER).unwrap();
        m.imports.borrow_mut().insert(locales.name, locales);
        self.modules.insert(base, m);
        self.order.push(m);
        Ok(m)
    }

    /// Forgets what came after so many modules.
    pub fn back_to(&mut self, count: usize) {
        for m in self.order.drain(count..) { self.modules.retain(|_, o| *o != m) }
        self.path.clear();
    }

    fn exists(&self, path: &str) -> bool {
        // A folder is there if a file in it is.
        let is_open = |file: &String| file.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        self.project.open.keys().any(is_open) || self.project.place(path).exists()
    }

    /// Where the modules of a package are: in its `src`, like those of a project, or right in there.
    fn code_in(&self, package: &str) -> String {
        let src = format!("{package}/src");
        if self.exists(&src) { src } else { package.into() }
    }

    /// The package a file belongs to, and where its modules are.
    fn owner(&self, base: &str) -> (String, String) {
        let package = package_of(base);
        if !package.is_empty() { return (self.code_in(&package), last_part(&package).into()) }
        let in_src = self.project.main.as_ref().is_some_and(|m| m.starts_with("src/")) || base.starts_with("tests/") || self.exists("src");
        (if in_src { "src" } else { "" }.into(), self.project.name.clone())
    }

    /// What a file has to import to get a module with this name, if there is one.
    pub fn import_for(&self, file: &str, name: &str) -> Option<String> {
        if name == texts::NAME && texts::there(self.project, &package_of(file)) { return Some(name.into()) }
        let (dir, own) = self.owner(file.trim_end_matches(".etn"));
        let near = if dir.is_empty() { format!("{name}.etn") } else { format!("{dir}/{name}.etn") };
        if near != file && self.exists(&near) { return Some(format!("{own}.{name}")) }
        let dir = self.package(file, name)?;
        self.exists(&format!("{}/{name}.etn", self.code_in(&dir))).then(|| name.into())
    }

    /// Finds a package that a file can import: beside its own, or further out.
    fn package(&self, file: &str, name: &str) -> Option<String> {
        let own = package_of(file);
        let mut at = own.as_str();
        loop {
            let dir = if at.is_empty() { format!("packages/{name}") } else { format!("{at}/packages/{name}") };
            if self.exists(&dir) { return Some(dir) }
            if at.is_empty() { return None }
            at = at.rsplit_once("packages/")?.0.trim_end_matches('/');
        }
    }

    /// Turns `hello.users` into src/users, and `greetings` into packages/greetings/greetings.
    fn find(&self, name: Str, from: &str, file: Str, loc: Loc) -> Result<String, Problem> {
        let (dir, own) = self.owner(from);
        if name.starts_with(['.', '/']) {
            let end = last_part(name.trim_end_matches('/'));
            return fail(file, loc, format!("`{name}` is a path, but imports start at the project root: write `{own}.{end}`"));
        }
        let path = name.replace('.', "/");
        if path.split('/').any(str::is_empty) || path.contains(['\\', '\0']) { return fail(file, loc, format!("`{name}` is no module")) }
        let inside = |dir: &str, rest: &str| if dir.is_empty() { rest.to_string() } else { format!("{dir}/{rest}") };
        let target = match path.split_once('/') {
            Some((first, rest)) if first == own => inside(&dir, rest),
            None if path == own && self.exists(&inside(&dir, &format!("{path}.etn"))) => inside(&dir, &path),
            _ => {
                let (first, rest) = path.split_once('/').unwrap_or((&path, &path));
                format!("{}/{rest}", self.package(from, first).map_or(format!("packages/{first}"), |p| self.code_in(&p)))
            }
        };
        if self.exists(&format!("{target}.etn")) { return Ok(target) }
        self.project.sees(&self.project.place(&format!("{target}.etn")), Look::File);
        let hint = if name == texts::NAME {
            ". Texts in several languages are in the folder `locales`, with a file for each, like locales/en.yaml".into()
        } else if path.split('/').next() == Some(&own) && self.package(from, &own).is_some() {
            format!(". This project has the same name as the package `{own}`, and so hides it. Give the project another `name` in eciton.toml, and change the imports of its own files")
        } else if !path.contains('/') && self.exists(&inside(&dir, &format!("{path}.etn"))) {
            format!(". Files of this project are imported as `{own}.{path}`")
        } else {
            let first = path.split('/').next().unwrap();
            let why = if self.package(from, first).is_none() { crate::packages::why_missing(&self.project.root, first) } else { None };
            why.map_or(String::new(), |why| format!(". {}{}", why.chars().next().unwrap().to_uppercase(), why.chars().skip(1).collect::<String>()))
        };
        fail(file, loc, format!("cannot find `{name}`. Looked for {}{hint}", self.project.shown(&format!("{target}.etn"))))
    }
}
