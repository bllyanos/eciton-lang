//! Packages from Git. `eciton.toml` says what a project needs, `eciton.lock` which commit of it, and
//! a copy of that goes into `packages/`. The version is the newest that is compatible with what
//! everybody asks for: the first number is the same, or the second if that is 0.
//!
//! A package can also be a folder that somebody works on, for everybody (`path` in `eciton.toml`) or
//! only on this computer (`eciton.local.toml`). It goes before whatever has the same name, is read where
//! it stands, and never gets into `eciton.lock`.
//!
//! Git itself fetches, so everything it can sign in to works. Files are read out of its store
//! (`cat-file`), and never checked out: no hook, no filter and no link of a stranger does anything.

use crate::rt::crypto;
use crate::syntax;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::fmt;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const FILE: &str = "eciton.toml";
const LOCK: &str = "eciton.lock";
/// Folders in place of packages, only on this computer.
const LOCAL: &str = "eciton.local.toml";
/// What those need and `eciton.lock` does not have, as that is for everybody.
const LOCAL_LOCK: &str = "packages/.local.lock";
/// What stands in `packages/` because of Eciton. Everything else in there belongs to somebody else.
const STATE: &str = "packages/.etn";
const DEEPEST: usize = 8;

type Res<T> = Result<T, String>;

// ---- versions

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// `1.4.0`, and also `1.4` and `1`. What stands behind a `-` is not finished, and no version here.
    pub fn read(text: &str) -> Option<Version> {
        let mut parts = [0; 3];
        let all: Vec<&str> = text.split('.').collect();
        if all.len() > 3 { return None }
        for (to, part) in parts.iter_mut().zip(all) {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) { return None }
            *to = part.parse().ok()?;
        }
        Some(Version(parts[0], parts[1], parts[2]))
    }

    /// Versions with the same line can stand in for each other, if they are not older.
    pub fn line(self) -> (u32, u32) { (self.0, if self.0 == 0 { self.1 } else { 0 }) }

    /// Only as much as says which line it is: `0.12`, or `1`.
    pub fn short(self) -> String { if self.0 == 0 { format!("0.{}", self.1) } else { self.0.to_string() } }

    pub fn fits(self, wanted: Version) -> bool { self.line() == wanted.line() && self >= wanted }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}.{}.{}", self.0, self.1, self.2) }
}

// ---- eciton.toml

#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub name: String,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Git(String, Version),
    Folder(String), // as it is written: from the folder of the eciton.toml it stands in
}

impl fmt::Display for Need {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.source {
            Source::Git(git, version) => write!(f, "{} {git} {version}", self.name),
            Source::Folder(path) => write!(f, "{} {path}", self.name),
        }
    }
}

#[derive(Default, Debug, PartialEq)]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<Version>,
    pub eciton: Vec<Version>, // those it is written for, or none if it does not say
    pub needs: Vec<Need>,
    pub calls_c: Vec<String>, // the packages that may call functions of C
    pub scripts: Vec<String>, // those that `eciton build` puts into the program
}

impl Manifest {
    /// Of the project in a folder, if it has one.
    pub fn of(root: &Path) -> Res<Option<Manifest>> {
        text_of(&root.join(FILE), FILE)?.map(|text| Manifest::read(&text)).transpose()
    }

    /// The folders that somebody has in place of packages, only here.
    fn local(root: &Path) -> Res<Manifest> {
        text_of(&root.join(LOCAL), LOCAL)?.map_or(Ok(Manifest::default()), |text| Manifest::read_local(&text))
    }

    fn read_local(text: &str) -> Res<Manifest> {
        let m = Manifest::read_as(text, LOCAL)?;
        if m != (Manifest { needs: m.needs.clone(), ..Manifest::default() }) { return Err(format!("{LOCAL} only has `[dependencies]`. What the project is belongs into {FILE}")) }
        match m.needs.iter().find(|n| matches!(n.source, Source::Git(..))) {
            Some(n) => Err(format!("{LOCAL} only has folders: {} = {{ path = \"../{}\" }}. What comes from Git belongs into {FILE}", n.name, n.name)),
            None => Ok(m),
        }
    }

    pub fn read(text: &str) -> Res<Manifest> { Manifest::read_as(text, FILE) }

    /// Only as much of TOML as this file needs. Sections for other tools are left alone.
    fn read_as(text: &str, file: &str) -> Res<Manifest> {
        let mut m = Manifest::default();
        let mut section = String::new();
        for (i, line) in text.lines().enumerate() {
            let wrong = |why: String| format!("{file}:{}: {why}", i + 1);
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue }
            if let Some(rest) = line.strip_prefix('[') && let Some((name, rest)) = rest.split_once(']') && (rest.trim().is_empty() || rest.trim().starts_with('#')) {
                section = name.trim().into();
                continue;
            }
            if !["package", "dependencies", "build"].contains(&section.as_str()) {
                if section.is_empty() { return Err(wrong("this belongs into a section, like `[package]`".into())) }
                continue;
            }
            let mut rest = line;
            let key = word(&mut rest).filter(|_| eat(&mut rest, '=')).ok_or_else(|| wrong("expected `name = value`".into()))?;
            if section == "package" && key == "calls_c" {
                m.calls_c = names(&mut rest).filter(|_| rest.trim().is_empty() || rest.trim().starts_with('#')).ok_or_else(|| wrong("`calls_c` lists packages on one line, like [\"zlib\"]".into()))?;
                continue;
            }
            if section == "package" && key == "eciton" && rest.trim_start().starts_with('[') {
                let all = names(&mut rest).filter(|all| !all.is_empty() && (rest.trim().is_empty() || rest.trim().starts_with('#'))).ok_or_else(|| wrong("`eciton` is a version, or several on one line, like [\"0.12\", \"0.13\"]".into()))?;
                m.eciton = all.iter().map(|v| Version::read(v).ok_or_else(|| wrong(format!("`{v}` is no version. They look like `0.1.0`")))).collect::<Res<_>>()?;
                if let Some((_, twice)) = m.eciton.iter().enumerate().find(|(i, v)| m.eciton[..*i].iter().any(|o| o.line() == v.line())) { return Err(wrong(format!("there are two versions like {twice} in `eciton`, and the older one is enough"))) }
                continue;
            }
            if section == "build" {
                if key != "scripts" { return Err(wrong(format!("`{key}` means nothing here. `[build]` has `scripts`"))) }
                m.scripts = names(&mut rest).filter(|_| rest.trim().is_empty() || rest.trim().starts_with('#')).ok_or_else(|| wrong("`scripts` lists files of `scripts/` on one line, like [\"migrate\"]".into()))?;
                if let Some((_, twice)) = m.scripts.iter().enumerate().find(|(i, s)| m.scripts[..*i].contains(s)) { return Err(wrong(format!("`{twice}` is there twice"))) }
                continue;
            }
            let values = |rest: &mut &str| -> Res<Vec<(String, String)>> {
                let mut all = vec![];
                if !eat(rest, '{') { return Ok(vec![(String::new(), quoted(rest)?)]) }
                while !eat(rest, '}') {
                    let name = word(rest).filter(|_| eat(rest, '=')).ok_or("expected `git = \"...\", version = \"...\"`")?;
                    all.push((name, quoted(rest)?));
                    if !eat(rest, ',') && !rest.trim_start().starts_with('}') { return Err("expected `,` or `}`".into()) }
                }
                Ok(all)
            };
            let all = values(&mut rest).map_err(wrong)?;
            if !rest.trim().is_empty() && !rest.trim().starts_with('#') { return Err(wrong(format!("`{}` does not belong here", rest.trim()))) }
            if section == "dependencies" {
                let of = |name: &str| all.iter().find(|a| a.0 == name).map(|a| a.1.as_str());
                if let Some(other) = all.iter().find(|a| !["git", "version", "path"].contains(&a.0.as_str())) {
                    return Err(wrong(if other.0.is_empty() { format!("a package says where it is: {key} = {{ git = \"github.com/...\", version = \"{}\" }}", other.1) } else { format!("`{}` means nothing here. A package has `git` and `version`, or a `path`", other.0) }));
                }
                if !is_name(&key) { return Err(wrong(format!("`{key}` cannot be the name of a package: it is that of a module"))) }
                if m.needs.iter().any(|n| n.name == key) { return Err(wrong(format!("`{key}` is there twice"))) }
                if let Some(path) = of("path") {
                    if all.len() > 1 { return Err(wrong(format!("`{key}` is a folder or comes from Git, and not both. To use a folder only on this computer: eciton add --local {path}"))) }
                    if path.is_empty() || path.contains(char::is_control) { return Err(wrong(format!("the `path` of `{key}` is no folder"))) }
                    m.needs.push(Need { name: key, source: Source::Folder(path.into()) });
                    continue;
                }
                let git = of("git").ok_or_else(|| wrong(format!("`{key}` needs a `git` or a `path`, which says where it is")))?;
                let version = of("version").ok_or_else(|| wrong(format!("`{key}` needs a `version`, like \"1.4.0\"")))?;
                let version = Version::read(version).ok_or_else(|| wrong(format!("`{version}` is no version. They look like `1.4.0`")))?;
                url(git).map_err(wrong)?;
                m.needs.push(Need { name: key, source: Source::Git(git.into(), version) });
                continue;
            }
            let [(none, value)] = &all[..] else { return Err(wrong(format!("`{key}` is a string"))) };
            if !none.is_empty() { return Err(wrong(format!("`{key}` is a string"))) }
            let version = || Version::read(value).ok_or_else(|| wrong(format!("`{value}` is no version. They look like `0.1.0`")));
            match key.as_str() {
                "name" => m.name = Some(value.clone()),
                "version" => m.version = Some(version()?),
                "eciton" => m.eciton = vec![version()?],
                "description" | "license" | "repository" | "authors" => {}
                _ => return Err(wrong(format!("`{key}` means nothing here. A package has `name`, `version`, `eciton`, `calls_c`, `description`, `license` and `repository`"))),
            }
        }
        Ok(m)
    }
}

