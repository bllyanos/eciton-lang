//! The library: the modules every program has, and the few names that need no module.

use crate::syntax::Number;
use super::call::Arg;
use super::*;

macro_rules! modules {
    ($($name:literal)*) => { &[$(($name, include_str!(concat!("../library/", $name, ".etn")))),*] };
}

/// Every one is a file. What stands there as `extern fn` is written in Rust, in
/// `rt/library.rs`, and the rest in Eciton.
pub const LIBRARY: &[(&str, &str)] = modules!["actors" "archives" "args" "assert" "assets" "bytes" "clib" "cluster" "cron" "crypto" "csv" "dns" "files" "html" "http" "ids" "io" "jobs" "json" "jwt" "kv" "lists" "locales" "log" "mail" "maps" "math" "metrics" "openapi" "options" "paths" "processes" "queues" "random" "reflection" "regex" "results" "sessions" "sets" "sqlite" "strings" "system" "tables" "tasks" "tcp" "terminal" "time" "toml" "topics" "totp" "traces" "udp" "urls" "validations" "xml" "yaml"];

/// What has another name in Rust, as names there have no module.
fn name_in_rust(module: &str, name: Str, takes: usize) -> Str {
    match (module, name) {
        ("actors", "cast") => "send",
        ("actors", "call") => "ask",
        ("actors", "as") => "address_as",
        ("assert", "is_true") => "assert",
        ("assert", "equal") => "assert_equal",
        ("actors", "reply") if takes == 1 => "reply_nothing",
        ("actors", "reply" | "address") => syntax::keep(format!("{name}_caller")),
        ("tables", _) => syntax::keep(format!("tables_{name}")),
        ("bytes", _) => syntax::keep(format!("bytes_{name}")),
        ("files", "await") => syntax::keep(format!("tcp_{name}")),
        ("files", _) => syntax::keep(format!("files_{name}")),
        ("http", "as_json") => "json_write",
        ("http" | "tcp", "limit_connections") => "limit_connections",
        ("http", "bind" | "bind_at" | "own" | "await" | "port_of" | "peer" | "with_receipt" | "tell_end" | "leave" | "look_again" | "let_go") => syntax::keep(format!("tcp_{name}")),
        ("http", _) => syntax::keep(format!("http_{name}")),
        ("io", "write" | "print_error" | "read_line" | "read_all") | ("args", "program") => syntax::keep(format!("io_{name}")),
        ("log", _) if takes == 1 => syntax::keep(format!("log_{name}_plain")),
        ("log", _) => syntax::keep(format!("log_{name}")),
        ("json", "read") => "json_read",
        ("json", "parse") => "json_parse",
        ("json", "from") => "json_from",
        ("json", "write") => "json_write",
        ("json", "pretty") => "json_pretty",
        ("archives" | "args" | "assets" | "cluster" | "crypto" | "csv" | "jobs" | "kv" | "metrics" | "openapi" | "random" | "reflection" | "regex" | "system" | "topics" | "traces" | "urls", _) => syntax::keep(format!("{module}_{name}")),
        ("udp", "own" | "await" | "watch" | "with_receipt" | "tell_end" | "leave") => syntax::keep(format!("tcp_{name}")),
        ("dns" | "udp", _) => syntax::keep(format!("{module}_{name}")),
        ("processes", "push" | "watch" | "with_receipt" | "opener") => syntax::keep(format!("tcp_{name}")),
        ("processes", _) => syntax::keep(format!("processes_{name}")),
        ("sqlite", "run" | "query" | "first") if takes == 2 => syntax::keep(format!("sqlite_{name}_plain")),
        ("sqlite", _) => syntax::keep(format!("sqlite_{name}")),
        ("strings", "from") => "str",
        ("strings", "width" | "take_width" | "normalize") => syntax::keep(format!("strings_{name}")),
        ("terminal", "own" | "await" | "watch" | "leave") => syntax::keep(format!("tcp_{name}")),
        ("terminal", _) => syntax::keep(format!("terminal_{name}")),
        ("strings", "parse_int") if takes == 2 => "parse_int_in",
        ("lists", "put") => "list_put",
        ("math", "round") if takes == 2 => "round_to",
        ("math", "log" | "format") => syntax::keep(format!("math_{name}")),
        ("time", "sleep") => name,
        ("time", _) => syntax::keep(format!("time_{name}")),
        ("tasks", "await") if takes == 1 => "tasks_await_soon",
        ("tasks", _) => syntax::keep(format!("tasks_{name}")),
        ("tcp" | "validations", _) => syntax::keep(format!("{module}_{name}")),
        ("yaml", "read") => "yaml_read",
        ("yaml", "parse") => "yaml_parse",
        ("yaml", "parse_all") => "yaml_parse_all",
        ("yaml", "write") => "yaml_write",
        _ => name,
    }
}

