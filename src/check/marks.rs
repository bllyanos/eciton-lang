//! What stands where in the source, for editors: every name that was looked up or
//! declared, and what could be written at a place.

use super::*;

/// Something with a name.
#[derive(Clone, Copy)]
pub enum Thing {
    Var(Ref<Var>),
    State(Ref<State>),
    Global(Ref<Global>, Ref<Module>),
    Func(Ref<Func>),
    Builtin(Str),
    BuiltinType(Str),
    Type(Ref<TypeDef>),
    Alias(Ref<Alias>),
    Shape(Ref<Shape>),
    Field(Ref<Field>, Ref<Shape>, Ty),
    Actor(Ref<Actor>),
    Handler(Ref<Handler>),
    Registry(Ref<Registry>),
    Module(Ref<Module>),
    Trait(Ref<Trait>),
    Annotation(Ref<Annotation>),
}

pub struct Mark {
    pub module: Ref<Module>,
    pub loc: Loc, // the name stands here or a bit further on
    pub name: Str,
    pub thing: Thing,
}

/// An editor writes one of these names where the cursor is. The checker then offers
/// what else could stand there. Some places only take names in one of the two forms.
pub const HERE: [&str; 2] = ["terium_is_here", "Tetramorium_is_here"];

pub fn is_here(name: &str) -> bool {
    HERE.contains(&name)
}

fn listed<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    items.iter().map(show).collect::<Vec<_>>().join(", ")
}

fn in_brackets(types: &[Ref<TypeParam>]) -> String {
    let show = |p: &Ref<TypeParam>| match &p.bounds[..] {
        [] => p.name.to_string(),
        bounds => format!("{}: {}", p.name, bounds.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(" + ")),
    };
    if types.is_empty() { String::new() } else { format!("[{}]", listed(types, show)) }
}

fn in_parens(params: &[Ref<Var>]) -> String {
    format!("({})", listed(params, |p| format!("{}: {}", p.name, p.ty)))
}

pub fn signature(f: &Func) -> String {
    let ret = if f.ret.is(Head::Unit) { String::new() } else { format!(" {}", f.ret) };
    format!("{}{}{}{ret}", f.name, in_brackets(&f.type_params), in_parens(&f.params))
}

fn shown(s: &Shape) -> String {
    if s.def.is_new() { return format!("{}({})", s.name, s.fields[0].ty) }
    let fields = listed(&s.fields, |f| format!("{}: {}", f.name, f.ty));
    if fields.is_empty() { s.name.into() } else { format!("{}({fields})", s.name) }
}

impl Thing {
    /// Its declaration, on one line or a few.
    pub fn show(&self) -> String {
        match self {
            Thing::Var(v) => format!("{}: {}", v.name, v.ty),
            Thing::State(s) => format!("state {}: {}", s.name, s.ty),
            Thing::Global(g, _) => g.ty.get().map_or(g.name.into(), |t| format!("{}: {t}", g.name)),
            Thing::Func(f) if f.in_rust == Some("print") => "fn print(values, ...)".into(),
            Thing::Func(f) if f.in_rust == Some("send") => "fn cast(to: Address[A], message, delay?) Address[A]".into(),
            Thing::Func(f) if f.in_rust == Some("ask") => "fn call(to: Address[A], message, limit?) reply".into(),
            Thing::Func(f) if f.in_rust == Some("address_as") => "fn as(address: Address, A) Option[Address[A]]".into(),
            Thing::Func(f) if f.of.is_some() => format!("fn {}", signature(f).replacen("[Self: ", "\0", 1).split_once('\0').map_or_else(|| signature(f), |(name, rest)| format!("{name}{}", rest.split_once(']').unwrap().1))),
            Thing::Func(f) => format!("fn {}", signature(f)),
            Thing::Builtin(name) => builtins::shown(name, false),
            Thing::BuiltinType(name) => builtins::shown(name, true),
            Thing::Type(d) => {
                let (name, types) = (d.name, in_brackets(&d.params));
                match (d.shapes.all(), d.form) {
                    (_, syntax::TypeForm::C) => format!("type {name}"),
                    ([s], syntax::TypeForm::Struct) => format!("struct {name}{types}{}", shown(s).trim_start_matches(name)),
                    ([s], syntax::TypeForm::New) => format!("newtype {name}{types} = {}", s.fields[0].ty),
                    (all, _) => format!("type {name}{types} ={}", all.iter().map(|s| format!("\n  | {}", shown(s))).collect::<String>()),
                }
            }
            Thing::Alias(a) => format!("alias {} = {}", a.node.name, a.node.to),
            Thing::Shape(s) if s.def.form == syntax::TypeForm::Shapes => format!("{}\n# a shape of {}", shown(s), s.def.name),
            Thing::Shape(s) => Thing::Type(s.def).show(),
            Thing::Field(f, _, ty) => format!("{}: {ty}", f.name),
            Thing::Actor(a) => {
                let lines = a.handlers.all().iter().filter(|h| !h.is_news || !a.module.is_library).map(|h| format!("\n  {}", Thing::Handler(*h).show())).collect::<String>();
                if a.is_protocol() { return format!("protocol {}{lines}", a.name) }
                format!("{} {}{}{lines}", if a.is_supervisor() { "supervisor" } else { "actor" }, a.name, in_parens(a.params.all()))
            }
            Thing::Handler(h) => format!("on {}{}", signature(&h.func), h.func.from().map_or(String::new(), |f| format!(" from {}", f.0))),
            Thing::Registry(r) => format!("registry {}: {}{}", r.name, r.holds.map_or("?", |a| a.name), if r.across { " across nodes" } else { "" }),
            Thing::Annotation(a) => format!("annotation {}{}", a.name, if a.params.all().is_empty() { String::new() } else { in_parens(a.params.all()) }),
            Thing::Module(m) => format!("module {}", m.name),
            Thing::Trait(t) => format!("trait {}{}", t.name, t.funcs().iter().map(|f| format!("\n  {}", Thing::Func(*f).show())).collect::<String>()),
        }
    }