/// `["zlib", "pcre"]`
fn names(rest: &mut &str) -> Option<Vec<String>> {
    let mut all = vec![];
    if !eat(rest, '[') { return None }
    while !eat(rest, ']') {
        all.push(quoted(rest).ok()?);
        if !eat(rest, ',') && !rest.trim_start().starts_with(']') { return None }
    }
    Some(all)
}

/// A small file, if it is there.
fn text_of(file: &Path, name: &str) -> Res<Option<String>> {
    match std::fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound || e.kind() == std::io::ErrorKind::NotADirectory => Ok(None),
        Err(e) => Err(format!("cannot read {name}: {e}")),
    }
}

fn eat(rest: &mut &str, sign: char) -> bool {
    let Some(after) = rest.trim_start().strip_prefix(sign) else { return false };
    *rest = after;
    true
}

fn word(rest: &mut &str) -> Option<String> {
    let s = rest.trim_start();
    if s.starts_with(['"', '\'']) { return quoted(rest).ok() }
    let end = s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(s.len());
    *rest = &s[end..];
    (end > 0).then(|| s[..end].into())
}

fn quoted(rest: &mut &str) -> Res<String> {
    let s = rest.trim_start();
    let quote = s.chars().next().filter(|c| ['"', '\''].contains(c)).ok_or("expected a string in quotes")?;
    let end = s[1..].find(quote).ok_or("this text has no end")? + 1;
    if s[1..end].contains('\\') && quote == '"' { return Err("a backslash means nothing here".into()) }
    *rest = &s[end + 1..];
    Ok(s[1..end].into())
}

/// What a file of Eciton can be called, and so what an import can say.
pub fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Where Git finds it. `github.com/ana/greetings` is meant as people see it in the browser.
fn url(git: &str) -> Res<String> {
    let is_plain = !git.is_empty() && !git.starts_with('-') && !git.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\');
    if is_plain && ["https://", "ssh://", "file://"].iter().any(|s| git.starts_with(s)) { return Ok(git.into()) }
    if is_plain && !git.contains("://") && !git.contains("::") {
        // git@github.com:ana/greetings.git
        if let Some((host, path)) = git.split_once(':') && host.contains('@') && !path.is_empty() { return Ok(git.into()) }
        if let Some((host, path)) = git.split_once('/') && host.contains('.') && !host.starts_with('.') && !path.is_empty() && !git.contains(':') { return Ok(format!("https://{git}")) }
    }
    Err(format!("`{git}` is no place for a package. It is like `github.com/ana/greetings`, or an address with https://, ssh:// or git@"))
}

/// The same place, however it is written.
fn place(git: &str) -> String {
    let s = ["https://", "ssh://"].iter().fold(git, |s, p| s.strip_prefix(p).unwrap_or(s));
    let s = s.strip_prefix("git@").unwrap_or(s);
    let s = s.trim_end_matches('/').trim_end_matches(".git");
    if s.starts_with("file://") { s.into() } else { s.replacen(':', "/", 1).to_lowercase() }
}

// ---- folders

/// A package that somebody works on.
struct Folder {
    dir: PathBuf,
    path: String, // from the project, for people
    is_own: bool, // the project itself says so, and no other folder
    manifest: Res<Manifest>, // what is wrong only matters if somebody needs it
}

/// Every folder that stands for a package. What is only here goes first, then what the project says, and
/// then what its folders say.
fn folders(root: &Path, m: &Manifest, local: &Manifest) -> Res<BTreeMap<String, Folder>> {
    fn put(waiting: &mut VecDeque<(PathBuf, bool, String, String)>, from: &Path, is_own: bool, m: &Manifest) {
        waiting.extend(m.needs.iter().filter_map(|n| match &n.source {
            Source::Folder(path) => Some((from.join(path), is_own, n.name.clone(), path.clone())),
            Source::Git(..) => None,
        }));
    }
    let mut out: BTreeMap<String, Folder> = BTreeMap::new();
    let mut waiting = VecDeque::new();
    for m in [local, m] { put(&mut waiting, root, true, m) }
    while let Some((there, is_own, name, written)) = waiting.pop_front() {
        let dir = there.canonicalize().unwrap_or(there);
        let path = if is_own { written } else { relative(root, &dir) };
        if let Some(old) = out.get(&name) {
            if !old.is_own && old.dir != dir { return Err(format!("the folders of this project do not agree where `{name}` is: {} or {path}. Say it in {FILE}: {name} = {{ path = \"{path}\" }}", old.path)) }
            continue;
        }
        let manifest = package_in(&dir, &path, &name).and_then(|m| if root.canonicalize().is_ok_and(|r| r == dir) { Err(format!("`{name}` is this project itself, so it cannot need it")) } else { Ok(m) });
        if let Ok(m) = &manifest { put(&mut waiting, &dir, false, m) }
        out.insert(name, Folder { dir, path, is_own, manifest });
    }
    Ok(out)
}

/// What the package in a folder says about itself.
fn package_in(dir: &Path, path: &str, name: &str) -> Res<Manifest> {
    if !dir.is_dir() { return Err(format!("there is no folder {path}, where the package `{name}` should be")) }
    let m = Manifest::of(dir).map_err(|why| format!("{path}: {why}"))?.ok_or_else(|| format!("{path} has no {FILE}, so it is no package"))?;
    let own = m.name.as_ref().ok_or_else(|| format!("{path} has no `name` in its {FILE}"))?;
    if own != name { return Err(format!("the package in {path} is called `{own}`, and not `{name}`")) }
    crate::release::fits(&m.eciton).map_err(|why| format!("{path}: {why}"))?;
    if !dir.join(format!("src/{name}.etn")).is_file() && !dir.join(format!("{name}.etn")).is_file() { return Err(format!("{path} has no src/{name}.etn, which is what others import")) }
    Ok(m)
}

