//! `extern "libz.so.1" do ... end`: which functions of C a program calls, and with what. Whether that is
//! what the library has, nobody can know: C does not say.

use super::*;
use crate::rt::c::{Own, Function, Param, Way, What};

/// Their last values are any number of values, so they are called in another way.
const VARIADIC: &[&str] = &[
    "printf", "fprintf", "dprintf", "sprintf", "snprintf", "asprintf", "wprintf", "fwprintf", "swprintf", "scanf", "fscanf", "sscanf", "syslog", "open", "open64", "openat", "openat64",
    "fcntl", "fcntl64", "ioctl", "prctl", "syscall", "execl", "execlp", "execle", "semctl", "mq_open", "ptrace", "mremap",
    "curl_easy_setopt", "curl_easy_getinfo", "curl_multi_setopt", "curl_share_setopt", "sqlite3_config", "sqlite3_db_config", "sqlite3_mprintf", "sqlite3_snprintf", "sqlite3_log", "gzprintf",
];

const TYPES: &str = "What does is an integer, Float, F32, Bool, String, Bytes, and a `type` from an `extern`";

/// Whether a library is a file of the project or package, and not one that the system finds.
fn is_own(library: &str) -> bool { library.contains('/') && !library.starts_with('/') }

impl Checker<'_> {
    pub fn declare_c(&mut self, c: &'static syntax::C, loc: Loc) {
        let package = super::module::package_of(self.m.file);
        let package = package.rsplit('/').next().unwrap();
        if let Some(allowed) = &self.calls_c && !package.is_empty() && !allowed.iter().any(|a| a == package) {
            let all: Vec<String> = allowed.iter().map(|a| a.as_str()).chain([package]).map(|a| format!("\"{a}\"")).collect();
            self.report(loc, format!("the package `{package}` calls functions of C, which can do anything and take the whole program along. If you trust it, write `calls_c = [{}]` under `[package]` in the eciton.toml of the project", all.join(", ")));
        }
        let name = c.library;
        let is_own = is_own(name);
        if name.is_empty() || name.contains('\0') || is_own && name.split('/').any(|p| matches!(p, "" | "." | "..")) {
            self.report(loc, format!("`{name}` is no name of a C library. It is like `libz.so.1`, which the system finds, like `native/libx.so` in the folder of the project, or a whole path that begins with /"));
        }
        for (f, symbol) in &c.functions { self.c_function(c, f, symbol.unwrap_or(f.name)) }
    }

    fn c_function(&mut self, c: &'static syntax::C, f: &'static syntax::Fn, symbol: Str) {
        let (m, name) = (self.m, f.name);
        if !f.type_params.is_empty() {
            self.report(f.loc, format!("`{name}` is a function of C, which knows no open types"));
            return;
        }
        if symbol.is_empty() || symbol.contains('\0') { self.report(f.loc, format!("`{symbol}` is no name of a function in C")); }
        if VARIADIC.contains(&symbol) { self.report(f.loc, format!("`{symbol}` takes any number of values at its end, and Eciton cannot hand those to C: they can go another way than others. Take a function without that, or write a small one in C around it")); }
        let (mut params, mut takes, mut gives) = (vec![], vec![], vec![]);
        if let Some(t) = &f.ret {
            let (ret, ty) = self.c_type(name, Way::In, t, true);
            if ret.what != What::Nothing { gives.push(ty) }
            params.push(ret);
        }
        let ret = params.pop().unwrap_or(Param { name, way: Way::In, what: What::Nothing, is_option: false });
        for p in &f.params {
            let at = p.loc.unwrap_or(f.loc);
            let Some(t) = &p.ann else {
                self.report(at, format!("`{}` in `{name}` needs a type", p.name));
                continue;
            };
            if p.name != "_" && f.params.iter().take_while(|q| !std::ptr::eq(*q, p)).any(|q| q.name == p.name) { self.report(at, format!("two parameters are called `{}`", p.name)); }
            let (way, t) = match (t.name, &t.args[..]) {
                ("Out", [inner]) if t.module.is_none() => (Way::Out, inner),
                ("InOut", [inner]) if t.module.is_none() => (Way::InOut, inner),
                _ => (Way::In, t),
            };
            let (param, ty) = self.c_type(p.name, way, t, false);
            if way != Way::In { gives.push(ty) }
            // How many bytes there is room for.
            let ty = if way == Way::Out { basic(if ty.is(Head::Invalid) { Head::Invalid } else { Head::Int }) } else { ty };
            if param.is_given() {
                let v = new_var(p.name, ty, at, true);
                self.mark(at, p.name, Thing::Var(v));
                takes.push(v);
            }
            params.push(param);
        }
        let gives = match gives[..] { [] => basic(Head::Unit), [one] => one, _ => of(Head::Tuple, gives) };
        let own = is_own(c.library).then(|| {
            let home = super::module::package_of(m.file);
            let full = if home.is_empty() { c.library.to_string() } else { format!("{home}/{}", c.library) };
            Own { place: self.project.place(&full), data: self.project.assets.as_ref().map(|all| all.get(&full).copied()), full }
        });
        let made = Function { own, name, file: m.file, line: f.loc.line, library: c.library, symbol, runs: c.runs, params, ret };
        self.add_func(Func { params: takes, ret: gives, node: Some(f), in_c: Some(Ref::new(made)), ..new_func(name, m, f.loc) });
    }

    /// What a type is for C, and in Eciton.
    fn c_type(&mut self, name: Str, way: Way, t: &syntax::Type, is_result: bool) -> (Param, Ty) {
        if t.name == "F32" && t.module.is_none() && t.args.is_empty() { return (Param { name, way, what: What::Float, is_option: false }, basic(Head::Float)) }
        let ty = self.type_of(t, &[], t.loc).now();
        let is_option = ty.is(Head::Option);
        let mut inner = if is_option { ty.args[0].now() } else { ty };
        while let Some(def) = inner.def().filter(|d| d.is_new()) {
            let Some(s) = def.shapes.all().first() else { break };
            inner = s.fields[0].ty.fill(&def.params, &inner.args).now();
        }
        let what = match inner.head {
            Head::Int => What::Whole { bits: 64, signed: true },
            Head::Sized(s) => What::Whole { bits: s.bits, signed: s.signed },
            Head::Float => What::Double,
            Head::Bool => What::Bool,
            Head::Text => What::Text,
            Head::Bytes => What::Bytes,
            Head::Unit => What::Nothing,
            Head::Def(d) if d.is_pointer() => What::Pointer,
            Head::Invalid => return (Param { name, way, what: What::Nothing, is_option: false }, invalid()),
            _ => {
                let ty = self.report(t.loc, format!("{inner} does not go over to C. {TYPES}")).ty;
                return (Param { name, way, what: What::Nothing, is_option: false }, ty);
            }
        };
        let wrong = match what {
            What::Nothing if is_option || !is_result => Some("Void is only what a function gives that gives nothing".into()),
            What::Text | What::Bytes | What::Pointer if way == Way::In => None,
            What::Text => Some(format!("a string that C hands out this way has to be given back to C, and Eciton does not know how. Declare a type for it, like `type Text`, and take `{}[Option[Text]]`", if way == Way::Out { "Out" } else { "InOut" })),
            What::Pointer if !is_option => Some(format!("C may leave NULL there, above all if something went wrong: write `Option[{ty}]` in it")),
            What::Pointer => None,
            _ if is_option => Some(format!("{inner} is never NULL for C, so it cannot be missing. A String, Bytes and a `type` from an `extern` can, as they are pointers{}", if what == What::Bytes { ", but there has to be room for what C writes" } else { "" })),
            _ => None,
        };
        if let Some(why) = wrong { return (Param { name, way, what: What::Nothing, is_option: false }, self.report(t.loc, why).ty) }
        (Param { name, way, what, is_option }, ty)
    }
}