/// What makes a value has the name of a shape or type, and stands on its own like it.
/// So does `panic`, which ends an actor as `return` ends a function.
const SIGNATURES: &str = "
## Crashes the current actor with `message` as the reason. A supervisor can restart it.
extern fn panic[A](message: A)
## The variant of `Option` that contains a value.
extern fn Some[A](value: A) Option[A]
## The variant of `Result` for success, with the value.
extern fn Ok[A, B](value: A) Result[A, B]
## The variant of `Result` for failure, with the error.
extern fn Err[A, B](error: B) Result[A, B]
## An arbitrary-precision decimal, for exact arithmetic like money, made from a string or an integer.
extern fn Decimal[A](number: A) Decimal
## An unsigned 8-bit integer, from 0 to 255. Crashes on overflow.
extern fn U8[A](number: A) U8
## An unsigned 16-bit integer, from 0 to 65535. Crashes on overflow.
extern fn U16[A](number: A) U16
## An unsigned 32-bit integer, from 0 to 4294967295. Crashes on overflow.
extern fn U32[A](number: A) U32
## An unsigned 64-bit integer, from 0 to 18446744073709551615. Crashes on overflow.
extern fn U64[A](number: A) U64
## A signed 8-bit integer, from -128 to 127. Crashes on overflow.
extern fn I8[A](number: A) I8
## A signed 16-bit integer, from -32768 to 32767. Crashes on overflow.
extern fn I16[A](number: A) I16
## A signed 32-bit integer, from -2147483648 to 2147483647. Crashes on overflow.
extern fn I32[A](number: A) I32
## A signed 64-bit integer, from -9223372036854775808 to 9223372036854775807. Crashes on overflow.
extern fn I64[A](number: A) I64
";

/// The names that have no signature: types of the language, and two values.
const WORDS: &[(&str, &str, &str)] = &[
    ("None", "None: Option[A]", "The variant of `Option` without a value."),
    ("infinity", "infinity: Infinity", "An infinite duration, for `time.sleep` and timeouts."),
    ("Int", "type Int", "A signed 64-bit integer. Crashes on overflow."),
    ("Float", "type Float", "A 64-bit floating-point number (IEEE 754). It has rounding errors: use `Decimal` for money."),
    ("Bool", "type Bool", "A boolean: `true` or `false`."),
    ("String", "type String", "An immutable UTF-8 string. See the module `strings`."),
    ("Bytes", "type Bytes", "Immutable binary data, written `b\"...\"`. See the module `bytes`."),
    ("Void", "type Void", "The return type of a function without a return value. `Ok()` is a `Result[Void, E]`."),
    ("Type", "type Type[A]", "A type as a value, written as its name. See the module `reflection`."),
    ("List", "type List[A]", "An ordered, immutable collection of values of one type. See the module `lists`."),
    ("Map", "type Map[K, V]", "An immutable collection of key-value pairs, in insertion order. See the module `maps`."),
    ("Option", "type Option[A] = Some(A) | None", "An optional value. See the module `options`."),
    ("Result", "type Result[A, B] = Ok(A) | Err(B)", "The value of a successful operation, or its error. See the module `results`."),
    ("Address", "type Address[A]", "A typed reference to an actor, to which messages are sent."),
];

/// What Eciton itself tells an actor: the name, how the handler is written, and when it comes.
pub const NEWS: &[(&str, &str, &str)] = &[
    ("Start", "Start", "Runs once when the actor starts, before its first message, and again after every restart. Nobody can send it."),
    ("Down", "Down(who, reason)", "A monitored actor has terminated."),
    ("Shutdown", "Shutdown", "The program was asked to shut down. It waits for this handler, up to a time limit."),
];

/// How one of these names is used, and what it is.
pub fn builtin(name: &str, is_type: bool) -> (String, String) {
    (shown(name, is_type), about(name, is_type))
}

/// Every name that needs no module, and whether it is meant as a type.
pub fn names() -> Vec<(&'static str, bool)> {
    let made = SIGNATURES.lines().filter_map(|l| l.strip_prefix("extern fn ")?.split(['(', '[']).next()).map(|n| (n, false));
    let words = WORDS.iter().filter(|w| w.0 != "infinity").map(|w| (w.0, w.1.starts_with("type")));
    words.chain(made).collect()
}

/// What is known about a name of the language itself.
pub fn about(name: &str, is_type: bool) -> String {
    let word = WORDS.iter().find(|w| w.0 == name).map(|w| w.2.to_string());
    let above = |l: &str| {
        let lines: Vec<&str> = SIGNATURES.lines().collect();
        let i = lines.iter().position(|o| *o == l)?;
        Some(lines[i - 1].trim_start_matches("## ").to_string())
    };
    let made = signature_of(name).and_then(above);
    // `U8(1)` can crash, and the type cannot.
    word.or(made.map(|m| if is_type { m.replace(" Crashes on overflow.", "").replace(", made from a string or an integer", "") } else { m })).unwrap_or_default()
}

fn signature_of(name: &str) -> Option<&'static str> {
    SIGNATURES.lines().find(|l| l.strip_prefix("extern fn ").and_then(|l| l.strip_prefix(name)).is_some_and(|l| l.starts_with(['(', '['])))
}