/// The way from one folder to another, both without links.
pub fn relative(from: &Path, to: &Path) -> String {
    let same = from.components().zip(to.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().skip(same).map(|_| "..".into());
    let way: Vec<String> = up.chain(to.components().skip(same).map(|c| c.as_os_str().to_string_lossy().into_owned())).collect();
    if way.is_empty() { ".".into() } else { way.join("/") }
}

/// Which folders are read in place of `packages/<name>`. Only those that somebody needs, so a
/// project does not work here and nowhere else.
pub fn places(root: &Path) -> BTreeMap<String, PathBuf> {
    let read = || {
        let Some(m) = Manifest::of(root)? else { return Ok(BTreeMap::new()) };
        let all = folders(root, &m, &Manifest::local(root)?)?;
        if all.is_empty() { return Ok(BTreeMap::new()) }
        let names = |m: &Manifest| m.needs.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        let mut waiting = names(&m);
        for dir in read_state(root).1.keys() { if let Ok(Some(m)) = Manifest::of(&root.join(dir)) { waiting.extend(names(&m)) } }
        let mut out = BTreeMap::new();
        while let Some(name) = waiting.pop() {
            let Some(Folder { dir, manifest: Ok(m), .. }) = all.get(&name) else { continue };
            if out.insert(format!("packages/{name}"), dir.clone()).is_none() { waiting.extend(names(m)) }
        }
        Ok::<_, String>(out)
    };
    read().unwrap_or_default()
}

/// The files that say which packages a project has, there or not.
pub fn manifests(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [FILE, LOCAL, LOCK, LOCAL_LOCK].iter().map(|f| root.join(f)).collect();
    let mut waiting: Vec<(PathBuf, Manifest)> = [Manifest::of(root).ok().flatten(), Manifest::local(root).ok()].into_iter().flatten().map(|m| (root.into(), m)).collect();
    while let Some((from, m)) = waiting.pop() {
        for n in &m.needs {
            let Source::Folder(path) = &n.source else { continue };
            let dir = from.join(path);
            let dir = dir.canonicalize().unwrap_or(dir);
            if out.contains(&dir.join(FILE)) { continue }
            out.push(dir.join(FILE));
            if let Ok(Some(m)) = Manifest::of(&dir) { waiting.push((dir, m)) }
        }
    }
    out
}

/// The folders that only this computer has in place of packages, with their names.
pub fn local_folders(root: &Path) -> Vec<(String, String)> {
    let here = places(root);
    let all = Manifest::local(root).map(|m| m.needs).unwrap_or_default();
    all.into_iter().filter(|n| here.contains_key(&format!("packages/{}", n.name))).filter_map(|n| match n.source { Source::Folder(path) => Some((n.name, path)), _ => None }).collect()
}

// ---- Git

/// What Git has of one package, in a store that all projects share.
struct Store {
    git: String,
    dir: PathBuf,
    is_new: bool, // it was fetched just now
}

fn git(dir: Option<&Path>, args: &[&str], input: Option<Vec<u8>>) -> Res<Vec<u8>> {
    let mut c = Command::new("git");
    // Inside of a hook these name another repository.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_COMMON_DIR"] { c.env_remove(name); }
    if !std::io::stdin().is_terminal() { c.env("GIT_TERMINAL_PROMPT", "0"); }
    c.args(["-c", "core.hooksPath=/dev/null", "-c", "protocol.ext.allow=never"]);
    if let Some(dir) = dir { c.arg("--git-dir").arg(dir); }
    c.env("LC_ALL", "C").args(args).stdin(if input.is_some() { Stdio::piped() } else { Stdio::inherit() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "packages need the program `git`, which is not there".to_string() } else { format!("cannot start git: {e}") })?;
    let writer = input.map(|data| {
        let mut to = child.stdin.take().unwrap();
        std::thread::spawn(move || { let _ = to.write_all(&data); })
    });
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    if let Some(w) = writer { let _ = w.join(); }
    if out.status.success() { return Ok(out.stdout) }
    let why = String::from_utf8_lossy(&out.stderr);
    Err(why.lines().find(|l| l.starts_with("fatal:") || l.starts_with("error:") || l.starts_with("ERROR:")).or(why.lines().last()).unwrap_or("git failed").trim().into())
}

fn cache() -> Res<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_CACHE_HOME").or_else(|| Some(var("HOME")?.join(".cache"))).map(|c| c.join("eciton/git")).ok_or("there is no folder for what Git fetches: set HOME or XDG_CACHE_HOME".into())
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

impl Store {
    fn open(git_url: &str) -> Res<Store> {
        let place = place(git_url);
        let name: String = place.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
        let dir = cache()?.join(format!("{}-{}", &name[name.len().saturating_sub(80)..], &hex(&crypto::sha256(place.as_bytes()))[..12]));
        Ok(Store { git: git_url.into(), dir, is_new: false })
    }

    fn fetch(&mut self) -> Res<()> {
        if self.is_new { return Ok(()) }
        let from = url(&self.git)?;
        eprintln!("fetching {}", self.git);
        let wrong = |why| format!("cannot fetch {}: {why}", self.git);
        if self.dir.is_dir() {
            git(Some(&self.dir), &["fetch", "--quiet", "--force", "--tags", "--", &from, "+refs/heads/*:refs/heads/*"], None).map_err(wrong)?;
        } else {
            // Nobody ever finds half of it.
            let part = self.dir.with_extension(format!("part{}", std::process::id()));
            std::fs::create_dir_all(self.dir.parent().unwrap()).map_err(|e| format!("cannot make {}: {e}", self.dir.display()))?;
            let done = git(None, &["clone", "--quiet", "--bare", "--", &from, &part.to_string_lossy()], None).map_err(wrong);
            if done.is_ok() && std::fs::rename(&part, &self.dir).is_ok() { self.is_new = true }
            let _ = std::fs::remove_dir_all(&part);
            done?;
        }
        self.is_new = true;
        Ok(())
    }

    fn has(&self, commit: &str) -> bool {
        self.dir.is_dir() && git(Some(&self.dir), &["cat-file", "-e", &format!("{commit}^{{commit}}")], None).is_ok()
    }

    /// Tags like `v1.4.0` or `1.4.0`, with their commits.
    fn versions(&self) -> Res<BTreeMap<Version, String>> {
        let out = git(Some(&self.dir), &["for-each-ref", "--format=%(refname:strip=2) %(objectname) %(*objectname)", "refs/tags"], None)?;
        Ok(String::from_utf8_lossy(&out).lines().filter_map(|l| {
            let mut parts = l.split(' ');
            let tag = parts.next()?;
            let whole = tag.strip_prefix('v').unwrap_or(tag);
            if whole.split('.').count() != 3 { return None }
            let (own, of) = (parts.next()?, parts.next().unwrap_or(""));
            Some((Version::read(whole)?, if of.is_empty() { own } else { of }.to_string()))
        }).collect())
    }

    /// The newest version that somebody can take, and rather one for this Eciton. The last ones are enough: whoever wants an older one
    /// knows why.
    fn best<'a>(&self, all: &'a BTreeMap<Version, String>, can: impl Fn(Version) -> bool) -> Option<(&'a Version, &'a String)> {
        let can: Vec<_> = all.iter().rev().filter(|(v, _)| can(**v)).collect();
        let is_for_this = |commit: &str| self.manifest(commit).is_ok_and(|m| crate::release::fits(&m.eciton).is_ok());
        can.iter().take(20).find(|(_, commit)| is_for_this(commit)).or(can.first()).copied()
    }

    fn manifest(&self, commit: &str) -> Res<Manifest> {
        let text = git(Some(&self.dir), &["cat-file", "blob", &format!("{commit}:{FILE}")], None).map_err(|_| format!("{} has no {FILE}, so it is no package", self.git))?;
        Manifest::read(&String::from_utf8_lossy(&text)).map_err(|why| format!("{}: {why}", self.git))
    }

    /// The files that a package brings along, sorted by name. Its tests and what it needs itself stay out.
    fn files(&self, commit: &str) -> Res<Vec<(String, Vec<u8>)>> {
        let list = git(Some(&self.dir), &["ls-tree", "-r", "-z", "--full-tree", commit], None)?;
        let mut names = vec![];
        for entry in list.split(|b| *b == 0).filter(|e| !e.is_empty()) {
            let entry = std::str::from_utf8(entry).map_err(|_| format!("{} has a file whose name is no UTF-8", self.git))?;
            let (what, path) = entry.split_once('\t').ok_or("git: no list of files")?;
            let what: Vec<&str> = what.split(' ').collect();
            // Links and other repositories lead to who knows where.
            if !matches!(what[0], "100644" | "100755") || is_left_out(path) { continue }
            names.push((path.to_string(), what[2].to_string()));
        }
        names.sort();
        let asked: String = names.iter().map(|n| format!("{}\n", n.1)).collect();
        let all = git(Some(&self.dir), &["cat-file", "--batch"], Some(asked.into_bytes()))?;
        let mut rest = &all[..];
        names.into_iter().map(|(path, _)| {
            let next = (|| {
                let line = rest.iter().position(|b| *b == b'\n')?;
                let size: usize = std::str::from_utf8(&rest[..line]).ok()?.rsplit(' ').next()?.parse().ok()?;
                let data = rest.get(line + 1..line + 1 + size)?.to_vec();
                rest = &rest[line + size + 2..];
                Some((path, data))
            })();
            next.ok_or_else(|| format!("git: cannot read the files of {}", self.git))
        }).collect()
    }
}