    /// The comment that describes it.
    pub fn about(&self, used_in: Ref<Module>) -> String {
        match self {
            Thing::Builtin(name) => builtins::about(name, false),
            Thing::BuiltinType(name) => builtins::about(name, true),
            Thing::Module(m) => m.about(),
            // Only the first of several versions has the comment.
            Thing::Func(f) if f.of.is_none() => {
                let all = f.module.funcs.borrow().get(f.name).cloned().unwrap_or_default();
                all.iter().filter_map(|f| Some(f.module.comment(f.module.place(f.loc, f.name)?))).find(|a| !a.is_empty()).unwrap_or_default()
            }
            Thing::Handler(h) => {
                let own = self.declared(used_in).and_then(|(m, loc, name)| Some(m.comment(m.place(loc, name)?))).unwrap_or_default();
                let news = builtins::NEWS.iter().find(|n| n.0 == h.func.name && own.is_empty());
                news.map_or(own, |n| n.2.into())
            }
            _ => self.declared(used_in).and_then(|(m, loc, name)| Some(m.comment(m.place(loc, name)?))).unwrap_or_default(),
        }
    }

    /// Where it is declared: the module, a place shortly before the name, and the name.
    /// Variables and state are in the module they are used in.
    pub fn declared(&self, used_in: Ref<Module>) -> Option<(Ref<Module>, Loc, Str)> {
        Some(match self {
            Thing::Var(v) => (used_in, v.loc, v.name),
            Thing::State(s) => (used_in, s.loc, s.name),
            Thing::Global(g, m) => (*m, g.loc, g.name),
            Thing::Func(f) => (f.module, f.loc, f.name),
            Thing::Builtin(_) | Thing::BuiltinType(_) => return None,
            Thing::Type(d) => (d.module, d.loc, d.name),
            Thing::Alias(a) => (a.module, a.loc, a.node.name),
            Thing::Shape(s) => (s.def.module, s.starts(), s.name),
            Thing::Field(f, s, _) => (s.def.module, f.begins, f.name),
            Thing::Actor(a) => (a.module, a.loc, a.name),
            Thing::Handler(h) => (h.func.module, h.func.loc, h.func.name),
            Thing::Registry(r) => (r.module, r.loc, r.name),
            Thing::Module(m) => (*m, Loc { line: 1, col: 1 }, ""),
            Thing::Trait(t) => (t.module, t.loc, t.name),
            Thing::Annotation(a) => (a.module, a.loc, a.name),
        })
    }
}

impl Module {
    /// Where a name stands, looking from here on. Comments do not count.
    pub fn place(&self, from: Loc, name: &str) -> Option<Loc> {
        const FAR: usize = 200;
        if name.is_empty() { return Some(from) }
        for (i, line) in self.code.split('\n').enumerate().skip(from.line.checked_sub(1)? as usize).take(FAR) {
            let first = i + 1 == from.line as usize;
            let mut col = 1;
            let mut last = ' ';
            for (at, c) in line.char_indices() {
                let rest = &line[at..];
                if c == '#' && !rest.starts_with("#{") && (last.is_whitespace() || at == 0) { break }
                let is_part = |c: char| c.is_alphanumeric() || c == '_';
                let is_name = !is_part(last) && rest.strip_prefix(name).is_some_and(|after| !after.starts_with(is_part));
                if is_name && (!first || col >= from.col) { return Some(Loc { line: i as u32 + 1, col }) }
                last = c;
                col += c.len_utf16() as u32;
            }
        }
        None
    }