/// How one of them is used.
pub const TYPES: &[&str] = &[
    "Int", "Float", "Decimal", "String", "Bytes", "Bool", "Void", "Address", "List", "Map", "Option", "Result", "Type", "I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64",
];

pub fn shown(name: &str, is_type: bool) -> String {
    if let Some(w) = WORDS.iter().find(|w| w.0 == name) { return w.1.into() }
    if is_type { return format!("type {name}") }
    signature_of(name).map_or(name.into(), |l| l["extern ".len()..].into())
}

#[derive(Clone)]
pub struct Builtin {
    types: Vec<Ref<TypeParam>>,
    pub params: Vec<(Str, Ty)>,
    ret: Ty,
}

/// The module that has the functions for a kind of value.
pub fn home(t: Ty) -> Option<&'static str> {
    Some(match t.head() {
        Head::Text => "strings",
        Head::Bytes => "bytes",
        Head::List => "lists",
        Head::Map => "maps",
        Head::Option => "options",
        Head::Result => "results",
        Head::Address(_) => "actors",
        Head::Def(def) if def.module.is_library => def.module.name,
        _ if t.is_number() => "math",
        _ => return None,
    })
}

/// What was, or is elsewhere, a function without a module.
fn moved(name: &str) -> Option<&'static str> {
    Some(match name {
        "str" | "to_string" => "strings.from",
        "dict" => "maps.from",
        "assert_equal" => "assert.equal",
        "http_get" => "http.get",
        "println" | "puts" => "io.print",
        "len" => "lists.length",
        "infinity" => "time.infinity",
        _ => return None,
    })
}

/// What functions of the library are called in other languages.
const ELSEWHERE: &[(&str, &str)] = &[
    ("length", "len size count length"), ("append", "push add"), ("for_each", "each foreach"), ("filter", "select where"), ("reduce", "fold foldl fold_left inject"),
    ("contains", "includes include member has in"), ("has_key", "has contains contains_key includes exists"), ("put", "set insert add store assoc"),
    ("remove", "delete del pop dissoc"), ("upper", "to_upper upcase uppercase to_upper_case"), ("lower", "to_lower downcase lowercase to_lower_case"),
    ("trim", "strip trim_space"), ("slice", "substring substr sub splice"), ("join", "concat implode"), ("from", "to_string of new"), ("bytes", "to_bytes encode"), ("from_bytes", "decode"), ("find", "index_of index"),
    ("first", "head hd"), ("drop", "tail tl skip rest"), ("unique", "uniq dedup distinct"), ("print", "println puts log printf write_line"),
    ("parse_int", "to_int to_integer atoi"), ("parse_float", "to_float to_number"), ("starts_with", "has_prefix"), ("ends_with", "has_suffix"),
    ("unwrap_or", "get_or or_else get_or_else"), ("replace", "replace_all gsub"), ("chars", "graphemes letters"), ("get", "fetch lookup at"), ("read", "read_file"),
    ("write", "write_file"), ("delete", "remove rm unlink"), ("exists", "is_file"), ("list", "read_dir ls"), ("round", "to_fixed"), ("equal", "equals eq"),
    ("is_true", "truthy ok"), ("map", "transform"), ("inspect", "dbg debug"), ("entries", "to_list items"), ("is_some", "is_present"), ("reverse", "reversed"),
];

/// The name out of all that was probably meant: what is called like this elsewhere, or is spelled nearly like it.
fn nearest(wanted: &str, all: impl Iterator<Item = Str>) -> Option<Str> {
    // `forEach` is `for_each`.
    let mut plain = String::new();
    for c in wanted.chars() {
        if c.is_uppercase() && !plain.is_empty() && !plain.ends_with('_') { plain.push('_') }
        plain.extend(c.to_lowercase());
    }
    let is_type = syntax::is_upper(wanted);
    let most = match wanted.chars().count() { 0..=2 => 0, 3..=5 => 1, _ => 2 };
    let far = |name: Str| {
        if !is_type && name == plain { return 0 }
        if ELSEWHERE.iter().any(|(ours, theirs)| *ours == name && theirs.split(' ').any(|t| t == plain)) { return 1 }
        // `read_text` is `read`, if nothing is nearer.
        if name.len() > 2 && plain.strip_prefix(name).is_some_and(|rest| rest.starts_with('_')) { return 2 }
        1 + distance(wanted, name)
    };
    // Names have no order of their own, and the message has to be the same every time.
    all.filter(|n| *n != wanted && syntax::is_upper(n) == is_type).map(|n| (far(n), n)).filter(|(d, _)| *d <= 1 + most).min().map(|(_, n)| n)
}

/// Whether a string has a place for a value like those of `printf`: `%d`, `%5.2f`.
fn has_verb(text: &str) -> bool {
    text.split('%').skip(1).any(|rest| {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit() || "-+.#".contains(c));
        rest.starts_with(['d', 's', 'v', 'f', 'x', 'q', 'i', 'u', 't']) && !rest[1..].starts_with(char::is_alphanumeric)
    })
}