fn is_left_out(path: &str) -> bool {
    let mut parts = path.split('/');
    matches!(path.split_once('/'), Some(("packages" | "tests" | "examples", _))) || parts.any(|p| p.is_empty() || p.starts_with('.') || p.contains('\\'))
}

/// The same for the same files, whoever made them.
fn checksum<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])>) -> String {
    let mut all = vec![];
    for (path, data) in files {
        for part in [path.as_bytes(), data] {
            all.extend((part.len() as u64).to_le_bytes());
            all.extend(part);
        }
    }
    format!("sha256:{}", hex(&crypto::sha256(&all)))
}

// ---- which versions

/// One line of `eciton.lock`.
#[derive(Clone, PartialEq, Debug)]
struct Locked {
    name: String,
    version: Version,
    git: String,
    commit: String,
    checksum: String,
}

impl fmt::Display for Locked {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{} {} {} {} {}", self.name, self.version, self.git, self.commit, self.checksum) }
}

fn read_lock(root: &Path, file: &str) -> Res<Vec<Locked>> {
    let Some(text) = text_of(&root.join(file), file)? else { return Ok(vec![]) };
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#')).map(|(i, l)| {
        let parts: Vec<&str> = l.split(' ').collect();
        let one = || {
            let [name, version, git, commit, checksum] = parts[..] else { return None };
            let is_hash = commit.len() >= 40 && commit.bytes().all(|b| b.is_ascii_hexdigit());
            (is_name(name) && is_hash && url(git).is_ok()).then_some(())?;
            Some(Locked { name: name.into(), version: Version::read(version)?, git: git.into(), commit: commit.into(), checksum: checksum.into() })
        };
        one().ok_or_else(|| format!("{file}:{}: this line makes no sense. Git may have left something of a merge in there: take one side, and `eciton fetch` writes it again", i + 1))
    }).collect()
}

/// A package in one of its lines of versions. The project can have two that do not fit together.
type Key = (String, (u32, u32));

/// A folder goes before every version, so all of them are the same package.
fn key(n: &Need, folders: &BTreeMap<String, Folder>) -> Key {
    match &n.source {
        Source::Git(git, version) if !folders.contains_key(&n.name) => (place(git), version.line()),
        _ => (format!("the folder of {}", n.name), (0, 0)),
    }
}

struct Chosen {
    one: Option<Locked>, // without a checksum if it is new, and none for a folder
    needs: Vec<Need>,
}

#[derive(Default)]
struct Finder {
    stores: BTreeMap<String, Store>,
    folders: BTreeMap<String, Folder>,
}

impl Finder {
    fn store(&mut self, git: &str) -> Res<&mut Store> {
        let place = place(git);
        if !self.stores.contains_key(&place) { self.stores.insert(place.clone(), Store::open(git)?); }
        Ok(self.stores.get_mut(&place).unwrap())
    }

    /// Goes from the project to what it needs, and to what that needs, until everybody has what fits.
    /// Versions only go up on the way, so this comes to an end.
    fn choose(&mut self, project: &Manifest, lock: &[Locked]) -> Res<BTreeMap<Key, Chosen>> {
        let mut least: BTreeMap<Key, (Version, String)> = BTreeMap::new(); // and who wants it
        loop {
            let mut chosen: BTreeMap<Key, Chosen> = BTreeMap::new();
            let own = project.name.clone().unwrap_or("this project".into());
            let mut waiting: Vec<(String, Need)> = project.needs.iter().map(|n| (own.clone(), n.clone())).collect();
            let mut is_done = true;
            while let Some((by, need)) = waiting.pop() {
                let k = key(&need, &self.folders);
                if let Some(folder) = self.folders.get(&need.name) {
                    if chosen.contains_key(&k) { continue }
                    let m = folder.manifest.as_ref().map_err(String::clone)?;
                    waiting.extend(m.needs.iter().map(|n| (need.name.clone(), n.clone())));
                    chosen.insert(k, Chosen { one: None, needs: m.needs.clone() });
                    continue;
                }
                let (git, version) = match &need.source {
                    Source::Git(git, version) => (git, *version),
                    Source::Folder(path) => return Err(format!("{by} takes `{}` from the folder {path}, which only its author has. {by} works for others once its {FILE} says `git` and `version` there", need.name)),
                };
                let l = least.entry(k.clone()).or_insert((version, by.clone()));
                if version > l.0 { *l = (version, by.clone()) }
                let l = l.0;
                if let Some(one) = chosen.get(&k).and_then(|c| c.one.as_ref()) {
                    if one.name != need.name { return Err(format!("{by} calls {git} `{}`, and its own name is `{}`", need.name, one.name)) }
                    if one.version < l { is_done = false; break }
                    continue;
                }
                let locked = lock.iter().filter(|o| place(&o.git) == k.0 && o.version.fits(l)).max_by_key(|o| o.version).cloned();
                let store = self.store(git)?;
                let one = match locked {
                    Some(one) => {
                        if !store.has(&one.commit) { store.fetch()? }
                        if !store.has(&one.commit) { return Err(format!("{} does not have the commit {} any more, which {LOCK} wants for {} {}. `eciton update {}` takes another one", one.git, &one.commit[..12], one.name, one.version, one.name)) }
                        one
                    }
                    None => {
                        store.fetch()?;
                        let all = store.versions()?;
                        let Some((found, commit)) = store.best(&all, |v| v.fits(version)) else {
                            let has = all.keys().rev().take(5).map(Version::to_string).collect::<Vec<_>>().join(", ");
                            return Err(if all.is_empty() { format!("{git} has no versions yet: they are tags of Git, like `v1.0.0`") } else { format!("{git} has no version that is compatible with {version}, which {by} needs. The newest are {has}") });
                        };
                        Locked { name: need.name.clone(), version: *found, git: git.clone(), commit: commit.clone(), checksum: String::new() }
                    }
                };
                let m = store.manifest(&one.commit)?;
                let name = m.name.clone().ok_or_else(|| format!("{git} has no `name` in its {FILE}"))?;
                if name != need.name { return Err(format!("{by} calls {git} `{}`, and its own name is `{name}`", need.name)) }
                if m.eciton.iter().any(|w| w.line() == crate::release::own().line()) { crate::release::fits(&m.eciton).map_err(|why| format!("{name} {}: {why}", one.version))? }
                if crate::release::fits(&m.eciton).is_err() {
                    let newest = *m.eciton.iter().max().unwrap();
                    let (line, all) = (newest.short(), crate::release::listed(&m.eciton));
                    store.fetch()?;
                    // The last ones are enough: whoever wants an older one knows why.
                    let good = store.versions()?.iter().rev().take(20).find(|(_, commit)| store.manifest(commit).is_ok_and(|m| crate::release::fits(&m.eciton).is_ok())).map(|(v, _)| *v);
                    let what = match good {
                        Some(v) if project.needs.iter().any(|n| *n == need) => format!("{name} {v} is for this one: write `version = \"{v}\"` for it in {FILE}, and look what else it changed"),
                        Some(v) => format!("{name} {v} is for this one, and {by} has to ask for it"),
                        None => format!("None of its versions is for this one yet. `eciton = \"{}\"` in {FILE} takes that Eciton, if it is installed", line),
                    };
                    return Err(format!("{name} {} is written for Eciton {all}, and this is {}. {what}", one.version, crate::release::own()));
                }
                waiting.extend(m.needs.iter().map(|n| (format!("{name} {}", one.version), n.clone())));
                chosen.insert(k, Chosen { one: Some(one), needs: m.needs });
            }
            if is_done { return Ok(chosen) }
        }
    }

