//! Where a name is used, and giving it another one, for the language server.

use crate::check::{self, Look, Module, Project, Ref, Thing};
use crate::lsp::{is_part, project, range, split, uri_of, width};
use crate::syntax::{is_upper, Loc, Str, KEYWORDS};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Where something is declared. A field can stand at the same place as a variable, as in
/// `User(name:)`, so the kind belongs to it. The library has the name of its module as the file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key {
    file: Str,
    is_library: bool,
    place: Loc,
    kind: u8,
    name: Str,
}

const FIELD: u8 = 1;
const MODULE: u8 = 2;
const BUILTIN: u8 = 3;

struct Use {
    file: Str,
    place: Loc,
    name: Str,
    key: Key,
    is_state: bool,
}

/// A name can be used at many places, and all of them mean one of these declarations.
struct Group {
    keys: HashSet<Key>,
    places: BTreeSet<(Str, Loc)>,
}

fn key_of(thing: &Thing, used_in: Ref<Module>) -> Option<Key> {
    if let Thing::Builtin(name) | Thing::BuiltinType(name) = thing {
        return Some(Key { file: "", is_library: true, place: Loc::default(), kind: BUILTIN, name });
    }
    let (m, loc, name) = thing.declared(used_in)?;
    let kind = match thing { Thing::Field(..) => FIELD, Thing::Module(_) => MODULE, _ => 0 };
    Some(Key { file: if m.file.is_empty() { m.name } else { m.file }, is_library: m.is_library, place: m.place(loc, name)?, kind, name })
}

/// Whether the program declares it, and it can have another name.
pub fn is_own(thing: &Thing, used_in: Ref<Module>) -> bool {
    key_of(thing, used_in).is_some_and(|k| !k.is_library && k.kind != MODULE)
}

/// Two names with the same one mean the same.
pub fn place(thing: &Thing, used_in: Ref<Module>) -> Option<String> {
    key_of(thing, used_in).map(|k| format!("{}:{}:{}:{}:{}", k.file, k.is_library, k.place.line, k.place.col, k.kind))
}

/// Everything in the project of a file, also what nobody imports.
pub fn whole(path: &Path, open: &HashMap<PathBuf, String>) -> Project {
    let mut p = project(path, open);
    if !p.root.join("terium.toml").is_file() { return p }
    let own = p.main.take().or(p.tests.pop()).unwrap();
    find(&p.root, "src", &mut p.also);
    find(&p.root, "tests", &mut p.tests);
    p.also.extend(crate::scripts::own(&p.root));
    if !p.also.contains(&own) && !p.tests.contains(&own) { p.also.push(own) }
    p
}

pub fn find(root: &Path, dir: &str, out: &mut Vec<String>) {
    let mut names: Vec<_> = root.join(dir).read_dir().into_iter().flatten().flatten().collect();
    names.sort_by_key(|e| e.file_name());
    for entry in names {
        let file = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.file_type().is_ok_and(|t| t.is_dir()) { find(root, &file, out) } else if file.ends_with(".terium") { out.push(file) }
    }
}

fn uses(look: &Look) -> Vec<Use> {
    let mut seen = HashSet::new();
    let all = look.marks.iter().filter_map(|k| {
        let (place, key) = (k.module.place(k.loc, k.name)?, key_of(&k.thing, k.module)?);
        // A module is named by its file, and not by what stands in there.
        if key.kind != MODULE && k.name != key.name { return None }
        let one = Use { file: k.module.file, place, name: k.name, key, is_state: matches!(k.thing, Thing::State(_)) };
        seen.insert((one.file, place, key)).then_some(one)
    });
    all.collect()
}

/// What the name at a place means. Of a field and a variable it is the variable.
fn meant(all: &[Use], file: &str, line: u32, col: u32) -> Option<Key> {
    let is_here = |u: &&Use| u.file == file && u.place.line == line + 1 && (u.place.col..=u.place.col + width(u.name)).contains(&(col + 1));
    all.iter().filter(is_here).min_by_key(|u| u.key.kind).map(|u| u.key)
}

