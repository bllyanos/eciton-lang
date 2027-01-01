//! Annotations: what a program notes about its types, for others to read. `json.Name` is one.

use super::builtins::no_data;
use super::*;

/// The modules of the library with an annotation `Name`.
pub const FORMATS: [&str; 4] = ["json", "yaml", "sqlite", "csv"];

const NEEDS_NOTE: &str = "`note` needs the name of an annotation, as in `reflection.note(field, json.Name)`";

impl Checker<'_> {
    pub fn declare_annotation(&mut self, a: &'static syntax::Annotation, loc: Loc) {
        let m = self.m;
        if m.annotations.borrow().contains_key(a.name) {
            self.report(loc, format!("the annotation `{}` is declared twice", a.name));
            return;
        }
        let made = Ref::new(Annotation { name: a.name, module: m, is_pub: a.is_pub, loc, params: Later::new() });
        self.mark(loc, a.name, Thing::Annotation(made));
        m.annotations.borrow_mut().insert(a.name, made);
    }

    pub fn params_of_annotation(&mut self, a: &'static syntax::Annotation, loc: Loc) {
        let made = self.m.annotations.borrow().get(a.name).copied().filter(|m| m.loc == loc);
        if let Some(made) = made { made.params.set(self.params(a.name, loc, &a.params, &[], false)) }
    }

    /// Checks everything that is noted about a type.
    pub fn notes_on(&mut self, d: &'static syntax::TypeDecl, def: Ref<TypeDef>) {
        def.notes.set(self.notes(&d.notes));
        for (s, shape) in d.shapes.iter().zip(def.shapes.all()) {
            shape.notes.set(self.notes(&s.notes));
            for (f, field) in s.fields.iter().zip(&shape.fields) {
                field.notes.set(self.notes(&f.notes));
                self.rules_fit(&f.notes, &field.notes, Some(field.ty));
            }
            self.rules_fit(&s.notes, &shape.notes, None);
        }
        self.rules_fit(&d.notes, &def.notes, def.is_new().then(|| def.shapes.all()[0].fields[0].ty));
        for format in FORMATS { self.names_differ(format, def) }
    }

    fn notes(&mut self, all: &'static [syntax::Note]) -> Vec<Note> {
        let mut out: Vec<Note> = vec![];
        for n in all {
            let Some(of) = self.annotation(n) else { continue };
            self.mark(n.loc, n.name, Thing::Annotation(of));
            if out.iter().any(|o| o.of == of) { self.report(n.loc, format!("`@{}` stands here twice", of.name)); }
            let around = self.enter(Ref::new(new_func(of.name, self.m, n.loc)));
            let names: Vec<Str> = of.params.all().iter().map(|p| p.name).collect();
            let types: Vec<Ty> = of.params.all().iter().map(|p| p.ty).collect();
            self.is_note = true;
            let args = self.args(of.name, &names, &types, n.args.iter().map(|a| call::Arg::Node(a)).collect(), n.loc);
            self.is_note = false;
            self.leave(around);
            let Some(args) = args else { continue };
            if let Some(a) = args.iter().find(|a| !a.ty.is(Head::Invalid) && !is_written_out(a)) {
                self.report(a.loc, format!("`@{}` takes values that are written out here, and nothing that has to be worked out", of.name));
            }
            out.push(Note { of, args });
        }
        out
    }

    /// Checks that rules stand before something they can look at.
    fn rules_fit(&mut self, nodes: &'static [syntax::Note], notes: &Later<Vec<Note>>, t: Option<Ty>) {
        for n in notes.get().into_iter().flatten().filter(|n| is_rule(n)) {
            let name = n.of.name;
            let loc = nodes.iter().find(|a| a.name == name).map_or(n.of.loc, |a| a.loc);
            let Some(t) = t else {
                self.report(loc, format!("the rule `{name}` stands before a field or a newtype"));
                continue;
            };
            if name == "Pattern" { self.pattern_fits(&n.args[0]) }
            let mut inner = t.now();
            while let Some(next) = match inner.head {
                Head::Option => Some(inner.args[0]),
                Head::Def(def) if def.is_new() => def.shapes.all().first().map(|s| s.fields[0].ty.fill(&def.params, &inner.args)),
                _ => None,
            } { inner = next.now() }
            let has_text = matches!(inner.head, Head::Text);
            let fits = has_text || inner.is(Head::Invalid) || matches!(name, "Min" | "Max") && (inner.is_whole() || matches!(inner.head, Head::Float | Head::Decimal | Head::List | Head::Map | Head::Bytes));
            if !fits { self.report(loc, format!("the rule `{name}` looks at {}, not at {t}", if matches!(name, "Min" | "Max") { "numbers, strings, bytes, lists and maps" } else { "strings" })); }
        }
    }

    /// Checks that a rule in an `impl Rules` stands at a field that the type has.
    pub fn rule_fits(&mut self, validations: Ref<Module>, at: &Expr) {
        let of = validations.traits.borrow()["Rules"];
        let Some(target) = of.impls.borrow().iter().find(|i| i.funcs.all().contains(&self.b.f)).map(|i| i.target) else { return };
        let begin = |s: Str| s.find(['.', '[']).map(|end| &s[..end]);
        let name = match &at.kind {
            Kind::Text(s) => begin(s).unwrap_or(s),
            // As in "lines[#{i}]".
            Kind::Template(parts) => match parts.first().map(|p| &p.kind) { Some(Kind::Text(s)) => begin(s).unwrap_or(""), _ => "" },
            _ => "",
        };
        if name.is_empty() { return }
        let def = target.def().filter(|d| !d.is_new());
        let fields: Vec<Str> = def.iter().flat_map(|d| d.shapes.all()).flat_map(|s| &s.fields).map(|f| f.name).collect();
        if fields.is_empty() {
            self.report(at.loc, format!("{target} has no fields, so nothing can stand at `{name}`: write `Holds(...)` for all of it"));
        } else if !fields.contains(&name) {
            self.report(at.loc, format!("`{name}` is no field of {target}. It has {}", super::traits::listed(fields)));
        }
    }

    fn annotation(&mut self, n: &syntax::Note) -> Option<Ref<Annotation>> {
        let name = n.name;
        let find = |m: Ref<Module>| m.annotations.borrow().get(name).copied();
        let Some(module) = n.module else {
            let found = find(self.m);
            if is_here(name) {
                self.offers.extend(self.m.annotations.borrow().values().map(|a| (a.name, Thing::Annotation(*a))));
                self.offers.extend(self.modules.iter().filter(|m| m.annotations.borrow().values().any(|a| a.is_pub)).map(|m| (m.name, Thing::Module(*m))));
            }
            if found.is_none() {
                // Several have a `Name`, and JSON is what most programs mean.
                let home = self.modules.iter().copied().filter(|m| find(*m).is_some_and(|a| a.is_pub)).min_by_key(|m| FORMATS.iter().position(|f| *f == m.name));
                let hint = home.map_or(String::new(), |m| format!(": write `@{}.{name}`", m.name));
                self.report(n.loc, format!("there is no annotation called `{name}` here{hint}"));
            }
            return found;
        };
        let imported = self.m.imports.borrow().get(module).copied();
        let Some(m) = imported.or_else(|| self.library(module)) else {
            self.report(n.loc, format!("there is no module `{module}` here, so `@{module}.{name}` says nothing"));
            return None;
        };
        self.uses(m, module, n.loc);
        self.mark(n.loc, module, Thing::Module(m));
        if is_here(name) {
            for a in m.annotations.borrow().values().filter(|a| a.is_pub) { self.offers.push((a.name, Thing::Annotation(*a))) }
        }
        match find(m) {
            Some(a) if a.is_pub => return Some(a),
            Some(_) => { self.report(n.loc, format!("`@{name}` is private to module `{module}`")); }
            None => { self.report(n.loc, format!("module `{module}` has no annotation called `{name}`")); }
        }
        None
    }

    /// Two fields or shapes with one name in JSON could not be told apart.
    fn names_differ(&mut self, format: &str, def: Ref<TypeDef>) {
        let shapes = def.shapes.all();
        let mut lists = vec![shapes.iter().map(|s| (s.name, name_in(format, &s.notes))).collect::<Vec<_>>()];
        lists.extend(shapes.iter().map(|s| s.fields.iter().map(|f| (f.name, name_in(format, &f.notes))).collect()));
        for (i, list) in lists.iter().enumerate() {
            for (at, (name, noted)) in list.iter().enumerate() {
                let own = noted.unwrap_or(name);
                if i > 0 && def.form == syntax::TypeForm::Shapes && own == "type" {
                    self.report(def.loc, format!("`{name}` cannot be called `type` in `@{format}.Name`: that is where the name of the variant goes"));
                }
                if let Some((other, _)) = list[..at].iter().find(|(o, noted)| noted.unwrap_or(o) == own && (*o != *name)) {
                    self.report(def.loc, format!("`{other}` and `{name}` have the same name for `{format}`: `{own}`"));
                }
            }
        }
    }

    /// The name of a type where a value stands, for `reflection`.
    pub fn type_itself(&mut self, m: Option<Ref<Module>>, name: Str, loc: Loc) -> Expr {
        let params = self.b.f.type_params.clone();
        let t = self.type_in(m, &syntax::Type { loc, module: None, name, args: vec![] }, &params, loc);
        if t.is(Head::Invalid) { return self.nothing(loc) }
        Expr { loc, ty: of(Head::Type, vec![t]), kind: Kind::Nothing }
    }

    /// Only one shape has fields that everybody means by `fields`.
    pub fn has_fields(&mut self, loc: Loc, t: Ty) {
        self.later(move |c| {
            let why = match t.now().head {
                Head::Invalid | Head::Param(_) => return,
                Head::Def(def) if def.is_struct() => return,
                Head::Def(def) if !def.is_new() => format!("`{t}` has several variants, and each has its own fields: use `reflection.variants`"),
                _ => format!("`{t}` is no struct, so it has no fields"),
            };
            c.report(loc, why);
        });
    }

    pub fn note_of(&mut self, what: call::Arg, note: call::Arg, loc: Loc) -> Expr {
        let call::Arg::Node(node) = note else { return self.report(loc, NEEDS_NOTE) };
        let (module, name) = match &node.kind {
            syntax::Kind::Name(name) => (None, *name),
            syntax::Kind::Field(syntax::Node { kind: syntax::Kind::Name(module), .. }, name) => (Some(*module), *name),
            _ => return self.report(node.loc, NEEDS_NOTE),
        };
        let what = match what {
            call::Arg::Node(n) | call::Arg::Named(_, _, n) => {
                // The name of a type is one, and anything else is a value.
                let is_type = matches!(n.kind, syntax::Kind::Name(name) if syntax::is_upper(name));
                let open = self.fresh();
                self.value(n, is_type.then(|| of(Head::Type, vec![open])))
            }
            call::Arg::Done(e) => e,
        };
        let Some(a) = self.annotation(&syntax::Note { loc: node.loc, module, name, args: vec![] }) else { return self.nothing(loc) };
        self.mark(node.loc, name, Thing::Annotation(a));
        let fits = match what.ty.now().head {
            Head::Invalid => return self.nothing(loc),
            Head::Type => true,
            Head::Def(def) => def.module.is_library && def.module.name == "reflection",
            _ => false,
        };
        if !fits { return self.report(what.loc, format!("`note` looks at a type, or at a `Field` or `Variant` of `reflection`, not at {}", what.ty)) }
        let types: Vec<Ty> = a.params.all().iter().map(|p| p.ty).collect();
        let ty = match types[..] { [] => basic(Head::Unit), [one] => one, _ => of(Head::Tuple, types) };
        Expr { loc, ty: of(Head::Option, vec![ty]), kind: Kind::NoteOf(Box::new(what), a) }
    }

    /// Checks that data can be read into a type.
    pub fn needs_a_type(&mut self, loc: Loc, t: Ty) {
        self.b.to_read.push((t, loc));
        self.can_be_read(loc, t);
    }

    /// The same for the type of a value that is there, like `7`.
    pub fn can_be_read(&mut self, loc: Loc, t: Ty) {
        self.later(move |c| {
            let m = c.m;
            match &mut c.unread {
                Some(all) => all.push((m, loc, t)),
                None => c.reads_into(loc, t),
            }
        });
    }

    pub fn reads_into(&mut self, loc: Loc, t: Ty) {
        if t.is(Head::Invalid) { return }
        if let Some(part) = no_data(t, &mut vec![]) {
            let whole = if same_type(part, t) { String::new() } else { format!(", which is in {t},") };
            self.report(loc, format!("{part}{whole} cannot be read from data"));
            return;
        }
        each_type(t, &mut vec![], &mut |def| {
            for f in def.shapes.all().iter().flat_map(|s| &s.fields) {
                if f.default.get().is_some_and(|d| !d.ty.is(Head::Invalid) && !is_written_out(d)) {
                    self.report(loc, format!("`{}` in `{}` has a default value that is worked out each time, and reading can only use one that is written out. An Option is None where it is missing", f.name, def.name));
                }
            }
        });
    }
}