    /// The same with all files, which are what the lock says they are.
    #[allow(clippy::type_complexity)]
    fn resolve(&mut self, project: &Manifest, lock: &[Locked]) -> Res<(BTreeMap<Key, Chosen>, BTreeMap<Key, Vec<(String, Vec<u8>)>>)> {
        let mut chosen = self.choose(project, lock)?;
        let mut contents = BTreeMap::new();
        for (k, c) in &mut chosen {
            let Some(one) = &mut c.one else { continue };
            let files = self.store(&one.git)?.files(&one.commit)?;
            let sum = sum_of(&files);
            if one.checksum.is_empty() { one.checksum = sum.clone() }
            if one.checksum != sum { return Err(format!("{} {} is not what {LOCK} says it is. Somebody may have changed it: look at {} before you trust it", one.name, one.version, one.git)) }
            if files.iter().all(|f| f.0 != format!("src/{}.etn", one.name) && f.0 != format!("{}.etn", one.name)) { return Err(format!("{} {} has no src/{}.etn, which is what others import", one.name, one.version, one.name)) }
            contents.insert(k.clone(), files);
        }
        Ok((chosen, contents))
    }
}

/// What a lock says about them, in its order.
fn lines(chosen: &BTreeMap<Key, Chosen>) -> Vec<Locked> {
    let mut all: Vec<Locked> = chosen.values().filter_map(|c| c.one.clone()).collect();
    all.sort_by(|a, b| (&a.name, a.version, &a.git).cmp(&(&b.name, b.version, &b.git)));
    all
}

/// Says which folder each package goes to. An import looks into the `packages/` of its own package first,
/// and then into those around it, so only the second version of a package has to go deeper.
fn lay_out(project: &Manifest, chosen: &BTreeMap<Key, Chosen>, folders: &BTreeMap<String, Folder>) -> Res<BTreeMap<String, Key>> {
    let mut out: BTreeMap<String, Key> = BTreeMap::new();
    let mut waiting: Vec<(String, &[Need])> = vec![(String::new(), &project.needs)];
    // What the project needs itself always stands at the top.
    for n in &project.needs { out.insert(format!("packages/{}", n.name), key(n, folders)); }
    let mut seen = HashSet::new();
    while let Some((from, needs)) = waiting.pop() {
        for n in needs {
            let k = key(n, folders);
            let mut around = vec![from.clone()];
            while let Some((up, _)) = around.last().unwrap().rsplit_once("packages/") { around.push(up.trim_end_matches('/').into()) }
            let inside = |dir: &str| if dir.is_empty() { format!("packages/{}", n.name) } else { format!("{dir}/packages/{}", n.name) };
            let near = around.iter().map(|d| inside(d)).find(|d| out.contains_key(d));
            let at = match near {
                Some(at) if out[&at] == k => at,
                None => inside(""),
                Some(_) => inside(&from),
            };
            if at.matches("packages/").count() > DEEPEST { return Err(format!("the packages need too many versions of each other, up to {at}")) }
            out.insert(at.clone(), k.clone());
            if seen.insert(at.clone()) { waiting.push((at, &chosen[&k].needs)) }
        }
    }
    Ok(out)
}

// ---- the folder

fn read_state(root: &Path) -> (String, BTreeMap<String, String>) {
    let text = std::fs::read_to_string(root.join(STATE)).unwrap_or_default();
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let stamp = lines.next().unwrap_or("").to_string();
    // A folder outside of packages/ would be somebody's trick.
    let is_ours = |d: &str| d.starts_with("packages/") && !d.split('/').any(|p| p == ".." || p == "." || p.is_empty());
    (stamp, lines.filter_map(|l| l.split_once(' ')).filter(|l| is_ours(l.0)).map(|(d, c)| (d.into(), c.into())).collect())
}

fn stamp(m: &Manifest, folders: &BTreeMap<String, Folder>, lock: &[Locked]) -> String {
    let needs = |m: &Manifest| m.needs.iter().map(|n| format!("{n}\n")).collect::<String>();
    let folders = folders.iter().map(|(name, f)| format!("{name} in {}\n{}", f.dir.display(), f.manifest.as_ref().map_or_else(String::clone, needs)));
    let text: String = std::iter::once(needs(m)).chain(folders).chain(lock.iter().map(|l| format!("{l}\n"))).collect();
    hex(&crypto::sha256(text.as_bytes()))
}

/// The files of a package in its folder, as they are now. Not those of packages inside of it.
fn files_in(dir: &Path) -> std::io::Result<Vec<(String, Vec<u8>)>> {
    fn go(dir: &Path, at: &str, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
        for e in dir.read_dir()? {
            let e = e?;
            let path = format!("{at}{}", e.file_name().to_string_lossy());
            if path == "packages" { continue }
            if e.file_type()?.is_dir() { go(&e.path(), &format!("{path}/"), out)? } else { out.push((path, std::fs::read(e.path())?)) }
        }
        Ok(())
    }
    let mut out = vec![];
    go(dir, "", &mut out)?;
    out.sort();
    Ok(out)
}

fn sum_of(files: &[(String, Vec<u8>)]) -> String {
    checksum(files.iter().map(|f| (f.0.as_str(), f.1.as_slice())))
}

/// The packages that may call functions of C in a project.
pub fn may_call_c(root: &Path) -> Option<Vec<String>> {
    Some(Manifest::of(root).ok().flatten().unwrap_or_default().calls_c)
}

/// The C libraries that the files of a package want.
fn libraries(files: &[(String, Vec<u8>)]) -> BTreeSet<&'static str> {
    let trees = files.iter().filter(|f| f.0.ends_with(".etn")).filter_map(|f| syntax::parse(syntax::keep(String::from_utf8(f.1.clone()).ok()?)).ok());
    trees.flat_map(|t| t.body).filter_map(|n| if let syntax::Kind::C(c) = &n.kind { Some(c.library) } else { None }).collect()
}

/// Why a package that eciton.toml has is not here, and what helps.
pub fn why_missing(root: &Path, name: &str) -> Option<String> {
    let needs = |m: &Manifest| m.needs.iter().any(|n| n.name == name);
    let m = Manifest::of(root).ok()??;
    let all = Manifest::local(root).and_then(|local| folders(root, &m, &local));
    match all.as_ref().map(|all| all.get(name)) {
        Ok(Some(Folder { manifest: Err(why), .. })) if needs(&m) => Some(why.clone()),
        Err(why) => Some(why.clone()),
        _ => needs(&m).then(|| "`eciton fetch` gets this package".into()),
    }
}

/// How much is new.
#[derive(Clone, Copy, PartialEq)]
enum How<'a> {
    /// Only what is not there yet.
    Missing,
    /// Everything is looked at again.
    Again,
    /// These can get a newer version, or all if none is named.
    Newer(&'a [String]),
}

/// Makes `packages/` fit to what the project asks for. Without anything to do this only reads three small files.
/// The packages that a project can import, and the folders they are in.
pub fn installed(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out: BTreeMap<String, PathBuf> = read_state(root).1.into_keys().map(|dir| (dir.clone(), root.join(dir))).collect();
    out.extend(places(root));
    out.into_iter().filter_map(|(at, dir)| Some((at.strip_prefix("packages/").filter(|n| !n.contains('/'))?.to_string(), dir))).collect()
}

/// The project that fetched this folder as one of its packages.
fn owner(root: &Path) -> Option<&Path> {
    root.ancestors().skip(1).find(|up| root.strip_prefix(up).ok().and_then(Path::to_str).is_some_and(|dir| dir.starts_with("packages/") && read_state(up).1.contains_key(dir)))
}

pub fn ensure(root: &Path) -> Res<()> {
    let Some(m) = Manifest::of(root)? else { return Ok(()) };
    crate::release::fits(&m.eciton)?;
    if m.needs.is_empty() && !root.join(STATE).exists() { return Ok(()) }
    // A second copy of what it needs would stand in the way of the project around it.
    if let Some(owner) = owner(root) { return Err(format!("{} is a package of the project in {}, which has what it needs. Commands run there, and `eciton docs` shows the packages of a project too", root.display(), owner.display())) }
    bring(root, &m, &Manifest::local(root)?, How::Missing, Finder::default())
}