    /// The comment at the top of the file, if an empty line follows.
    pub fn about(&self) -> String {
        let lines: Vec<&str> = self.code.lines().take_while(|l| l.starts_with('#') && !l.starts_with("##")).collect();
        if !self.code.lines().nth(lines.len()).is_some_and(|l| l.trim().is_empty()) { return String::new() }
        lines.iter().map(|l| l[1..].strip_prefix(' ').unwrap_or(&l[1..])).collect::<Vec<_>>().join("\n")
    }

    /// The same for something that can stand in one line with others, which has none then.
    pub fn own_comment(&self, loc: Loc) -> String {
        let line = self.code.split('\n').nth((loc.line as usize).saturating_sub(1)).unwrap_or("");
        let before: String = line.chars().take((loc.col as usize).saturating_sub(1)).collect();
        if before.trim_matches(|c: char| c.is_whitespace() || c == '|').is_empty() { self.comment(loc) } else { String::new() }
    }

    /// The lines that start with `##` right above a declaration.
    pub fn comment(&self, loc: Loc) -> String {
        let above: Vec<&str> = self.code.split('\n').take((loc.line as usize).saturating_sub(1)).collect();
        let lines: Vec<&str> = above.iter().rev().map_while(|l| l.trim_start().strip_prefix("##")).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        lines.into_iter().rev().collect::<Vec<_>>().join("\n")
    }
}

