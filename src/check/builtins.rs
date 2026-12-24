//! The library: the modules every program has, and the few names that need no module.

use super::body::widen;
use super::call::Arg;
use super::*;

macro_rules! modules {
    ($($name:literal)*) => { &[$(($name, include_str!(concat!("../library/", $name, ".swr")))),*] };
}

/// Every one is a file. What stands there as `extern fn` is written in Rust, in
/// `rt/library.rs`, and the rest in swarm.
pub const LIBRARY: &[(&str, &str)] = modules!["actors" "assert" "files" "http" "io" "json" "lists" "maps" "math" "options" "results" "strings" "tcp" "time" "yaml"];

/// What has another name in Rust, as names there have no module.
fn name_in_rust(module: &str, name: Str) -> Str {
    match (module, name) {
        ("actors", "cast") => "send",
        ("actors", "call") => "ask",
        ("assert", "is_true") => "assert",
        ("assert", "equal") => "assert_equal",
        ("http", "as_json") => "json_write",
        ("http", "bind" | "accept" | "own" | "await" | "port_of") => syntax::keep(format!("tcp_{name}")),
        ("http", _) => syntax::keep(format!("http_{name}")),
        ("json", "parse") => "json_parse",
        ("json", "from") => "json_from",
        ("json", "write") => "json_write",
        ("json", "pretty") => "json_pretty",
        ("strings", "from") => "str",
        ("tcp", _) => syntax::keep(format!("tcp_{name}")),
        ("yaml", "parse") => "yaml_parse",
        ("yaml", "parse_all") => "yaml_parse_all",
        ("yaml", "write") => "yaml_write",
        _ => name,
    }
}

/// What makes a value has the name of a shape or type, and stands on its own like it.
/// So does `panic`, which ends an actor as `return` ends a function.
const SIGNATURES: &str = "
extern fn panic[A](message: A)
extern fn Some[A](value: A) Option[A]
extern fn Ok[A, B](value: A) Result[A, B]
extern fn Err[A, B](error: B) Result[A, B]
extern fn Decimal[A](number: A) Decimal
extern fn U8[A](number: A) U8
extern fn U16[A](number: A) U16
extern fn U32[A](number: A) U32
extern fn U64[A](number: A) U64
extern fn I8[A](number: A) I8
extern fn I16[A](number: A) I16
extern fn I32[A](number: A) I32
extern fn I64[A](number: A) I64
";

/// How one of them is used.
pub fn shown(name: &str) -> String {
    if name == "infinity" { return "infinity: Infinity".into() }
    let own = |l: &&str| l.strip_prefix("extern fn ").and_then(|l| l.strip_prefix(name)).is_some_and(|l| l.starts_with(['(', '[']));
    SIGNATURES.lines().find(own).map_or(name.into(), |l| l["extern ".len()..].into())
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
        Head::List => "lists",
        Head::Map => "maps",
        Head::Option => "options",
        Head::Result => "results",
        Head::File => "files",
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

pub fn is_library(name: &str) -> bool {
    LIBRARY.iter().any(|l| l.0 == name)
}

impl Checker {
    pub fn read_builtins(&mut self) -> HashMap<Str, Builtin> {
        let program: &'static syntax::Program = Box::leak(Box::new(syntax::parse(SIGNATURES).expect("the signatures")));
        program.body.iter().map(|n| {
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
        let f = Ref::new(Func { in_rust: Some(name_in_rust(m.name, f.name)), ..self.signature(f) });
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
            format!("`{name}` belongs to the modules {} and {last}: write `{last}.{name}`, for example", first.join(", "))
        })
    }

    /// Says that a name hides a module, if that explains a mistake.
    pub fn hides(&self, object: N, name: &str) -> String {
        let Syntax::Name(module) = object.kind else { return String::new() };
        match self.library(module).filter(|m| m.funcs.borrow().contains_key(name)) {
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
        if let (Some(part), [Arg::Node(n)]) = (part, &args[..]) {
            let mut e = self.value(n, Some(part));
            widen(&mut e, part);
            args = vec![Arg::Done(e)];
        }
        let names: Vec<Str> = b.params.iter().map(|p| p.0).collect();
        let wants: Vec<Ty> = b.params.iter().map(|p| p.1.fill(&b.types, &types)).collect();
        let Some(args) = self.args(name, &names, &wants, args, loc) else { return self.nothing(loc) };
        let first = args[0].ty.now();
        if first.is(Head::Invalid) { return self.nothing(loc) }
        if name == "Decimal" && first.head != Head::Text && !first.is_whole() {
            return self.report(loc, format!("Decimal takes a text or a whole number, not {first}"));
        }
        if Size::named(name).is_some() && !first.is_whole() { return self.report(loc, format!("{name} takes a whole number, not {first}")) }
        let ty = if name == "panic" { basic(Head::Never) } else { b.ret.fill(&b.types, &types) };
        Expr { loc, ty, kind: Kind::Builtin(name, args) }
    }

    /// Calls a function that is written in Rust, if its signature cannot say what it
    /// takes. Else it gives the arguments back.
    pub fn call_odd(&mut self, name: Str, mut args: Vec<Arg>, loc: Loc) -> Result<Expr, Vec<Arg>> {
        let made = |head, args| Ok(Expr { loc, ty: basic(head), kind: Kind::Builtin(name, args) });
        match (name, args.len()) {
            ("print", _) => {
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
            "json_from" | "json_write" | "json_pretty" | "yaml_write" => self.needs_data(loc, first),
            "assert_equal" => self.needs_equality(loc, first, "what `equal` looks at"),
            "to_int" => { first.fix(); }
            "round" if matches!(first.head, Head::Sized(_)) => { self.report(loc, format!("`round` works on numbers with a decimal point, not {first}")); }
            "round" => { first.fix(); }
            "sum" if ty.is_unknown() => { fits(ty, self.fresh_number()); }
            "contains" if first.head == Head::List => self.needs_equality(loc, first.args[0], "what `contains` looks for"),
            _ => {}
        }
    }

    fn needs_data(&mut self, loc: Loc, t: Ty) {
        self.later(move |c| {
            let Some(part) = no_data(t, &mut vec![]) else { return };
            let whole = if same_type(part, t) { String::new() } else { format!(", which is in {t}") };
            c.report(loc, format!("{part}{whole}, cannot be written as data").replacen(", cannot", if whole.is_empty() { " cannot" } else { ", cannot" }, 1));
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
fn no_data(t: Ty, seen: &mut Vec<Ref<TypeDef>>) -> Option<Ty> {
    let t = t.now();
    match t.head {
        Head::Function | Head::Address(_) | Head::File | Head::Infinity | Head::Result | Head::Down => return Some(t),
        Head::Map if !is_key(t.args[0]) => return Some(t),
        Head::Def(def) if !seen.contains(&def) => {
            seen.push(def);
            let fields = def.shapes.all().iter().flat_map(|s| &s.fields);
            if let Some(found) = fields.map(|f| f.ty.fill(&def.params, &t.args)).find_map(|f| no_data(f, seen)) { return Some(found) }
        }
        _ => {}
    }
    t.args.iter().find_map(|a| no_data(a, seen))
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