/// Folders that are only here change nothing that others see: eciton.lock says what they would get, and
/// `run` and the like leave it alone then.
fn bring(root: &Path, m: &Manifest, local: &Manifest, how: How, mut finder: Finder) -> Res<()> {
    let old = read_lock(root, LOCK)?;
    let is_local = !local.needs.is_empty();
    let own = if is_local { read_lock(root, LOCAL_LOCK)? } else { vec![] };
    let folders = folders(root, m, local)?;
    let (was, state) = read_state(root);
    if how == How::Missing && was == stamp(m, &folders, &[&old[..], &own].concat()) && state.keys().all(|d| root.join(d).is_dir()) { return Ok(()) }
    if let How::Newer(names) = how && let Some(name) = names.iter().find(|n| !old.iter().any(|o| &o.name == *n)) {
        return Err(match folders.get(name) {
            Some(f) => format!("`{name}` is the folder {}, so it is always as it is there", f.path),
            None => format!("there is no package `{name}` here"),
        });
    }
    let mut kept: Vec<Locked> = match how {
        How::Newer([]) => vec![],
        How::Newer(names) => old.iter().filter(|o| !names.contains(&o.name)).cloned().collect(),
        _ => old.clone(),
    };
    let mut shared = old.clone();
    if is_local && how != How::Missing {
        finder.folders = self::folders(root, m, &Manifest::default())?;
        shared = lines(&finder.resolve(m, &kept)?.0);
        kept = shared.clone();
    }
    if !matches!(how, How::Newer(_)) { kept.extend(own.iter().cloned()) }
    finder.folders = folders;
    let (chosen, contents) = finder.resolve(m, &kept)?;
    let mut dirs = lay_out(m, &chosen, &finder.folders)?;
    let is_empty = |dir: &str| files_in(&root.join(dir)).map(|f| f.is_empty()).map_err(|e| format!("cannot read {dir}: {e}"));
    let is_taken = |dir: &str, name: &str| format!("{dir} is there already, and not from Git. Move it away, or take `{name}` out of {FILE}");
    // A folder is read where it stands. Only what it needs in another version goes into packages/.
    for (dir, k) in &dirs {
        if chosen[k].one.is_none() && !state.contains_key(dir) && root.join(dir).exists() && !is_empty(dir)? { return Err(is_taken(dir, dir.rsplit('/').next().unwrap())) }
    }
    dirs.retain(|_, k| chosen[k].one.is_some());
    // Look at everything before anything changes.
    let mut to_write = vec![];
    for (dir, k) in &dirs {
        let there = root.join(dir);
        let one = chosen[k].one.as_ref().unwrap();
        if !there.exists() || !state.contains_key(dir) && is_empty(dir)? { to_write.push((dir, k)); continue }
        let Some(before) = state.get(dir) else { return Err(is_taken(dir, &one.name)) };
        let now = sum_of(&files_in(&there).map_err(|e| format!("cannot read {dir}: {e}"))?);
        if now == one.checksum { continue }
        if now != *before { return Err(by_hand(dir)) }
        to_write.push((dir, k));
    }
    let gone: Vec<&String> = state.keys().filter(|d| !dirs.contains_key(*d) && root.join(d).exists()).collect();
    for dir in &gone {
        if state[*dir] != sum_of(&files_in(&root.join(dir)).map_err(|e| format!("cannot read {dir}: {e}"))?) { return Err(by_hand(dir)) }
    }
    let wrong = |what: &str, e: std::io::Error| format!("cannot write {what}: {e}");
    // From here on it is not known what is there, if somebody pulls the plug.
    let mut now: BTreeMap<String, String> = state.iter().filter(|(d, _)| root.join(d).exists()).map(|(d, c)| (d.clone(), c.clone())).collect();
    for dir in gone {
        remove(&root.join(dir), &root.join("packages")).map_err(|e| wrong(dir, e))?;
        now.remove(dir);
        write_state(root, "", &now)?;
    }
    for (dir, k) in to_write {
        let (there, part) = (root.join(dir), root.join(format!("packages/.part{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&part);
        for (path, data) in &contents[k] {
            let file = part.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&file, data)).map_err(|e| wrong(path, e))?;
        }
        std::fs::create_dir_all(there.parent().unwrap()).map_err(|e| wrong(dir, e))?;
        // What stands inside of it stays.
        let inner = there.join("packages");
        if inner.exists() { std::fs::rename(&inner, part.join("packages")).map_err(|e| wrong(dir, e))? }
        if there.exists() { std::fs::remove_dir_all(&there).map_err(|e| wrong(dir, e))? }
        std::fs::rename(&part, &there).map_err(|e| wrong(dir, e))?;
        now.insert(dir.clone(), chosen[k].one.as_ref().unwrap().checksum.clone());
        write_state(root, "", &now)?;
    }
    let new = lines(&chosen);
    let (shared, extra) = if is_local { (shared.clone(), new.into_iter().filter(|l| !shared.contains(l)).collect()) } else { (new, vec![]) };
    if shared != old {
        tell(&old, &shared);
        write_lock(root, LOCK, "Which packages this project has, and which files. Eciton writes this. It belongs into Git.", &shared)?;
    }
    if extra != own { tell(&own, &extra) }
    if extra.is_empty() { let _ = std::fs::remove_file(root.join(LOCAL_LOCK)); } else if extra != own { write_lock(root, LOCAL_LOCK, &format!("What the folders in {LOCAL} need and {LOCK} does not have."), &extra)? }
    for one in shared.iter().chain(&extra).filter(|n| !old.contains(n) && !own.contains(n)) {
        let Some(files) = contents.get(&(place(&one.git), one.version.line())) else { continue };
        let libraries = libraries(files).into_iter().collect::<Vec<_>>().join(", ");
        if libraries.is_empty() { continue }
        let hint = if m.calls_c.contains(&one.name) { String::new() } else {
            let all: Vec<String> = m.calls_c.iter().chain([&one.name]).map(|n| format!("\"{n}\"")).collect();
            format!(". To allow it, write this under [package] in {FILE}:\n\n  calls_c = [{}]\n", all.join(", "))
        };
        eprintln!("  {} calls functions of C, in {libraries}{hint}", one.name);
    }
    write_state(root, &stamp(m, &finder.folders, &[shared, extra].concat()), &now)
}

fn write_lock(root: &Path, file: &str, about: &str, all: &[Locked]) -> Res<()> {
    let text: String = std::iter::once(format!("# {about}\n")).chain(all.iter().map(|l| format!("{l}\n"))).collect();
    write(&root.join(file), &text).map_err(|e| format!("cannot write {file}: {e}"))
}

fn by_hand(dir: &str) -> String {
    format!("somebody changed files in {dir}, and they would be lost. Keep them elsewhere, or delete that folder for the original")
}

/// Takes a package away, but not one inside of it, which has a line of its own.
fn remove(dir: &Path, top: &Path) -> std::io::Result<()> {
    if !dir.join("packages").exists() {
        std::fs::remove_dir_all(dir)?;
    } else {
        for e in dir.read_dir()? {
            let e = e?;
            if e.file_name() == "packages" { continue }
            if e.file_type()?.is_dir() { std::fs::remove_dir_all(e.path())? } else { std::fs::remove_file(e.path())? }
        }
    }
    // Folders that are empty now. The others say no.
    for up in dir.ancestors().take_while(|d| *d != top) { let _ = std::fs::remove_dir(up); }
    Ok(())
}

/// Nobody ever reads half of it.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let part = file.with_extension(format!("part{}", std::process::id()));
    std::fs::write(&part, text)?;
    std::fs::rename(part, file)
}

fn write_state(root: &Path, stamp: &str, dirs: &BTreeMap<String, String>) -> Res<()> {
    let file = root.join(STATE);
    if dirs.is_empty() {
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(root.join("packages"));
        return Ok(());
    }
    let text = format!("# What Eciton put into this folder. It writes this itself.\n{stamp}\n{}", dirs.iter().map(|(d, c)| format!("{d} {c}\n")).collect::<String>());
    write(&file, &text).map_err(|e| format!("cannot write {STATE}: {e}"))
}