/// The declarations that have to keep the same name as this one.
fn group(look: &Look, all: &[Use], key: Key) -> Group {
    let mut keys = HashSet::from([key]);
    // Functions with other numbers of arguments are the same name to whoever reads it.
    for m in &look.modules {
        for funcs in m.funcs.borrow().values() {
            let own: Vec<Key> = funcs.iter().filter_map(|f| key_of(&Thing::Func(*f), *m)).collect();
            if own.contains(&key) { keys.extend(own) }
        }
    }
    // What every shape has can be read without a look at which one it is.
    for m in &look.modules {
        for def in m.types.borrow().values().filter(|d| key.kind == FIELD && d.shared.all().iter().any(|f| f.name == key.name)) {
            let fields = def.shapes.all().iter().flat_map(|s| s.fields.iter().filter(|f| f.name == key.name).map(|f| Thing::Field(*f, *s, f.ty)));
            let own: Vec<Key> = fields.filter_map(|f| key_of(&f, *m)).collect();
            if own.contains(&key) { keys.extend(own) }
        }
    }
    // A message has the same name in a protocol and in every actor that keeps it.
    let actors: Vec<_> = look.modules.iter().flat_map(|m| m.all_actors.borrow().clone()).collect();
    let handlers: Vec<_> = actors.iter().flat_map(|a| a.handlers.all().iter().map(|h| (*a, *h))).filter(|(_, h)| h.func.name == key.name).collect();
    let of = |h| key_of(&Thing::Handler(h), look.modules[0]);
    loop {
        let before = keys.len();
        for (a, h) in &handlers {
            if !of(*h).is_some_and(|k| keys.contains(&k)) { continue }
            for (b, other) in handlers.iter().filter(|(b, o)| b != a && o.func.is_same_message(&h.func)) {
                if a.is_protocol() && check::lacks(*b, *a).is_none() || b.is_protocol() && check::lacks(*a, *b).is_none() { keys.extend(of(*other)) }
            }
        }
        if keys.len() == before { break }
    }
    let places = all.iter().filter(|u| keys.contains(&u.key)).map(|u| (u.file, u.place)).collect();
    Group { keys, places }
}

fn own_file(path: &Path, p: &Project) -> String {
    path.strip_prefix(&p.root).unwrap_or(path).to_string_lossy().into_owned()
}

pub fn references(path: &Path, open: &HashMap<PathBuf, String>, line: u32, col: u32, with_own: bool) -> Value {
    let mut p = whole(path, open);
    p.is_mended = true;
    let mut look = check::look(&p);
    if look.modules.is_empty() {
        // Some other file cannot be read. What this one imports is better than nothing.
        p = project(path, open);
        look = check::look(&p);
    }
    let all = uses(&look);
    let Some(key) = meant(&all, &own_file(path, &p), line, col) else { return json!([]) };
    let group = group(&look, &all, key);
    let is_declared = |file: Str, place: Loc| group.keys.iter().any(|k| k.file == file && k.place == place);
    let mut out = vec![];
    for (file, place) in group.places.iter().filter(|(file, place)| with_own || !is_declared(file, *place)) {
        out.push(json!({ "uri": uri_of(&p.place(file)), "range": range(*place, width(key.name)) }));
    }
    out.into()
}

/// Fields and state can stand for a value too: `User(name:)` is `User(name: name)`.
fn is_short(text: &str, place: Loc, name: &str) -> bool {
    let line = text.split('\n').nth(place.line as usize - 1).unwrap_or("");
    let after = &split(line, place.col - 1).1[name.len()..];
    after.strip_prefix(':').is_some_and(|rest| rest.trim_start().is_empty() || rest.trim_start().starts_with([',', ')']))
}

/// Puts a text over the old one. The name that was changed starts `skip` further on.
struct Edit {
    place: Loc,
    wide: u32,
    text: String,
    skip: u32,
}

fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_alphabetic() || c == '_') && name != "_" && name.chars().all(is_part) && !KEYWORDS.contains(&name)
}

/// The mistakes that matter here. Names nobody uses are no reason to refuse.
fn mistake(look: &Look) -> Option<String> {
    let p = look.errors.iter().find(|e| !e.error.message.contains(check::UNUSED))?;
    Some(format!("{}:{}: {}", p.file, p.error.loc.line, p.error.message))
}