/// How many letters are different, missing or too many. Two that changed places count as one.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut d = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { d = d.min(rows[i - 2][j - 2] + 1) }
            row.push(d);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// The end of a message about a name that nothing has.
pub fn did_you_mean(wanted: &str, before: &str, all: impl Iterator<Item = Str>) -> String {
    nearest(wanted, all).map_or(String::new(), |n| format!(". Did you mean `{before}{n}`?"))
}

/// How to get a value of a type that nobody can call.
pub fn made_with(name: &str) -> Option<&'static str> {
    Some(match name {
        "Int" => "`strings.parse_int(text)` reads a number, and `math.to_int(number)` converts one",
        "Float" => "`strings.parse_float(text)` reads a number, and `math.to_float(number)` converts one",
        "String" => "write `strings.from(value)`",
        "List" => "a list is written as `[1, 2]`",
        "Map" => "a map is written as `{\"tea\": 3}`",
        "Bytes" => "write `strings.bytes(text)` or `bytes.from_list(numbers)`",
        _ => return None,
    })
}

/// What to do with an Option or a Result where the value in it is wanted.
pub fn take_out(t: Ty) -> &'static str {
    match t.now().head {
        Head::Option => ". There may be no value in it: `match` looks, and `options.unwrap_or(value, other)` says what counts then",
        Head::Result => ". It may be an error: `match` looks, `?` passes the error on, and `results.unwrap_or(value, other)` says what counts then",
        _ => "",
    }
}

pub fn is_library(name: &str) -> bool {
    LIBRARY.iter().any(|l| l.0 == name)
}