fn tell(old: &[Locked], new: &[Locked]) {
    let names: BTreeSet<(&str, String)> = old.iter().chain(new).map(|l| (l.name.as_str(), place(&l.git))).collect();
    for (name, at) in names {
        let of = |all: &[Locked]| all.iter().filter(|l| l.name == name && place(&l.git) == at).map(|l| l.version.to_string()).collect::<Vec<_>>().join(" and ");
        match (of(old), of(new)) {
            (a, b) if a == b => {}
            (a, b) if a.is_empty() => eprintln!("  + {name} {b}"),
            (a, b) if b.is_empty() => eprintln!("  - {name} {a}"),
            (a, b) => eprintln!("  {name} {a} -> {b}"),
        }
    }
}

// ---- commands

/// The project that somebody stands in.
fn here() -> Res<PathBuf> {
    let now = std::env::current_dir().map_err(|e| e.to_string())?;
    now.ancestors().find(|d| d.join(FILE).is_file()).map(Path::to_path_buf).ok_or_else(|| format!("there is no {FILE} here. A project starts with one:\n\n[package]\nname = \"hello\""))
}

/// `add`, `remove`, `update` and `fetch`. With `is_local`, a folder is only used on this computer.
pub fn run(command: &str, args: &[String], is_local: bool) -> Res<()> {
    let root = here()?;
    let file = root.join(FILE);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {FILE}: {e}"))?;
    let m = Manifest::read(&text)?;
    crate::release::fits(&m.eciton)?;
    let local = Manifest::local(&root)?;
    let changed = |new: String, finder| -> Res<()> {
        let m = Manifest::read(&new)?;
        bring(&root, &m, &local, if local.needs.is_empty() { How::Missing } else { How::Again }, finder)?;
        write(&file, &new).map_err(|e| format!("cannot write {FILE}: {e}"))
    };
    let changed_here = |new: String| -> Res<()> {
        let local = Manifest::read_local(&new)?;
        bring(&root, &m, &local, How::Missing, Finder::default())?;
        let file = root.join(LOCAL);
        if local.needs.is_empty() { std::fs::remove_file(&file) } else { write(&file, &new) }.map_err(|e| format!("cannot write {LOCAL}: {e}"))
    };
    let local_text = || Ok::<_, String>(text_of(&root.join(LOCAL), LOCAL)?.unwrap_or("# Folders in place of packages, only on this computer. It does not belong into Git.\n".into()));
    match command {
        "fetch" => {
            bring(&root, &m, &local, How::Again, Finder::default())?;
            let count = read_state(&root).1.len();
            let folders = places(&root);
            if count > 0 || folders.is_empty() { println!("{} as {LOCK} says", if count == 1 { "1 package is".into() } else { format!("{count} packages are") }) }
            for (at, dir) in folders { println!("{} is the folder {}", at.trim_start_matches("packages/"), relative(&root, &dir)) }
            Ok(())
        }
        "update" => bring(&root, &m, &local, How::Newer(args), Finder::default()),
        "add" if args[0].starts_with(['.', '/']) => {
            let now = std::env::current_dir().map_err(|e| e.to_string())?;
            let arg = args[0].as_str();
            let dir = now.join(arg).canonicalize().map_err(|_| format!("there is no folder {arg}"))?;
            let name = Manifest::of(&dir).map_err(|why| format!("{arg}: {why}"))?.ok_or_else(|| format!("{arg} has no {FILE}, so it is no package"))?.name.ok_or_else(|| format!("{arg} has no `name` in its {FILE}"))?;
            // Everybody has the project somewhere else, but mostly the same folders around it.
            let path = if arg.starts_with('/') { arg.into() } else { relative(&root, &dir) };
            if path.contains(['"', '\\']) || path.contains(char::is_control) { return Err(format!("{path} cannot be written into {FILE}: it has a quote or a backslash")) }
            package_in(&dir, &path, &name)?;
            let line = format!("{name} = {{ path = \"{path}\" }}");
            if is_local {
                let is_needed = m.needs.iter().any(|n| n.name == name) || read_lock(&root, LOCK)?.iter().any(|l| l.name == name) || places(&root).contains_key(&format!("packages/{name}"));
                if !is_needed { return Err(format!("nobody here needs `{name}`, so a folder for it changes nothing. `eciton add {arg}` makes it a dependency")) }
                changed_here(with_line(&without(&local_text()?, &name), &line))?;
                let ignored = text_of(&root.join(".gitignore"), ".gitignore")?.is_some_and(|t| t.lines().any(|l| l.trim().trim_start_matches('/') == LOCAL));
                if !ignored { eprintln!("{LOCAL} is only for this computer: write it into .gitignore") }
                return Ok(());
            }
            if m.needs.iter().any(|n| n.name == name) { return Err(format!("`{name}` is in {FILE} already. To take this folder in its place, only on this computer: eciton add --local {arg}")) }
            if m.name.as_ref() == Some(&name) { return Err(format!("this project is called `{name}` too, so an import could not say which one it means")) }
            changed(with_line(&text, &line), Finder::default())
        }
        "add" if is_local => Err(format!("only a folder can stand for a package on this computer: eciton add --local ../{}", args[0].trim_end_matches('/').rsplit('/').next().unwrap())),
        "add" => {
            // An address can have an @ of its own, but never behind the last /.
            let (git, wanted) = match args[0].rsplit_once('@') { Some((git, v)) if !v.contains(['/', ':']) && !git.is_empty() => (git, Some(v)), _ => (args[0].as_str(), None) };
            let wanted = wanted.map(|v| Version::read(v).ok_or_else(|| format!("`{v}` is no version. They look like `1.4.0`"))).transpose()?;
            url(git).map_err(|why| if Path::new(git).is_dir() { format!("a folder starts with a dot or a slash: eciton add ./{git}") } else { why })?;
            let mut finder = Finder::default();
            let store = finder.store(git)?;
            store.fetch()?;
            let all = store.versions()?;
            if all.is_empty() { return Err(format!("{git} has no versions yet: they are tags of Git, like `v1.0.0`")) }
            let Some((version, commit)) = store.best(&all, |v| wanted.is_none_or(|w| v.fits(w))) else { return Err(format!("{git} has no version like {}. The newest is {}", wanted.unwrap(), all.keys().next_back().unwrap())) };
            let name = store.manifest(commit)?.name.ok_or_else(|| format!("{git} has no `name` in its {FILE}"))?;
            if m.needs.iter().any(|n| n.name == name) { return Err(format!("`{name}` is in {FILE} already. `eciton update {name}` looks for a newer version, and another line of versions can be written in there")) }
            if m.name.as_ref() == Some(&name) { return Err(format!("this project is called `{name}` too, so an import could not say which one it means")) }
            changed(with_line(&text, &format!("{name} = {{ git = \"{git}\", version = \"{}\" }}", wanted.unwrap_or(*version))), finder)
        }
        "remove" if is_local => {
            if !local.needs.iter().any(|n| n.name == args[0]) { return Err(format!("there is no `{}` in {LOCAL}", args[0])) }
            changed_here(without(&local_text()?, &args[0]))
        }
        "remove" => {
            if !m.needs.iter().any(|n| n.name == args[0]) { return Err(format!("there is no `{}` in {FILE}", args[0])) }
            changed(without(&text, &args[0]), Finder::default())
        }
        _ => unreachable!(),
    }
}

/// Adds a line at the end of `[dependencies]`. What people wrote stays as it is.
fn with_line(text: &str, line: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| l.split('#').next().unwrap().trim() == "[dependencies]") else { return format!("{}\n\n[dependencies]\n{line}\n", text.trim_end()) };
    let end = lines[start + 1..].iter().position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |n| start + 1 + n);
    let at = (start + 1..end).rev().find(|i| !lines[*i].trim().is_empty()).map_or(start + 1, |i| i + 1);
    lines.insert(at, line);
    lines.join("\n") + "\n"
}