/// Calls f once for every declared type that values of a type can hold.
pub fn each_type(t: Ty, seen: &mut Vec<Ref<TypeDef>>, f: &mut dyn FnMut(Ref<TypeDef>)) {
    let t = t.now();
    t.args.iter().for_each(|a| each_type(a, seen, f));
    let Some(def) = t.def().filter(|d| !seen.contains(d)) else { return };
    seen.push(def);
    f(def);
    for x in def.shapes.all().iter().flat_map(|s| &s.fields) { each_type(x.ty, seen, f) }
}

/// Whether a value is known without running anything.
pub fn is_written_out(e: &Expr) -> bool {
    match &e.kind {
        Kind::Number(_) | Kind::Text(_) | Kind::Bytes(_) | Kind::Bool(_) | Kind::Nothing => true,
        Kind::Builtin(name, args) => (matches!(*name, "Some" | "None" | "Ok" | "Err" | "Decimal") || Size::named(name).is_some()) && args.iter().all(is_written_out),
        Kind::Make(_, parts) => parts.iter().all(|(_, v)| v.as_ref().is_some_and(is_written_out)),
        Kind::List(items, rest) => rest.is_none() && items.iter().all(is_written_out),
        Kind::Tuple(items) => items.iter().all(is_written_out),
        Kind::Map(items) => items.iter().all(|(k, v)| is_written_out(k) && is_written_out(v)),
        Kind::Unary(_, x) | Kind::Widen(x) => is_written_out(x),
        _ => false,
    }
}