impl Checker<'_> {
    pub fn read_builtins(&mut self) -> HashMap<Str, Builtin> {
        thread_local!(static READ: &'static syntax::Program = Box::leak(Box::new(syntax::parse(SIGNATURES).expect("the signatures"))));
        READ.with(|p| *p).body.iter().map(|n| {
            let Syntax::Extern(f) = &n.kind else { unreachable!() };
            let f = self.signature(f);
            (f.name, Builtin { types: f.type_params, params: f.params.iter().map(|p| (p.name, p.ty)).collect(), ret: f.ret })
        }).collect()
    }

    pub fn library(&self, name: &str) -> Option<Ref<Module>> {
        self.modules.iter().copied().find(|m| m.is_library && m.name == name)
    }

    pub fn imports(&self, m: Ref<Module>) -> bool {
        self.m.imports.borrow().get(m.name) == Some(&m)
    }

    /// Notes that something of the library is used here, in case the import is missing.
    /// Everything goes on as if it were there, so there is only one mistake about it.
    pub fn uses(&self, library: Ref<Module>, what: Str, loc: Loc) {
        #[cfg(test)]
        super::tests::USED.with(|u| if library.is_library && library != self.m { u.borrow_mut().insert((self.m.name, library.name)); });
        if self.m.is_library || !library.is_library || self.imports(library) { return }
        let mut all = self.missing.borrow_mut();
        match all.iter_mut().find(|x| x.module == self.m && x.library == library) {
            Some(x) if x.loc <= loc => {}
            Some(x) => (x.what, x.loc) = (what, loc),
            None => all.push(Missing { module: self.m, library, what, loc }),
        }
    }

    pub fn report_missing(&mut self) {
        for x in self.missing.take() {
            let name = x.library.name;
            let why = if x.what == name { format!("`{name}` is not imported here") } else { format!("`{}` belongs to module `{name}`, which is not imported here", x.what) };
            self.errors.push(Problem { file: x.module.file, error: syntax::Error { loc: x.loc, message: format!("{why}: {ADD}{name}`") } });
        }
    }

    /// Declares a function of the library that is written in Rust.
    pub fn declare_extern(&mut self, f: &'static syntax::Fn) {
        let m = self.m;
        let f = Ref::new(Func { in_rust: Some(name_in_rust(m.name, f.name, f.params.len())), ..self.signature(f) });
        m.funcs.borrow_mut().entry(f.name).or_default().push(f);
        m.all_funcs.borrow_mut().push(f);
    }

    /// Where to look for a name that has no module in front of it.
    pub fn moved_to(&self, name: &str) -> Option<String> {
        if let Some(to) = moved(name) { return Some(format!("`{name}` is called `{to}`")) }
        let has = |m: &Ref<Module>| m.funcs.borrow().get(name).is_some_and(|all| all[0].is_pub);
        let all: Vec<Str> = self.modules.iter().filter(|m| m.is_library && has(m)).map(|m| m.name).collect();
        let (last, first) = all.split_last()?;
        Some(if first.is_empty() {
            format!("`{name}` belongs to module `{last}`: write `{last}.{name}`")
        } else {
            let like = if first.contains(&"lists") { "lists" } else { last };
            format!("`{name}` belongs to the modules {} and {last}: write `{like}.{name}`, for example", first.join(", "))
        })
    }

    /// Whether another module of the library has a function with this name, like `lists.join` for `strings.join`.
    pub fn elsewhere_in_library(&self, name: &str) -> String {
        let has = |m: &&Ref<Module>| m.is_library && m.funcs.borrow().get(name).is_some_and(|all| all[0].is_pub);
        let all: Vec<String> = self.modules.iter().filter(has).map(|m| format!("`{}.{name}`", m.name)).collect();
        // A name that many have says nothing, unless one of them is for lists, which most look for.
        let lists = format!("`lists.{name}`");
        if all.len() > 2 && all.contains(&lists) { return format!(". There is {lists}") }
        if all.is_empty() || all.len() > 2 { String::new() } else { format!(". There is {}", all.join(" and ")) }
    }

    /// `did_you_mean` with the names that `offer` finds.
    pub fn meant(&mut self, wanted: &str, before: &str, offer: impl FnOnce(&mut Self)) -> String {
        let old = self.offers.len();
        offer(self);
        let names = self.offers.split_off(old);
        did_you_mean(wanted, before, names.into_iter().map(|o| o.0))
    }

    pub fn no_field(&mut self, loc: Loc, of: Str, name: &str, all: Vec<Str>) -> Expr {
        self.report(loc, {
            let near = did_you_mean(name, "", all.iter().copied());
            let list = || all.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ");
            format!("{of} has no field `{name}`{}", if near.is_empty() && (1..=8).contains(&all.len()) { format!(". It has {}", list()) } else { near })
        })
    }

    /// Where a function for such a value is, if somebody looks for it in the value.
    pub fn in_library(&self, t: Ty, name: &str) -> Option<String> {
        if ["to_string", "toString", "str"].contains(&name) { return Some(": write `strings.from(...)`".into()) }
        let m = self.library(home(t)?)?;
        let all = m.funcs.borrow();
        let is_there = all.get(name).is_some_and(|all| all[0].is_pub);
        let name = if is_there { name } else { nearest(name, all.iter().filter(|(_, all)| all[0].is_pub).map(|(n, _)| *n))? };
        Some(format!(". Functions of the library stand in modules: write `{}.{name}(...)`", m.name))
    }

    /// Says that a name hides a module, if that explains a mistake.
    pub fn hides(&self, object: N, name: &str) -> String {
        let Syntax::Name(module) = object.kind else { return String::new() };
        let imported = self.m.imports.borrow().get(module).copied();
        match imported.or_else(|| self.library(module)).filter(|m| m.funcs.borrow().contains_key(name)) {
            Some(_) => format!(". `{module}` is a value here and hides the module `{module}`, so give it another name"),
            None => String::new(),
        }
    }

    pub fn is_builtin(&self, name: &str) -> bool {
        self.builtins.contains_key(name)
    }

    /// Calls something that needs no module.
    pub fn builtin(&mut self, name: Str, mut args: Vec<Arg>, loc: Loc, want: Option<Ty>) -> Expr {
        self.mark(loc, name, Thing::Builtin(name));
        let b = self.builtins[name].clone();
        let types: Vec<Ty> = b.types.iter().map(|_| self.fresh()).collect();
        // Some(1) is an Option[Float] where that is wanted.
        let part = match (name, want.filter(|w| !w.has_open()).map(|w| w.now())) {
            ("Some", Some(w)) if w.head == Head::Option => Some(w.args[0]),
            ("Ok", Some(w)) if w.head == Head::Result => Some(w.args[0]),
            ("Err", Some(w)) if w.head == Head::Result => Some(w.args[1]),
            _ => None,
        };
        // It worked, and there is nothing more to say.
        if name == "Ok" && args.is_empty() {
            let gives = part.unwrap_or_else(|| self.fresh());
            let error = types.get(1).copied().unwrap_or_else(|| self.fresh());
            if !fits(gives, basic(Head::Unit)) { return self.report(loc, format!("`Ok()` carries nothing, and this result has to carry {gives}")) }
            return Expr { loc, ty: of(Head::Result, vec![basic(Head::Unit), error]), kind: Kind::Builtin(name, vec![Expr { loc, ty: basic(Head::Unit), kind: Kind::Nothing }]) };
        }
        if let (Some(part), [Arg::Node(n)]) = (part, &args[..]) {
            let mut e = self.value(n, Some(part));
            self.widen(&mut e, part);
            args = vec![Arg::Done(e)];
        }
        // `U64(18446744073709551615)`: a number that stands there never has to be an Int.
        if let (Some(size), [Arg::Node(syntax::Node { kind: Syntax::Number(n @ Number::Whole(_)), loc: at })]) = (Size::named(name), &args[..]) {
            let ty = self.number(n, *at);
            fits(basic(Head::Sized(size)), ty);
            return Expr { loc, ty, kind: Kind::Number(n.clone()) };
        }
        let names: Vec<Str> = b.params.iter().map(|p| p.0).collect();
        let wants: Vec<Ty> = b.params.iter().map(|p| p.1.fill(&b.types, &types)).collect();
        let Some(args) = self.args(name, &names, &wants, args, loc) else { return self.nothing(loc) };
        let first = args[0].ty.now();
        if first.is(Head::Invalid) { return self.nothing(loc) }
        if name == "Decimal" && first.head != Head::Text && !first.is_whole() {
            return self.report(loc, format!("Decimal takes a string or an integer, not {first}"));
        }
        if Size::named(name).is_some() && !first.is_whole() { return self.report(loc, format!("{name} takes an integer, not {first}")) }
        let ty = if name == "panic" { basic(Head::Never) } else { b.ret.fill(&b.types, &types) };
        Expr { loc, ty, kind: Kind::Builtin(name, args) }
    }

    /// Calls a function that is written in Rust, if its signature cannot say what it
    /// takes. Else it gives the arguments back.
    pub fn call_odd(&mut self, name: Str, mut args: Vec<Arg>, loc: Loc) -> Result<Expr, Vec<Arg>> {
        let made = |head, args| Ok(Expr { loc, ty: basic(head), kind: Kind::Builtin(name, args) });
        match (name, args.len()) {
            ("print", _) => {
                // Like `printf` in many languages.
                if let (Some(Arg::Node(syntax::Node { kind: Syntax::Text(s), loc })), true) = (args.first(), args.len() > 1) && has_verb(s) {
                    self.warn(*loc, "`io.print` writes its values one after the other, and `%` stands for nothing. A string takes values with `#{...}`".into());
                }
                let args = args.into_iter().map(|a| self.arg(a, None)).collect();
                made(Head::Unit, args)
            }
            ("send" | "ask", 2 | 3) => {
                let time = if args.len() == 3 { args.pop() } else { None };
                let message = args.pop().unwrap();
                let to = self.arg(args.pop().unwrap(), None);
                let own = if name == "send" { "cast" } else { "call" };
                let Arg::Node(message) = message else {
                    return Ok(self.report(loc, format!("`{own}` is only called: the message is written right there, as in `actors.{own}(to, Message())`")));
                };
                Ok(self.send_to(loc, to, message, time, name == "ask", true))
            }
            ("registered", 1) => {
                let registry = match &args[0] {
                    Arg::Node(syntax::Node { kind: Syntax::Name(name), loc }) => self.registry(name).inspect(|r| self.mark(*loc, name, Thing::Registry(*r))),
                    _ => None,
                };
                let Some(r) = registry else { return Ok(self.report(loc, "`registered` needs a registry")) };
                Ok(Expr { loc, ty: list_of(basic(Head::Address(r.holds))), kind: Kind::Registered(r) })
            }
            ("address_as", 2) => {
                let kind = args.pop().unwrap();
                let who = self.arg(args.pop().unwrap(), None);
                let who = self.leads_to(who, "`as` works on");
                Ok(self.leads_to_kind(who, kind, loc))
            }
            ("reflection_note", 2) => {
                let note = args.pop().unwrap();
                Ok(self.note_of(args.pop().unwrap(), note, loc))
            }
            ("alive", 1) => {
                let who = self.arg(args.remove(0), None);
                let who = self.leads_to(who, "`alive` works on");
                made(Head::Bool, vec![who])
            }
            ("sleep", 1) => {
                let time = self.arg(args.remove(0), None);
                let time = self.time(time);
                made(Head::Unit, vec![time])
            }
            ("tasks_await", 2) | ("limit_time", 1) => {
                // The signature says Int, and `time.infinity` is none.
                let limit = self.arg(args.pop().unwrap(), None);
                let mut limit = self.time(limit);
                if limit.ty.is(Head::Infinity) { limit = Expr { loc, ty: basic(Head::Int), kind: Kind::Number(syntax::Number::Whole(i64::MAX.to_string().into())) } }
                args.push(Arg::Done(limit));
                Err(args)
            }
            ("pow", 2) => {
                let mut a = self.arg(args.remove(0), None);
                let mut b = self.arg(args.remove(0), None);
                if a.ty.is(Head::Invalid) || b.ty.is(Head::Invalid) { return Ok(self.nothing(loc)) }
                if a.ty.is(Head::Float) || b.ty.is(Head::Float) {
                    if !self.alike(&mut a, &mut b, loc) { return Ok(self.nothing(loc)) }
                } else if !fits(basic(Head::Int), b.ty) {
                    return Ok(self.report(loc, format!("the exponent of `pow` is an Int or a Float, not {}", b.ty)));
                }
                let ty = a.ty;
                self.needs(name, ty, Ability::Num, loc);
                Ok(Expr { loc, ty, kind: Kind::Builtin(name, vec![a, b]) })
            }
            ("min" | "max", 2) => {
                let mut a = self.arg(args.remove(0), None);
                let mut b = self.arg(args.remove(0), None);
                if a.ty.is(Head::Invalid) || b.ty.is(Head::Invalid) { return Ok(self.nothing(loc)) }
                let before = self.errors.len();
                if !self.alike(&mut a, &mut b, loc) {
                    if self.errors.len() == before { self.report(loc, format!("cannot compare {} with {}", a.ty, b.ty)); }
                    return Ok(self.nothing(loc));
                }
                let ty = a.ty;
                self.needs(name, ty, Ability::Ord, loc);
                Ok(Expr { loc, ty, kind: Kind::Builtin(name, vec![a, b]) })
            }
            _ => Err(args),
        }
    }

    /// Checks what the signature of a function in Rust cannot say. ty is what it gives.
    pub fn look_closer(&mut self, name: Str, args: &[Expr], ty: Ty, loc: Loc) {
        let Some(first) = args.first().map(|a| a.ty.now()) else { return };
        match name {
            "log_debug" | "log_info" | "log_warn" | "log_error" | "metrics_add" | "metrics_set" | "metrics_keep" | "traces_note" => self.needs_data(loc, first),
            "json_from" | "json_write" | "json_pretty" | "yaml_write" => self.needs_data(loc, first),
            "sqlite_run" | "sqlite_query" | "sqlite_first" => {
                self.needs_data(loc, args[2].ty);
                if name != "sqlite_run" { self.needs_a_type(loc, ty.now().args[0].now().args[0]) }
            }
            "reflection_build" | "args_fit" => self.needs_a_type(loc, ty.now().args[0]),
            "reflection_fields" => self.has_fields(loc, first.args[0]),
            "sqlite_query_plain" | "sqlite_first_plain" => self.needs_a_type(loc, ty.now().args[0].now().args[0]),
            "json_read" | "yaml_read" => self.needs_a_type(loc, ty.now().args[0]),
            "assert_equal" => self.needs_equality(loc, first, "what `equal` looks at"),
            "to_int" => { first.fix(); }
            "round" if matches!(first.head, Head::Sized(_)) => { self.report(loc, format!("`round` works on numbers with a decimal point, not {first}")); }
            "round" | "floor" | "ceil" | "round_to" | "math_format" => { first.fix(); }
            "bit_and" | "bit_or" | "bit_xor" | "bit_not" | "shift_left" | "shift_right" | "bit_count" => {
                let first = first.fix();
                if !first.is_whole() && !first.is(Head::Invalid) { self.report(loc, format!("`{name}` works on the bits of integers, not {first}")); }
            }
            "sum" if ty.is_unknown() => { fits(ty, self.fresh_number()); }
            "contains" if first.head == Head::List => self.needs_equality(loc, first.args[0], "what `contains` looks for"),
            _ => {}
        }
    }

    /// What can be a row of CSV: a struct whose fields fit in a cell each.
    pub fn needs_a_row(&mut self, loc: Loc, t: Ty) {
        self.has_fields(loc, t);
        self.later(move |c| {
            let t = t.now();
            let Head::Def(def) = t.head else { return };
            if !def.is_struct() { return }
            for f in def.shapes.all().iter().flat_map(|s| &s.fields) {
                let own = f.ty.fill(&def.params, &t.args);
                if !is_cell(own) { c.report(loc, format!("`{}` in {t} is {}, and a cell of CSV holds a single value", f.name, with_article(own))); }
            }
        });
    }

    pub fn needs_data(&mut self, loc: Loc, t: Ty) {
        self.later(move |c| {
            let Some(part) = no_data(t, &mut vec![]) else { return };
            let whole = if same_type(part, t) { String::new() } else { format!(", which is in {t}") };
            c.report(loc, format!("{part}{whole}, cannot be written as data").replacen(", cannot", if whole.is_empty() { " cannot" } else { ", cannot" }, 1));
        });
    }

    /// What `kv` keeps, once it is known: `Store[K, V]`.
    pub fn needs_a_store(&mut self, loc: Loc, store: Ty) {
        let [key, value] = store.now().args[..] else { return };
        self.needs_a_type(loc, value);
        self.later(move |c| {
            // Then the mistake is that nothing says which type it has, and that is told already.
            if key.is(Head::Unit) { return }
            if let Some(part) = no_key(key) { c.report(loc, format!("{part} cannot be in a key: strings, integers, Bool, Bytes and tuples of them can")); }
        });
    }

    /// What everybody hears who listens, maybe on another node.
    pub fn needs_a_topic(&mut self, loc: Loc, topic: Ty) {
        let value = topic.now().args[0];
        self.later(move |c| {
            if let Some(part) = stays_here(value, &mut vec![]) { c.report(loc, format!("{part} cannot be in a topic, as it only means something where it is")); }
        });
    }

    /// A prefix has the types of the first parts of the keys.
    pub fn needs_a_prefix(&mut self, loc: Loc, store: Ty, prefix: Ty) {
        self.later(move |c| {
            let [key, _] = store.now().args[..] else { return };
            let (mut parts, mut first) = (vec![], vec![]);
            key_parts(key, &mut parts);
            key_parts(prefix, &mut first);
            if parts.iter().chain(&first).any(|t| t.is_silent()) { return }
            if first.len() > parts.len() || !first.iter().zip(&parts).all(|(a, b)| same_type(*a, *b)) { c.report(loc, format!("the keys of this store are {key}, and none begins with {prefix}")); }
        });
    }

    fn needs(&mut self, name: Str, t: Ty, ability: Ability, loc: Loc) {
        self.later(move |c| {
            if t.can(ability) { return }
            c.report(loc, match t.head() {
                Head::Param(p) => format!("`{0}` can be any type, so `{name}` may not work on it. Ask for it in the signature: {0}: {ability}", p.name),
                _ => format!("`{name}` needs a type that can {}, and {t} cannot", ability.does()),
            });
        });
    }
}