/// The edits that give something another name. Afterwards the project is checked again, and
/// every place has to mean what it did, or nothing is changed.
pub fn rename(path: &Path, open: &HashMap<PathBuf, String>, line: u32, col: u32, new: &str) -> Result<Value, String> {
    let mut p = whole(path, open);
    let look = check::look(&p);
    if let Some(why) = mistake(&look) { return Err(format!("mend this first, or places could be missed: {why}")) }
    let all = uses(&look);
    let key = meant(&all, &own_file(path, &p), line, col).ok_or("there is no name here that could be changed")?;
    let old = key.name;
    if key.kind == MODULE { return Err("a module has the name of its file".into()) }
    let group = group(&look, &all, key);
    if group.keys.iter().any(|k| k.is_library) { return Err(format!("`{old}` belongs to the library")) }
    if group.keys.iter().any(|k| k.file.ends_with(".yaml")) { return Err(format!("`{old}` is a text, and has this name in every file of the folder `locales`: change it there")) }
    // Who else uses a package is not known here.
    if let Some(name) = group.keys.iter().find_map(|k| k.file.strip_prefix("packages/")?.split('/').next()) { return Err(format!("`{old}` belongs to the package `{name}`, and can only get another name there")) }
    let starts = |k: &Key| look.modules.iter().any(|m| m.file == k.file && m.funcs.borrow().get("main").is_some_and(|all| all.iter().any(|f| key_of(&Thing::Func(*f), *m) == Some(*k))));
    if old == "main" && group.keys.iter().any(starts) { return Err("a program starts with its function `main`".into()) }
    if old == "Down" { return Err("`Down` is what `monitor` sends, and always has this name".into()) }
    let is_start = |m: &Ref<Module>| m.all_actors.borrow().iter().flat_map(|a| a.handlers.all()).any(|h| h.is_news && key_of(&Thing::Handler(*h), *m) == Some(key));
    if old == "Start" && look.modules.iter().any(is_start) { return Err("`on Start` runs when an actor starts, and always has this name".into()) }
    if !is_name(new) { return Err(format!("`{new}` cannot be a name")) }
    if new == old { return Ok(json!({ "changes": {} })) }
    if is_upper(new) != is_upper(old) { return Err(format!("`{old}` starts with a {} letter, and so has its new name", if is_upper(old) { "capital" } else { "small" })) }

    let mut edits: BTreeMap<Str, Vec<Edit>> = BTreeMap::new();
    for (file, place) in &group.places {
        let text = look.modules.iter().find(|m| m.file == *file).unwrap().code;
        let here: Vec<&Use> = all.iter().filter(|u| u.file == *file && u.place == *place).collect();
        let is_label = |u: &&Use| u.key.kind == FIELD || u.is_state && here.iter().any(|o| !o.is_state);
        let ours = here.iter().copied().filter(|u| group.keys.contains(&u.key));
        let wide = width(old);
        // Only one of the two gets the new name.
        let edit = match is_short(text, *place, old) && here.len() > 1 {
            true if ours.clone().any(|u| is_label(&u)) => Edit { place: *place, wide: wide + 1, text: format!("{new}: {old}"), skip: 0 },
            true => Edit { place: *place, wide: wide + 1, text: format!("{old}: {new}"), skip: wide + 2 },
            false => Edit { place: *place, wide, text: new.to_string(), skip: 0 },
        };
        edits.entry(file).or_default().push(edit);
    }

    // Where each place is afterwards, to compare.
    let mut moved = BTreeSet::new();
    let mut target = None;
    let mut changes = serde_json::Map::new();
    for (file, list) in &edits {
        let mut lines: Vec<String> = look.modules.iter().find(|m| m.file == *file).unwrap().code.split('\n').map(str::to_string).collect();
        let mut shift = (0, 0i64); // on one line
        for Edit { place, wide, text, skip } in list {
            if shift.0 != place.line { shift = (place.line, 0) }
            let from = (place.col as i64 + shift.1) as u32;
            let to = Loc { line: place.line, col: from + skip };
            moved.insert((file.to_string(), to));
            target.get_or_insert((file.to_string(), to));
            let line = &mut lines[place.line as usize - 1];
            let (before, rest) = split(line, from - 1);
            *line = format!("{before}{text}{}", split(rest, *wide).1);
            shift.1 += width(text) as i64 - *wide as i64;
        }
        p.open.insert(file.to_string(), lines.join("\n"));
        let list: Vec<Value> = list.iter().map(|Edit { place, wide, text, .. }| json!({ "range": range(*place, *wide), "newText": text })).collect();
        changes.insert(uri_of(&p.place(file)), list.into());
    }
    let look = check::look(&p);
    if let Some(why) = mistake(&look) { return Err(format!("`{new}` does not work here: {why}")) }
    let all = uses(&look);
    let (file, place) = target.ok_or("there is nothing to change")?;
    let is_label = key.kind == FIELD;
    let now = all.iter().filter(|u| u.file == file && u.place == place && (u.key.kind == FIELD) == is_label).map(|u| self::group(&look, &all, u.key).places);
    let same = |places: BTreeSet<(Str, Loc)>| places.into_iter().map(|(f, l)| (f.to_string(), l)).collect::<BTreeSet<_>>() == moved;
    if !now.into_iter().any(same) { return Err(format!("something here is called `{new}` already, and it would not be clear which one is meant")) }
    Ok(json!({ "changes": changes }))
}