impl Checker<'_> {
    pub fn mark(&self, loc: Loc, name: Str, thing: Thing) {
        if !self.m.file.is_empty() && name != "_" { self.marks.borrow_mut().push(Mark { module: self.m, loc, name, thing }) }
    }

    /// The name of a function stands in front of each of its versions.
    pub fn mark_versions(&self, f: &'static syntax::Fn, thing: Thing) {
        self.mark(f.loc, f.name, thing);
        if let [syntax::Node { kind: syntax::Kind::Versions(_, all), .. }] = &f.body[..] {
            for v in all { self.mark(v.loc, f.name, thing) }
        }
    }

    /// Offers everything a module has, or only what others may use.
    pub fn offer_module(&mut self, m: Ref<Module>, only_pub: bool) {
        let out = &mut self.offers;
        let mut add = |name: Str, is_pub: bool, thing| if is_pub || !only_pub { out.push((name, thing)) };
        for f in m.all_funcs.borrow().iter() { add(f.name, f.is_pub, Thing::Func(*f)) }
        for (name, g) in m.globals.borrow().iter() { add(name, g.is_pub, Thing::Global(*g, m)) }
        for (name, d) in m.types.borrow().iter() { add(name, d.is_pub, Thing::Type(*d)) }
        for (name, a) in m.aliases.borrow().iter() { add(name, a.node.is_pub, Thing::Alias(*a)) }
        for (name, s) in m.shapes.borrow().iter().filter(|(_, s)| s.def.form == syntax::TypeForm::Shapes) { add(name, s.def.is_pub, Thing::Shape(*s)) }
        for (name, t) in m.traits.borrow().iter() { add(name, t.is_pub, Thing::Trait(*t)) }
        if m.is_library && m.name == "time" { add("infinity", true, Thing::Builtin("infinity")) }
        for a in m.all_actors.borrow().iter() { add(a.name, a.is_pub, Thing::Actor(*a)) }
    }

    /// Offers every name that means something here.
    /// Everything with a name. What has the type that is wanted here comes first, and in an
    /// annotation nothing else fits.
    pub fn offer_names(&mut self) {
        let want = self.wanted.map(|t| t.now()).filter(|t| !matches!(t.head, Head::Open | Head::Invalid | Head::Param(_)));
        if self.is_note {
            self.words = Some(&[]);
            if let Some(t) = want { self.offer_values(t) }
            return;
        }
        self.offer_all_names();
        let Some(want) = want else { return };
        let gives = |thing: &Thing| match thing {
            Thing::Var(v) => Some(v.ty),
            Thing::State(s) => Some(s.ty),
            Thing::Global(g, _) => g.ty.get().copied(),
            Thing::Func(f) => Some(f.ret),
            Thing::Registry(r) => Some(basic(Head::Address(r.holds))),
            _ => None,
        };
        let is_address = |t: Ty| matches!(t.now().head, Head::Address(_));
        let same = |t: Ty| t.now().head == want.head || is_address(t) && is_address(want) || t.is_whole() && want.is_whole();
        self.likely = self.offers.iter().filter(|(_, thing)| gives(thing).is_some_and(same)).map(|o| o.0).collect();
        let before = self.offers.len();
        self.offer_values(want);
        self.words = None;
        self.likely.extend(self.offers[before..].iter().map(|o| o.0));
    }

    /// How a value of a type is written out.
    fn offer_values(&mut self, t: Ty) {
        self.words = Some(if t.is(Head::Bool) { &["true", "false"] } else { &[] });
        match t.now().head {
            Head::Def(def) => self.offers.extend(def.shapes.all().iter().map(|s| (s.name, Thing::Shape(*s)))),
            Head::Option => self.offers.extend(["Some", "None"].map(|n| (n, Thing::Builtin(n)))),
            Head::Result => self.offers.extend(["Ok", "Err"].map(|n| (n, Thing::Builtin(n)))),
            Head::Decimal => self.offers.push(("Decimal", Thing::Builtin("Decimal"))),
            Head::Sized(size) => {
                let name = syntax::keep(size.to_string());
                self.offers.push((name, Thing::Builtin(name)));
            }
            _ => {}
        }
    }

    /// What a pattern for a value of this type can start with.
    pub fn offer_shapes(&mut self, t: Ty) {
        if matches!(t.now().head, Head::Def(_) | Head::Option | Head::Result | Head::Bool) { self.offer_values(t) } else { self.offer_all_names() }
    }

    /// The types that can be written here. Those of the library need its import.
    pub fn offer_types(&mut self, params: &[Ref<TypeParam>]) {
        self.words = Some(&["fn"]);
        self.offers.extend(builtins::TYPES.iter().map(|n| (*n, Thing::BuiltinType(n))));
        self.offers.extend(params.iter().map(|p| (p.name, Thing::BuiltinType(p.name))));
        let imported: Vec<Ref<Module>> = self.m.imports.borrow().values().copied().collect();
        for m in imported.into_iter().chain([self.m]) {
            let seen = |is_pub: bool| is_pub || m == self.m;
            self.offers.extend(m.types.borrow().iter().filter(|(_, d)| seen(d.is_pub)).map(|(n, d)| (*n, Thing::Type(*d))));
            self.offers.extend(m.aliases.borrow().iter().filter(|(_, a)| seen(a.node.is_pub)).map(|(n, a)| (*n, Thing::Alias(*a))));
        }
    }

    /// What can stand in `Address[...]`.
    pub fn offer_actors(&mut self) {
        self.words = Some(&[]);
        let imported: Vec<Ref<Module>> = self.m.imports.borrow().values().copied().collect();
        for m in imported.into_iter().chain([self.m]) {
            self.offers.extend(m.actors.borrow().iter().filter(|(_, a)| a.is_pub || m == self.m).map(|(n, a)| (*n, Thing::Actor(*a))));
        }
    }

    pub fn offer_all_names(&mut self) {
        let vars: Vec<_> = self.b.scopes.iter().flat_map(|s| s.iter().filter(|(n, _)| !n.starts_with('(')).map(|(n, v)| (*n, Thing::Var(*v)))).collect();
        self.offers.extend(vars);
        if let Some(a) = self.b.actor.or(self.b.around) {
            self.offers.extend(a.params.all().iter().map(|p| (p.name, Thing::Var(*p))));
            if a.handles(self.b.f) { self.offers.extend(a.state.all().iter().map(|s| (s.name, Thing::State(*s)))) }
        }
        self.offer_module(self.m, false);
        let imported: Vec<_> = self.m.imports.borrow().values().flat_map(|m| m.traits.borrow().values().filter(|t| t.is_pub).map(|t| (t.name, Thing::Trait(*t))).collect::<Vec<_>>()).collect();
        self.offers.extend(imported);
        let registries: Vec<_> = self.own_registries().map(|r| (r.name, Thing::Registry(r))).collect();
        self.offers.extend(registries);
        self.offers.extend(self.m.imports.borrow().iter().map(|(name, m)| (*name, Thing::Module(*m))));
        self.offers.extend(self.modules.iter().filter(|m| m.is_library).map(|m| (m.name, Thing::Module(*m))));
        self.offers.extend(self.builtins.keys().map(|n| (*n, Thing::Builtin(n))));
    }

    pub fn offer_members(&mut self, t: Ty) {
        let Some(def) = t.def() else { return };
        let Some(shape) = def.shapes.all().first() else { return };
        for f in def.shared.all() { self.offers.push((f.name, Thing::Field(*f, *shape, f.ty.fill(&def.params, &t.now().args)))) }
    }

    pub fn offer_messages(&mut self, a: Ref<Actor>) {
        let fitting = a.handlers.all().iter().filter(|h| !h.is_news);
        self.offers.extend(fitting.map(|h| (h.func.name, Thing::Handler(*h))));
        self.words = Some(&[]);
    }
}