/// Finds what has no place in JSON or YAML: functions, addresses, open files, a Result, and
/// maps whose keys are no texts or whole numbers.
pub fn no_data(t: Ty, seen: &mut Vec<Ref<TypeDef>>) -> Option<Ty> {
    let t = t.now();
    match t.head {
        Head::Function | Head::Address(_) | Head::Infinity | Head::Type | Head::Result | Head::Down => return Some(t),
        Head::Map if !is_key(t.args[0]) => return Some(t),
        Head::Def(def) if def.is_door() || def.is_pointer() => return Some(t),
        Head::Def(def) if !seen.contains(&def) => {
            seen.push(def);
            let fields = def.shapes.all().iter().flat_map(|s| &s.fields);
            if let Some(found) = fields.map(|f| f.ty.fill(&def.params, &t.args)).find_map(|f| no_data(f, seen)) { return Some(found) }
        }
        _ => {}
    }
    t.args.iter().find_map(|a| no_data(a, seen))
}

fn with_article(t: Ty) -> String {
    let name = t.to_string();
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O']) { "an" } else { "a" })
}

/// Whether one text can stand for a value: strings, numbers and variants without fields, or an Option of them.
fn is_cell(t: Ty) -> bool {
    let t = t.now();
    match t.head {
        Head::Text | Head::Bytes | Head::Bool | Head::Float | Head::Decimal | Head::Param(_) | Head::Invalid | Head::Open => true,
        Head::Option => t.args[0].now().head != Head::Option && is_cell(t.args[0]),
        Head::Def(def) if def.is_struct() || def.is_door() || def.is_pointer() => false,
        Head::Def(def) if def.is_new() => def.shapes.all().first().is_none_or(|s| is_cell(s.fields[0].ty.fill(&def.params, &t.args))),
        Head::Def(def) => def.shapes.all().iter().all(|s| s.fields.is_empty()),
        _ => t.is_whole(),
    }
}