fn without(text: &str, name: &str) -> String {
    let mut is_there = false;
    let lines: Vec<&str> = text.lines().filter(|l| {
        if l.trim_start().starts_with('[') { is_there = l.split('#').next().unwrap().trim() == "[dependencies]" }
        !(is_there && word(&mut &**l).as_deref() == Some(name))
    }).collect();
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        let v = |t| Version::read(t);
        assert_eq!([v("1.4.0"), v("1.4"), v("0"), v("1.4.0-beta"), v("1..2"), v(""), v("1.2.3.4"), v("+1.0.0")], [Some(Version(1, 4, 0)), Some(Version(1, 4, 0)), Some(Version(0, 0, 0)), None, None, None, None, None]);
        let fits = |a, b| v(a).unwrap().fits(v(b).unwrap());
        assert!(fits("1.5.0", "1.4.2") && !fits("1.4.0", "1.4.2") && !fits("2.0.0", "1.4.2") && fits("0.3.1", "0.3.0") && !fits("0.4.0", "0.3.0"));
    }

    #[test]
    fn reads_what_a_project_says() {
        let m = Manifest::read("# mine\n[package]\nname = \"hello\" # yes\nversion = '0.2'\neciton = \"0.1\"\ncalls_c = [\"a_b\", 'c'] # yes\n\n[tool.other]\nlist = [\n  1,\n]\n[dependencies]\na_b = { git = \"github.com/ana/a_b\", version = \"1.4.0\" }\n").unwrap();
        assert_eq!((m.name.as_deref(), m.version, m.eciton), (Some("hello"), Some(Version(0, 2, 0)), vec![Version(0, 1, 0)]));
        let several = |text: &str| Manifest::read(&format!("[package]\neciton = {text}")).map(|m| m.eciton);
        assert_eq!(several("[\"0.12\", \"0.13.1\"] # both").unwrap(), [Version(0, 12, 0), Version(0, 13, 1)]);
        for (text, why) in [("[]", "or several on one line"), ("[\"0.12\"", "or several on one line"), ("[\"new\"]", "`new` is no version"), ("[\"0.12\", \"0.12.1\"]", "two versions like 0.12.1")] { assert!(several(text).unwrap_err().contains(why), "{text}") }
        assert_eq!(m.calls_c, ["a_b", "c"]);
        assert_eq!(m.needs, [Need { name: "a_b".into(), source: Source::Git("github.com/ana/a_b".into(), Version(1, 4, 0)) }]);
        for (text, why) in [
            ("name = \"a\"", "eciton.toml:1: this belongs into a section"), ("[package]\nnam = \"a\"", "eciton.toml:2: `nam` means nothing here"), ("[package]\nname = a", "a string in quotes"), ("[package]\ncalls_c = \"a\"", "eciton.toml:2: `calls_c` lists packages"), ("[package]\ncalls_c = [\"a\" b]", "`calls_c` lists packages"), ("[package]\nname", "expected `name = value`"), ("[build]\nscript = [\"a\"]", "eciton.toml:2: `script` means nothing here"), ("[build]\nscripts = \"a\"", "eciton.toml:2: `scripts` lists files"), ("[build]\nscripts = [\"a\", \"a\"]", "`a` is there twice"),
            ("[dependencies]\na = \"1.0\"", "a = { git = \"github.com/...\", version = \"1.0\" }"), ("[dependencies]\na = { git = \"x.y/a\" }", "`a` needs a `version`"), ("[dependencies]\na = { git = \"x.y/a\", version = \"new\" }", "`new` is no version"),
            ("[dependencies]\na = { git = \"http://x.y/a\", version = \"1\" }", "is no place for a package"), ("[dependencies]\na = { git = \"x.y/a\", version = \"1\" } b", "`b` does not belong here"), ("[dependencies]\nA = { git = \"x.y/a\", version = \"1\" }", "cannot be the name"),
            ("[dependencies]\na = { git = \"x.y/a\", version = \"1\" }\na = { git = \"x.y/a\", version = \"1\" }", "`a` is there twice"), ("[dependencies]\na = { path = \"../a\", git = \"x.y/a\", version = \"1\" }", "is a folder or comes from Git, and not both"), ("[dependencies]\na = { path = \"\" }", "is no folder"), ("[dependencies]\na = { version = \"1\" }", "needs a `git` or a `path`"),
            ("[dependencies]\na = { git = \"x.y/a\", branch = \"x\", version = \"1\" }", "`branch` means nothing here"),
        ] { assert!(Manifest::read(text).unwrap_err().contains(why), "{text}: {:?}", Manifest::read(text)) }
    }

    #[test]
    fn local_folders_are_only_folders() {
        assert_eq!(Manifest::read_local("[dependencies]\na = { path = \"../a\" }\n").unwrap().needs, [Need { name: "a".into(), source: Source::Folder("../a".into()) }]);
        for (text, why) in [("[dependencies]\na = { git = \"x.y/a\", version = \"1\" }", "What comes from Git belongs into eciton.toml"), ("[package]\nname = \"a\"", "only has `[dependencies]`"), ("a", "eciton.local.toml:1: ")] {
            assert!(Manifest::read_local(text).unwrap_err().contains(why), "{text}");
        }
    }

    #[test]
    fn finds_the_way_between_folders() {
        for (from, to, way) in [("/a/b", "/a/c", "../c"), ("/a/b", "/a/b/c/d", "c/d"), ("/a/b/c", "/x", "../../../x"), ("/a", "/a", ".")] { assert_eq!(relative(Path::new(from), Path::new(to)), way) }
    }

    #[test]
    fn knows_places() {
        assert_eq!(url("github.com/ana/a").unwrap(), "https://github.com/ana/a");
        for good in ["git@github.com:ana/a.git", "ssh://git@x.y/a", "file:///tmp/a", "https://x.y:8443/a"] { assert_eq!(url(good).unwrap(), good) }
        for bad in ["", "-x.y/a", "ext::sh -c x", "http://x.y/a", "git://x.y/a", "../a", "/tmp/a", "a", "x.y/a b", "x.y/a\n"] { assert!(url(bad).is_err(), "{bad}") }
        for same in ["https://github.com/Ana/a.git", "git@github.com:ana/a.git", "ssh://git@github.com/ana/a/"] { assert_eq!(place(same), "github.com/ana/a") }
    }

    #[test]
    fn changes_only_its_line() {
        let old = "[package]\nname = \"a\"\n\n[dependencies] # mine\nx = { git = \"x.y/x\", version = \"1\" } # why\n\n[tool]\nx = 1\n";
        let new = with_line(old, "y = 1");
        assert_eq!(new, old.replace("# why\n", "# why\ny = 1\n"));
        assert_eq!((without(&new, "y"), with_line("[package]\n", "y = 1")), (old.into(), "[package]\n\n[dependencies]\ny = 1\n".into()));
        assert!(!without(old, "x").contains("why") && without(old, "x").contains("[tool]\nx = 1"));
    }

    #[test]
    fn takes_only_what_is_harmless() {
        for out in ["packages/a/a.etn", "tests/a_test.etn", ".github/x", "src/.hidden/a", "../a", "a//b", "a\\b"] { assert!(is_left_out(out), "{out}") }
        for stays in ["src/a.etn", "eciton.toml", "src/tests/a.etn", "README.md"] { assert!(!is_left_out(stays), "{stays}") }
    }

    #[test]
    fn second_versions_go_deeper() {
        let none = BTreeMap::new();
        let need = |name: &str, v| Need { name: name.into(), source: Source::Git(format!("x.y/{name}"), Version(v, 0, 0)) };
        let of = |name: &str, v, needs: Vec<Need>| (key(&need(name, v), &none), Chosen { one: Some(Locked { name: name.into(), version: Version(v, 0, 0), git: format!("x.y/{name}"), commit: String::new(), checksum: String::new() }), needs });
        let project = Manifest { needs: vec![need("a", 1), need("c", 2)], ..Manifest::default() };
        let chosen = BTreeMap::from([of("a", 1, vec![need("b", 1), need("c", 1)]), of("b", 1, vec![need("c", 1), need("a", 1)]), of("c", 1, vec![]), of("c", 2, vec![need("b", 1)])]);
        let all = lay_out(&project, &chosen, &none).unwrap();
        let shown: Vec<String> = all.iter().map(|(d, k)| format!("{d} {}", k.1.0)).collect();
        assert_eq!(shown, ["packages/a 1", "packages/a/packages/c 1", "packages/b 1", "packages/b/packages/c 1", "packages/c 2"]);
    }
}