/// Finds what only means something in this program: functions, open files, callers and tables.
pub fn stays_here(t: Ty, seen: &mut Vec<Ref<TypeDef>>) -> Option<Ty> {
    let t = t.now();
    match t.head {
        Head::Function | Head::Type => return Some(t),
        Head::Def(def) if def.is_door() || def.is_pointer() => return Some(t),
        Head::Def(def) if !seen.contains(&def) => {
            seen.push(def);
            let fields = def.shapes.all().iter().flat_map(|s| &s.fields);
            if let Some(found) = fields.map(|f| f.ty.fill(&def.params, &t.args)).find_map(|f| stays_here(f, seen)) { return Some(found) }
        }
        _ => {}
    }
    t.args.iter().find_map(|a| stays_here(*a, seen))
}

fn no_key(t: Ty) -> Option<Ty> {
    let t = t.now();
    match t.head {
        Head::Text | Head::Bytes | Head::Bool | Head::Param(_) | Head::Invalid | Head::Open => None,
        Head::Tuple => t.args.iter().find_map(|a| no_key(*a)),
        Head::Def(def) if def.is_new() => def.shapes.all().first().and_then(|s| no_key(s.fields[0].ty)),
        _ => (!t.is_whole()).then_some(t),
    }
}

fn key_parts(t: Ty, out: &mut Vec<Ty>) {
    let t = t.now();
    if t.head == Head::Tuple { t.args.iter().for_each(|a| key_parts(*a, out)) } else { out.push(t.fix()) }
}

fn is_key(t: Ty) -> bool {
    match t.now().head {
        Head::Def(def) if def.is_new() => def.shapes.all().first().is_none_or(|s| is_key(s.fields[0].ty)),
        Head::Text | Head::Param(_) | Head::Invalid | Head::Open => true,
        _ => t.is_whole(),
    }
}

/// What to say about a name whose type nothing says.
pub fn riddle(e: &Expr) -> Option<String> {
    let Kind::Var(v) = e.kind else { return None };
    e.ty.is_unknown().then(|| format!("the type of `{}` is not known here. Write the function where it is used, or give the value a type", v.name))
}

/// The same where something of the value is used right away. It is said instead of `other`, which would show a type `_`.
pub fn unknown_or(t: Ty, other: String) -> String {
    if t.is_unknown() { "the type of this value is not known here. Give it a name with a type first, as in `users: List[User] = []`".into() } else { other }
}
