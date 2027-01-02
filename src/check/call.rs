//! Calls, values of declared types, and actors.

use super::*;

/// Still to be checked, or a value that is there already.
pub enum Arg {
    Node(N),
    /// With its name in front, which only the functions of `texts` take.
    Named(Str, Loc, N),
    Done(Expr),
}

pub fn nodes(list: &[N]) -> Vec<Arg> {
    list.iter().map(|n| Arg::Node(n)).collect()
}

fn is_lambda(n: N) -> bool {
    matches!(n.kind, Syntax::Lambda(..))
}

impl Checker<'_> {
    pub fn arg(&mut self, a: Arg, want: Option<Ty>) -> Expr {
        match a { Arg::Node(n) | Arg::Named(_, _, n) => self.value(n, want), Arg::Done(e) => e }
    }

    /// Looks at arguments that go nowhere, for mistakes of their own.
    fn drop_args(&mut self, args: Vec<Arg>) {
        for a in args { self.arg(a, None); }
    }

    /// The same for a call that has too few so far, if an editor wants to know what fits.
    fn drop_some(&mut self, args: Vec<Arg>, types: &[Ty]) {
        let is_open = args.iter().any(|a| matches!(a, Arg::Node(syntax::Node { kind: Syntax::Name(name), .. }) if is_here(name)));
        for (i, a) in args.into_iter().enumerate() { self.arg(a, types.get(i).copied().filter(|_| is_open)); }
    }

    /// Gives the type parameters of a function new variables, which its arguments then
    /// settle.
    pub fn instance(&mut self, f: Ref<Func>, loc: Loc) -> Vec<Ty> {
        f.type_params.iter().map(|p| {
            let (t, p) = (self.fresh(), *p);
            if !p.bounds.is_empty() {
                self.later(move |c| for b in p.bounds.iter().filter(|b| !t.can(**b)) {
                    c.report(loc, match b {
                        Ability::Has(of) => format!("`{}` does not work with {t}: {}", f.full_name(), no_impl(t, *of).unwrap_or_default()),
                        _ => format!("`{}` needs a type that can {}, and {t} cannot", f.name, b.does()),
                    });
                });
            }
            t
        }).collect()
    }

    /// Checks arguments in order, but functions without a name last: what they get
    /// depends on the others.
    pub fn args(&mut self, name: &str, params: &[Str], types: &[Ty], args: Vec<Arg>, loc: Loc) -> Option<Vec<Expr>> {
        if args.len() != params.len() {
            let n = args.len();
            self.drop_some(args, types);
            self.report(loc, format!("`{name}` takes {}, got {n}", counted(params.len(), "argument")));
            return None;
        }
        let mut out: Vec<Option<Expr>> = args.iter().map(|_| None).collect();
        let (last, first): (Vec<_>, Vec<_>) = args.into_iter().enumerate().partition(|(_, a)| matches!(a, Arg::Node(n) if is_lambda(n)));
        for (i, a) in first.into_iter().chain(last) {
            let e = self.arg(a, Some(types[i]));
            out[i] = Some(self.fit(e, types[i], &format!("`{}` in `{name}`", params[i])));
        }
        out.into_iter().collect()
    }

    /// A pattern that is written out is looked at now, and not when it is used.
    pub fn pattern_fits(&mut self, e: &Expr) {
        if let Kind::Text(s) = e.kind && let Err(why) = crate::rt::regex::Regex::new(s) { self.report(e.loc, crate::rt::regex::shown(s, why)); }
    }

    pub fn call(&mut self, callee: N, args: Vec<Arg>, loc: Loc, want: Option<Ty>) -> Expr {
        let (m, name) = match &callee.kind {
            Syntax::Name(name) if self.b.find(name).is_none() && self.of_actor(name).is_none() => (None, *name),
            Syntax::Field(object, name) if let Some(m) = self.space(object) => (Some(m), *name),
            _ => {
                let f = self.value(callee, None);
                return self.call_value(f, args, loc);
            }
        };
        self.call_named(m, name, args, loc, want)
    }

    /// Calls something outside functions. m is the module in front of it.
    pub fn call_named(&mut self, m: Option<Ref<Module>>, name: Str, args: Vec<Arg>, loc: Loc, want: Option<Ty>) -> Expr {
        let within = m.unwrap_or(self.m);
        let all = within.funcs.borrow().get(name).cloned();
        if m.is_some_and(|m| m.texts.is_some()) && let Some(all) = &all { return self.call_text(all[0], args, loc) }
        if let Some(all) = all {
            let found = all.iter().find(|f| f.params.len() == args.len() || f.in_rust == Some("print"));
            if found.is_none() && all.len() > 1 {
                let takes: Vec<String> = all.iter().map(|f| f.params.len().to_string()).collect();
                let n = args.len();
                let wants: Vec<Ty> = all.iter().find(|f| f.params.len() > n).map_or(vec![], |f| {
                    let types = self.instance(*f, loc);
                    f.params.iter().map(|p| p.ty.fill(&f.type_params, &types)).collect()
                });
                self.drop_some(args, &wants);
                return self.report(loc, format!("`{name}` takes {} arguments, got {n}", takes.join(" or ")));
            }
            let f = *found.unwrap_or(&all[0]);
            if let Some(m) = m.filter(|_| !f.is_pub) { return self.report(loc, format!("`{name}` is private to module `{}`", m.name)) }
            self.mark(loc, name, Thing::Func(f));
            self.b.f.calls.borrow_mut().insert(f);
            let mut args = args;
            if let Some(name) = f.in_rust {
                args = match self.call_odd(name, args, loc) { Ok(e) => return e, Err(args) => args };
            }
            let types = self.instance(f, loc);
            let names: Vec<Str> = f.params.iter().map(|p| p.name).collect();
            let wants: Vec<Ty> = f.params.iter().map(|p| p.ty.fill(&f.type_params, &types)).collect();
            let before = self.errors.len();
            let args = self.args(name, &names, &wants, args, loc);
            if self.errors.len() > before { types.iter().for_each(|t| t.give_up()) }
            let Some(mut args) = args else { return self.nothing(loc) };
            if within.is_library && within.name == "regex" && let Some(i) = names.iter().position(|n| *n == "pattern") { self.pattern_fits(&args[i]) }
            // The runtime also wants to know who says it, and first of all what has any type.
            if within.is_library && within.name == "log" {
                args.reverse();
                args.push(Expr { loc, ty: basic(Head::Text), kind: Kind::Text(self.m.name) });
            }
            let ty = f.ret.fill(&f.type_params, &types);
            if within.is_library && within.name == "assets" { return self.asset(name, &args[0], ty, loc) }
            if within.is_library && matches!(within.name, "lists" | "maps") {
                // A map that is given was looked at where it was made.
                if ty.is(Head::Map) && !args.iter().any(|a| a.ty.is(Head::Map)) { self.needs_equality(loc, ty.now().args[0], "a key") }
                if name == "unique" { self.needs_equality(loc, ty.now().args[0], "what `unique` compares") }
            }
            if matches!(name, "read" | "parse") && within.is_library && within.name == "args" {
                self.needs_a_type(loc, ty.now().args[0]);
                self.has_fields(loc, ty.now().args[0]);
            }
            if within.is_library && within.name == "csv" && matches!(name, "read" | "build" | "fold" | "write" | "header" | "cells") {
                if matches!(name, "read" | "build" | "fold") { self.needs_a_type(loc, types[0]) }
                self.needs_a_row(loc, types[0]);
            }
            if within.is_library && within.name == "jobs" && name == "queue" { self.needs_a_type(loc, ty.now().args[0].now().args[0]) }
            if within.is_library && within.name == "topics" && matches!(name, "topic" | "across_nodes") { self.needs_a_topic(loc, ty) }
            if within.is_library && within.name == "kv" {
                match (name, &args[..]) {
                    ("store", _) => self.needs_a_store(loc, ty.now().args[0]),
                    ("list", [store, prefix]) | ("watch", [store, prefix, _]) => self.needs_a_prefix(prefix.loc, store.ty, prefix.ty),
                    _ => {}
                }
            }
            if within.is_library && within.name == "openapi" && let Some(i) = names.iter().position(|n| *n == "example") { self.can_be_read(loc, args[i].ty) }
            if matches!(name, "json" | "form") && within.is_library && within.name == "validations" { self.needs_a_type(loc, ty.now().args[0]) }
            let Some(name) = f.in_rust else { return Expr { loc, ty, kind: Kind::Call(f, types, args) } };
            if args.iter().any(|a| a.ty.is(Head::Invalid)) { return self.nothing(loc) }
            self.look_closer(name, &args, ty, loc);
            if name == "system_exit" { return Expr { loc, ty: basic(Head::Never), kind: Kind::Builtin(name, args) } }
            return Expr { loc, ty, kind: Kind::Builtin(name, args) };
        }
        if within.globals.borrow().contains_key(name) {
            let f = self.named(m, name, loc, None);
            return self.call_value(f, args, loc);
        }
        if syntax::is_upper(name) {
            match self.shape_in(m, name, loc) {
                Ok(Some(shape)) => return self.make(shape, args, loc, want),
                Err(e) => return e,
                Ok(None) => {}
            }
        }
        if let Some(m) = m.filter(|_| is_here(name)) { self.offer_module(m, true) }
        if let Some(m) = m { return self.missing(m, name, loc) }
        if let Some(r) = self.registry(name) { return self.address_at(r, args, loc) }
        if self.is_builtin(name) { return self.builtin(name, args, loc, want) }
        self.drop_args(args);
        self.undefined(name, loc)
    }

    /// Calls a function of `texts`. The values in a text have names, as each language has them in another order.
    fn call_text(&mut self, f: Ref<Func>, args: Vec<Arg>, loc: Loc) -> Expr {
        self.mark(loc, f.name, Thing::Func(f));
        let shown = |names: &mut dyn Iterator<Item = &Ref<Var>>| names.map(|p| format!("{}: ...", p.name)).collect::<Vec<_>>().join(", ");
        if !f.is_pub { return { self.drop_args(args); self.report(loc, format!("`{}` is private to module `texts`", f.name)) } }
        self.b.f.calls.borrow_mut().insert(f);
        let mut parts: Vec<Option<Expr>> = f.params.iter().map(|_| None).collect();
        let mut is_fine = true;
        for (i, a) in args.into_iter().enumerate() {
            let (at, name) = match a { Arg::Named(name, at, _) => (at, Some(name)), _ => (loc, None) };
            let place = match name { Some(name) => f.params.iter().position(|p| p.name == name), None => (i == 0 && !f.params.is_empty()).then_some(0) };
            let Some(place) = place.filter(|p| parts[*p].is_none()) else {
                self.arg(a, None);
                is_fine = false;
                self.report(at, match name {
                    Some(name) if place.is_some() => format!("`{name}` is given twice"),
                    Some(name) if f.params.len() < 2 => format!("the text `{}` has no `{{{name}}}`", f.name),
                    Some(name) => format!("the text `{}` has no `{{{name}}}`, only {}", f.name, f.params[1..].iter().map(|p| quoted(p.name)).collect::<Vec<_>>().join(", ")),
                    None if f.params.len() < 2 => format!("`{}` takes only a locale, as there are no values in this text", f.name),
                    None => format!("the values in a text are given by name: `texts.{}(locale, {})`", f.name, shown(&mut f.params[1..].iter())),
                });
                continue;
            };
            let e = self.arg(a, Some(f.params[place].ty));
            parts[place] = Some(self.fit(e, f.params[place].ty, &format!("`{}` in `{}`", f.params[place].name, f.name)));
        }
        if !is_fine { return self.nothing(loc) }
        let mut missing = f.params.iter().zip(&parts).filter(|(_, e)| e.is_none()).map(|(p, _)| p).peekable();
        if missing.peek().is_some() { return self.report(loc, format!("`{}` is missing `{}`", f.name, shown(&mut missing))) }
        Expr { loc, ty: f.ret, kind: Kind::Call(f, vec![], parts.into_iter().flatten().collect()) }
    }

    pub fn call_value(&mut self, f: Expr, args: Vec<Arg>, loc: Loc) -> Expr {
        if f.ty.is_unknown() {
            let types = (0..=args.len()).map(|_| self.fresh()).collect();
            fits(f.ty, of(Head::Function, types));
        }
        let t = f.ty.now();
        if t.head != Head::Function {
            self.drop_args(args);
            return if t.is_silent() { f } else { self.report(loc, format!("this is {t}, and not a function")) };
        }
        let (ret, types) = t.args.split_last().unwrap();
        const NAMES: [&str; 9] = [
            "argument 1", "argument 2", "argument 3", "argument 4", "argument 5", "argument 6", "argument 7", "argument 8", "a later argument",
        ];
        let names: Vec<Str> = (0..types.len()).map(|i| NAMES[i.min(8)]).collect();
        let name = if let Kind::Var(v) = f.kind { v.name } else { "this function" };
        let Some(args) = self.args(name, &names, types, args, loc) else { return self.nothing(loc) };
        Expr { loc, ty: ret, kind: Kind::CallValue(Box::new(f), args) }
    }

    pub fn method_call(&mut self, n: N, want: Option<Ty>) -> Expr {
        let Syntax::MethodCall(object, name, list) = &n.kind else { unreachable!() };
        let loc = n.loc;
        if let Some(m) = self.space(object) { return self.call_named(Some(m), name, nodes(list), loc, want) }
        let node = object;
        let object = self.known(node);
        let t = object.ty.now();
        if t.is_silent() { return object }
        if is_here(name) { self.offer_members(t) }
        let is_field = t.def().is_some_and(|d| d.shared.all().iter().any(|f| f.name == *name));
        if let Some(of) = self.trait_with(name).filter(|_| !is_field) {
            return self.report(loc, format!("{t} has no method `{name}`. It belongs to a trait: write `{}.{name}(...)`", of.name));
        }
        if let Some(def) = t.def().filter(|d| !d.module.is_library) {
            if def.shared.all().iter().any(|f| f.name == *name) {
                let f = self.field_of(object, name, loc);
                return self.call_value(f, nodes(list), loc);
            }
            let hidden = self.hides(node, name);
            let hint = if !hidden.is_empty() { hidden } else if self.m.funcs.borrow().contains_key(name) { format!(". Functions stand on their own: write `{name}(...)`") } else { builtins::did_you_mean(name, "", def.shared.all().iter().map(|f| f.name)) };
            return self.report(loc, format!("{} has no method `{name}`{hint}", def.name));
        }
        let hint = if let Head::Address(_) = t.head && syntax::is_upper(name) {
            format!(". It is a message: `call {name}(...) on` it waits for the reply, and `cast` does not")
        } else {
            Some(self.hides(node, name)).filter(|h| !h.is_empty()).or_else(|| self.in_library(t, name)).unwrap_or_default()
        };
        for a in list { self.value(a, None); }
        self.report(loc, format!("{t} has no method `{name}`{hint}"))
    }

    // ---- values of declared types

    fn types_for(&mut self, def: Ref<TypeDef>, want: Option<Ty>) -> Vec<Ty> {
        let types: Vec<Ty> = def.params.iter().map(|_| self.fresh()).collect();
        if let Some(want) = want.filter(|w| w.is(Head::Def(def)) && !w.has_open()) {
            // Numbers in the source take the type that is wanted, like Box[Float].
            for (t, w) in types.iter().zip(&want.now().args).filter(|(_, w)| w.is_wide()) { fits(t, w); }
        }
        types
    }

    /// A value whose parts are given in order, or not at all.
    pub fn make(&mut self, shape: Ref<Shape>, args: Vec<Arg>, loc: Loc, want: Option<Ty>) -> Expr {
        self.mark(loc, shape.name, Thing::Shape(shape));
        let def = shape.def;
        if !def.is_new() && (args.is_empty() || !shape.goes_in_order()) && !shape.fields.is_empty() && (!args.is_empty() || shape.fields.iter().any(|f| f.node.is_none())) {
            self.drop_args(args);
            return self.report(loc, format!("the fields of `{}` are given by name, like `{}`", shape.name, pattern::like(shape, "...")));
        }
        let types = self.types_for(def, want);
        let ty = of(Head::Def(def), types.clone());
        if !def.is_new() && args.is_empty() { return self.with_defaults(shape, vec![], ty, loc) }
        // Fields at the end that have a default can be left out.
        let given = if args.len() < shape.fields.len() && shape.fields[args.len()..].iter().all(|f| f.node.is_some()) { args.len() } else { shape.fields.len() };
        let names: Vec<Str> = shape.fields[..given].iter().map(|f| f.name).collect();
        let wants: Vec<Ty> = shape.fields[..given].iter().map(|f| f.ty.fill(&def.params, &types)).collect();
        let Some(args) = self.args(shape.name, &names, &wants, args, loc) else { return self.nothing(loc) };
        self.with_defaults(shape, args.into_iter().map(Some).enumerate().collect(), ty, loc)
    }

    fn with_defaults(&mut self, shape: Ref<Shape>, mut parts: Vec<(usize, Option<Expr>)>, ty: Ty, loc: Loc) -> Expr {
        if shape.def.is_caller() { return self.report(loc, "nobody writes a Caller: it comes from `from`, as in `on Take() Int from caller do`") }
        if shape.def.is_topic() && !self.m.is_library { return self.report(loc, "nobody writes a Topic: it comes from `topics.topic` or `topics.across_nodes`") }
        if shape.def.is_table() { return self.report(loc, format!("nobody writes a {0}: it comes from `tables.{1}`", shape.name, if shape.name == "View" { "view" } else { "new" })) }
        let left: Vec<usize> = (0..shape.fields.len()).filter(|i| parts.iter().all(|p| p.0 != *i)).collect();
        let missing: Vec<String> = left.iter().map(|i| shape.fields[*i]).filter(|f| f.node.is_none()).map(|f| quoted(f.name)).collect();
        if !missing.is_empty() { return self.report(loc, format!("{} is missing {}", shape.name, missing.join(", "))) }
        if shape.name == "At" && shape.def.module.is_library && let Some((_, Some(at))) = parts.iter().find(|p| p.0 == 0) { self.rule_fits(shape.def.module, at) }
        if !left.is_empty() { self.b.f.calls.borrow_mut().insert(shape.def.defaults); }
        parts.extend(left.into_iter().map(|i| (i, None)));
        Expr { loc, ty, kind: Kind::Make(shape, parts) }
    }

    /// `module.name(a: 1)`, where something can go in front.
    pub fn call_by_name(&mut self, m: Ref<Module>, name: Str, before: Option<N>, args: &'static [syntax::Arg], loc: Loc, want: Option<Ty>) -> Expr {
        if m.texts.is_none() {
            if let Some(n) = before { self.value(n, None); return self.report(loc, format!("nothing can be piped into `{name}`, as its parts are given by name")) }
            return self.construct(Some(m), name, args, loc, want);
        }
        let named = args.iter().map(|a| a.name.map_or(Arg::Node(a.value), |name| Arg::Named(name, a.loc, a.value)));
        self.call_named(Some(m), name, before.map(Arg::Node).into_iter().chain(named).collect(), loc, want)
    }

    pub fn construct(&mut self, m: Option<Ref<Module>>, name: Str, args: &'static [syntax::Arg], loc: Loc, want: Option<Ty>) -> Expr {
        let bad = |c: &mut Self, message: String| {
            for a in args { c.value(a.value, None); }
            c.report(loc, message)
        };
        let shape = match self.shape_in(m, name, loc) {
            Ok(Some(shape)) => shape,
            Err(e) => {
                for a in args { self.value(a.value, None); }
                return e;
            }
            Ok(None) => {
                let is_func = m.unwrap_or(self.m).funcs.borrow().contains_key(name) || self.is_builtin(name);
                return bad(self, if is_func { format!("`{name}` takes its arguments by position") } else { format!("`{name}` is not a declared type") });
            }
        };
        self.mark(loc, name, Thing::Shape(shape));
        let def = shape.def;
        if args.iter().any(|a| a.name.is_some_and(is_here)) {
            let is_free = |f: &&Ref<Field>| !args.iter().any(|a| a.name == Some(f.name));
            self.offers.extend(shape.fields.iter().filter(is_free).map(|f| (f.name, Thing::Field(*f, shape, f.ty))));
        }
        let like = pattern::like(shape, "...");
        if def.is_new() { return bad(self, format!("`{name}` wraps one value: write `{like}`")) }
        if args.iter().any(|a| a.name.is_none()) { return bad(self, format!("the fields of `{name}` are given by name, like `{like}`")) }
        let types = self.types_for(def, want);
        let mut parts: Vec<(usize, Option<Expr>)> = vec![];
        for a in args.iter().filter(|a| !is_lambda(a.value)).chain(args.iter().filter(|a| is_lambda(a.value))) {
            let (own, at) = (a.name.unwrap(), a.value.loc);
            let Some(i) = shape.field(own) else {
                self.no_field(at, name, own, shape.fields.iter().map(|f| f.name).collect());
                self.value(a.value, None);
                continue;
            };
            self.mark(a.loc, own, Thing::Field(shape.fields[i], shape, shape.fields[i].ty.fill(&def.params, &types)));
            if parts.iter().any(|p| p.0 == i) { self.report(at, format!("`{own}` is given twice")); }
            parts.push((i, Some(self.fitting(a.value, shape.fields[i].ty.fill(&def.params, &types), &quoted(own)))));
        }
        self.with_defaults(shape, parts, of(Head::Def(def), types), loc)
    }

    // ---- actors

    pub fn address_at(&mut self, r: Ref<Registry>, args: Vec<Arg>, loc: Loc) -> Expr {
        self.mark(loc, r.name, Thing::Registry(r));
        match self.args(r.name, &["name"], &[basic(Head::Text)], args, loc) {
            Some(mut args) => Expr { loc, ty: basic(Head::Address(r.holds)), kind: Kind::Address(r, Box::new(args.remove(0))) },
            None => self.nothing(loc),
        }
    }

    /// What leads to an actor.
    pub fn address(&mut self, n: N, does: &str) -> Expr {
        let e = self.known(n);
        self.leads_to(e, does)
    }

    pub fn leads_to(&mut self, e: Expr, does: &str) -> Expr {
        match e.ty.head() {
            Head::Address(_) | Head::Invalid | Head::Never => e,
            Head::Text => {
                let ask = self.ask_registry();
                self.report(e.loc, format!("a String is no address. {ask}"))
            }
            _ => self.report(e.loc, format!("{does} actors, not {}", e.ty)),
        }
    }

    /// `actors.as(who, Guest)`, which knows more about an address if it is one of those.
    pub fn leads_to_kind(&mut self, who: Expr, kind: Arg, loc: Loc) -> Expr {
        let Arg::Node(kind) = kind else { return self.report(loc, "`as` needs the name of an actor or a protocol") };
        let named = match kind.kind {
            Syntax::Name(name) => Some((None, name)),
            Syntax::Field(object, name) => self.space(object).map(|m| (Some(m), name)),
            _ => None,
        };
        let found = match named {
            None => None,
            Some((m, name)) => match self.actor_called(m, name, kind.loc) {
                Ok(a) => a.map(|a| (a, name, m)),
                Err(e) => return e,
            },
        };
        let Some((actor, name, m)) = found else { return self.report(kind.loc, "`as` needs the name of an actor or a protocol") };
        if m.is_none() { self.uses(actor.module, name, kind.loc) }
        self.mark(kind.loc, name, Thing::Actor(actor));
        if let Some(m) = m.filter(|_| !actor.is_pub) { return self.report(kind.loc, format!("`{name}` is private to module `{}`", m.name)) }
        if who.ty.is(Head::Invalid) { return self.nothing(loc) }
        if let Head::Address(Some(a)) = who.ty.head() && !a.is_protocol() && a != actor {
            let why = if actor.is_protocol() { lacks(a, actor) } else { Some(format!("It always leads to {}", a.name)) };
            if let Some(why) = why { return self.report(loc, format!("this {} is never one of {name}. {why}", who.ty)) }
        }
        Expr { loc, ty: of(Head::Option, vec![basic(Head::Address(Some(actor)))]), kind: Kind::LeadsTo(Box::new(who), actor) }
    }

    pub fn duration(&mut self, n: N) -> Expr {
        let e = self.value(n, None);
        self.time(e)
    }

    pub fn time(&mut self, e: Expr) -> Expr {
        if e.ty.is(Head::Infinity) || fits(basic(Head::Int), e.ty) { return e }
        self.report(e.loc, format!("a time is an integer, in milliseconds, not {}", e.ty))
    }

    /// A message that is sent, or one that waits for its reply.
    pub fn message(&mut self, loc: Loc, target: N, message: N, time: Option<N>, waits: bool, gives: bool) -> Expr {
        // An editor offers addresses first, where one stands after `on`.
        let is_open = matches!(target.kind, Syntax::Name(name) if is_here(name));
        let to = if is_open { self.value(target, Some(basic(Head::Address(None)))) } else { self.known(target) };
        self.send_to(loc, to, message, time.map(Arg::Node), waits, gives)
    }

    /// The same, once it is known where it goes. A message can also give its address
    /// back, for the next one, if it is sent with a function.
    pub fn send_to(&mut self, loc: Loc, to: Expr, message: N, time: Option<Arg>, waits: bool, gives: bool) -> Expr {
        let to = self.leads_to(to, "messages go to");
        let (name, args) = match &message.kind {
            Syntax::Name(name) => (*name, vec![]),
            Syntax::Call(syntax::Node { kind: Syntax::Name(name), .. }, args) => (*name, nodes(args)),
            Syntax::Construct(name, _) => return self.report(message.loc, format!("what a message carries is given in order: {name}(...)")),
            _ => ("", vec![]),
        };
        let actor = match to.ty.head() {
            Head::Address(Some(a)) => a,
            Head::Address(None) => {
                return self.report(loc, "this can be any actor, so nobody can say what it accepts. Compare it with an address you know");
            }
            _ => {
                self.drop_args(args);
                return to;
            }
        };
        let own = actor.name;
        if is_here(name) { self.offer_messages(actor) }
        if actor.is_supervisor() { return self.report(loc, format!("{own} is a supervisor and takes no messages. Send them to its children")) }
        let accepts: Vec<Str> = actor.handlers.all().iter().filter(|h| !h.is_news).map(|h| h.func.name).collect();
        let all = if accepts.is_empty() { "It accepts no messages".into() } else { format!("It accepts {}", accepts.join(", ")) };
        if !syntax::is_upper(name) {
            return self.report(loc, format!("write the message to {own} where it is sent, so it can be checked. {all}"));
        }
        let is_own = self.m.is_library && !matches!(name, "Down" | "Start");
        let named = || actor.handlers.all().iter().enumerate().filter(|(_, h)| (!h.is_news || is_own) && h.func.name == name);
        let found = named().find(|(_, h)| h.func.params.len() == args.len()).or(named().next());
        if named().count() > 1 && found.is_some_and(|(_, h)| h.func.params.len() != args.len()) {
            let takes: Vec<String> = named().map(|(_, h)| h.func.params.len().to_string()).collect();
            let n = args.len();
            self.drop_args(args);
            return self.report(loc, format!("{name} carries {} values, got {n}", takes.join(" or ")));
        }
        let Some((handler, h)) = found else {
            self.drop_args(args);
            if name == "Start" && actor.handlers.all().iter().any(|h| h.func.name == "Start") {
                return self.report(loc, format!("nobody sends Start: `on Start` of {own} runs by itself when it starts. {all}"));
            }
            return self.report(loc, format!("{own} does not accept {name}. {all}"));
        };
        self.mark(message.loc, name, Thing::Handler(*h));
        let names: Vec<Str> = h.func.params.iter().map(|p| p.name).collect();
        let open = self.instance(h.func, loc);
        let types: Vec<Ty> = h.func.params.iter().map(|p| p.ty.fill(&h.func.type_params, &open)).collect();
        let before = self.errors.len();
        let args = self.args(name, &names, &types, args, loc);
        if self.errors.len() > before { open.iter().for_each(|t| t.give_up()) }
        let Some(args) = args else { return self.nothing(loc) };
        if actor.module.is_library && actor.module.name == "sqlite" && !open.is_empty() {
            if name != "Run" { self.needs_a_type(loc, open[0]) }
            if args.len() == 2 { self.needs_data(loc, open[open.len() - 1]) }
        }
        let time = time.map(|t| {
            let t = self.arg(t, None);
            Box::new(self.time(t))
        });
        let ty = if gives { to.ty } else { basic(Head::Unit) };
        let ret = h.func.ret.fill(&h.func.type_params, &open);
        let message = Message { to: Box::new(to), actor, handler, types: open, args, time };
        if waits {
            Expr { loc, ty: ret, kind: Kind::Ask(message) }
        } else {
            Expr { loc, ty, kind: Kind::Send(message) }
        }
    }

    pub fn spawn(&mut self, loc: Loc, value: N, address: Option<N>, under: Option<N>, unless_taken: bool) -> Expr {
        let found = match self.actor_in(value) {
            Ok(found) => found,
            Err(e) => return e,
        };
        if found.is_none() {
            if let Syntax::Name(name) = value.kind {
                if self.m.actors.borrow().contains_key(name) { return self.report(loc, format!("`{name}` is started with its arguments: {name}()")) }
            }
            let e = self.value(value, None);
            return match e.kind {
                Kind::Call(f, types, args) if address.is_none() && under.is_none() => {
                    Expr { loc, ty: basic(Head::Address(None)), kind: Kind::SpawnCall(f, types, args) }
                }
                Kind::Call(..) => self.report(loc, "only actors have an address in a registry or a supervisor"),
                _ if e.ty.is(Head::Invalid) => e,
                _ => self.report(loc, "`spawn` starts an actor, or a function of this program"),
            };
        }
        let start = match self.start(loc, value, address) {
            Ok(start) => start,
            Err(e) => return e,
        };
        let mut above = None;
        if let Some(n) = under {
            let e = self.address(n, "`under` takes");
            if let Head::Address(Some(a)) = e.ty.head() {
                if !a.is_supervisor() { return self.report(loc, format!("{} is not a supervisor", a.name)) }
            }
            above = Some(Box::new(e));
        }
        Expr { loc, ty: basic(Head::Address(Some(start.actor))), kind: Kind::Spawn(start, above, unless_taken) }
    }

    /// The actor that a call would start, the module in front of it, and the arguments.
    /// The error says that something was reported.
    #[allow(clippy::type_complexity)]
    fn actor_in(&mut self, value: N) -> Result<Option<(Ref<Actor>, Option<Ref<Module>>, &'static [N])>, Expr> {
        let (m, name, args) = match &value.kind {
            Syntax::Call(syntax::Node { kind: Syntax::Name(name), .. }, args) => (None, *name, args),
            Syntax::MethodCall(object, name, args) => match self.space(object) {
                Some(m) => (Some(m), *name, args),
                None => return Ok(None),
            },
            _ => return Ok(None),
        };
        match self.actor_called(m, name, value.loc) {
            Ok(found) => Ok(found.map(|a| (a, m, &args[..]))),
            Err(e) => {
                for a in args { self.value(a, None); }
                Err(e)
            }
        }
    }

    /// Without a module in front, that of an imported module counts too, like every type.
    fn actor_called(&mut self, m: Option<Ref<Module>>, name: Str, loc: Loc) -> Result<Option<Ref<Actor>>, Expr> {
        let find = |m: Ref<Module>| m.actors.borrow().get(name).map(|a| (*a, a.is_pub));
        match m {
            Some(m) => Ok(find(m).map(|a| a.0)),
            None => self.reach(name, find, loc),
        }
    }

    /// What `spawn` starts, or a line of a supervisor.
    pub fn start(&mut self, loc: Loc, value: N, address: Option<N>) -> Result<Start, Expr> {
        let Some((actor, m, args)) = self.actor_in(value)? else { return Err(self.report(loc, "a supervisor starts actors, and this is not one")) };
        let name = actor.name;
        if m.is_none() { self.uses(actor.module, name, value.loc) }
        self.mark(value.loc, name, Thing::Actor(actor));
        if let Some(m) = m.filter(|_| !actor.is_pub) { return Err(self.report(loc, format!("`{name}` is private to module `{}`", m.name))) }
        if actor.is_protocol() {
            return Err(self.report(loc, format!("{name} is a protocol, which nothing can start. Start an actor that accepts its messages")));
        }
        let names: Vec<Str> = actor.params.all().iter().map(|p| p.name).collect();
        let types: Vec<Ty> = actor.params.all().iter().map(|p| p.ty).collect();
        let Some(args) = self.args(name, &names, &types, nodes(args), loc) else { return Err(self.nothing(loc)) };
        let address = address.map(|n| self.value(n, None));
        let problem = match address.as_ref().map(|e| e.ty.head()) {
            None | Some(Head::Invalid | Head::Address(None)) => None,
            Some(Head::Address(Some(a))) if a == actor => None,
            Some(Head::Address(Some(p))) if p.is_protocol() => {
                lacks(actor, p).map(|why| format!("this registry holds what keeps the protocol {}. {why}", p.name))
            }
            Some(Head::Address(Some(a))) => Some(format!("this registry holds {}, not {name}", a.name)),
            Some(Head::Text) => Some(format!("a String is no address. {}", self.ask_registry())),
            Some(_) => Some(format!("an actor is filed under an address, not {}", address.as_ref().unwrap().ty)),
        };
        match problem {
            Some(message) => Err(self.report(loc, message)),
            None => Ok(Start { actor, args, address: address.map(Box::new) }),
        }
    }

    /// `reply value with (count: ...)` and `next with (...)`. All of it is worked out before
    /// anything changes, so a `?` in there leaves the state as it was.
    pub fn reply(&mut self, value: Option<N>, changes: &'static [syntax::Arg], loc: Loc, delegates: bool) -> Expr {
        let word = if delegates { "delegate" } else if value.is_some() { "reply" } else { "next" };
        let server = self.b.actor.filter(|a| a.handles(self.b.f) && self.b.lambda.is_none() && !self.b.delegates);
        let Some(server) = server else {
            for v in value.into_iter().chain(changes.iter().map(|c| c.value)) { self.value(v, None); }
            return self.report(loc, format!("`{word}` only works inside a message handler"));
        };
        let (ret, what) = self.returns();
        let name = self.b.f.name;
        if let (true, Some((from, _))) = (delegates, self.b.f.from()) {
            self.report(loc, format!("`delegate` hands over whoever waits, so nothing is left for `{from}`. Take the `from` out, or start a process with `spawn` and give it `{from}`"));
        }
        let mut first_of_all = vec![];
        if value.is_none() && self.b.f.from().is_some() { first_of_all.push(Expr { loc, ty: basic(Head::Unit), kind: Kind::Builtin("answers_later", vec![]) }) }
        let (mut first, mut then) = (vec![], vec![]);
        let made = |loc, kind| Expr { loc, ty: basic(Head::Unit), kind };
        let mut keep = |value: Expr| {
            let (v, loc) = (new_var("next", value.ty, value.loc, true), value.loc);
            first.push(made(loc, Kind::Let(Some(v), Box::new(value))));
            Box::new(Expr { loc, ty: v.ty, kind: Kind::Var(v) })
        };
        let mut answer = None;
        let mut work = None;
        match value {
            Some(value) if delegates => {
                self.b.delegates = true;
                work = Some(self.fitting(value, ret, &what));
                self.b.delegates = false;
            }
            Some(value) if ret.is(Head::Unit) => {
                self.value(value, None);
                self.report(loc, format!("{name} says no type for its reply. Write one after its name, or `next with (...)`"));
            }
            Some(value) => answer = Some(keep(self.fitting(value, ret, &what))),
            None if self.b.f.from().is_some() => {}
            None if changes.is_empty() => { self.report(loc, "`next` also says how the state changes, as in `next with (count: 1)`. If nothing changes, write `return`. Only a handler with `from` can leave that out"); }
            None if !fits(ret, basic(Head::Unit)) => { self.report(loc, format!("{name} has to reply with {ret}: write `reply ... with (...)`. To reply later, keep who waits: `on {name}(...) {ret} from caller`")); }
            None => {}
        }
        let mut seen: Vec<Str> = vec![];
        for c in changes {
            let name = c.name.unwrap();
            if seen.contains(&name) { self.report(c.loc, format!("`{name}` is given twice")); }
            seen.push(name);
            if is_here(name) { self.offers.extend(server.state.all().iter().map(|s| (s.name, Thing::State(*s)))) }
            let Some(s) = server.state.all().iter().copied().find(|s| s.name == name) else {
                self.value(c.value, None);
                self.report(c.loc, format!("`{name}` is not part of the state of {}", server.name));
                continue;
            };
            self.mark(c.loc, name, Thing::State(s));
            let value = self.fitting(c.value, s.ty, &quoted(name));
            then.push(made(c.loc, Kind::Next(s, keep(value))));
        }
        then.append(&mut first_of_all);
        then.push(Expr { loc, ty: basic(Head::Never), kind: Kind::Return(answer) });
        first.extend(work.map(|e| made(loc, Kind::Delegate(ret, Box::new(e)))));
        first.append(&mut then);
        Expr { loc, ty: basic(Head::Never), kind: Kind::Reply(first) }
    }

    fn is_main(&self) -> bool {
        self.b.f.node.is_none() || self.b.f.name == "main"
    }

    pub fn watch(&mut self, who: N, loc: Loc, link: bool) -> Expr {
        let who = Box::new(self.address(who, if link { "`link` works on" } else { "`monitor` works on" }));
        match self.b.actor {
            _ if link => {}
            None if !self.is_main() && !self.m.is_library => {
                return self.report(loc, "`monitor` brings news to whoever runs it. Use it in an actor or in main, where the compiler can see that somebody receives them");
            }
            Some(a) if !a.handlers.all().iter().any(|h| h.func.name == "Down") => {
                return self.report(loc, format!("{} monitors an actor but never hears about it: add a handler for `Down(who, reason)`", a.name));
            }
            _ => {}
        }
        Expr { loc, ty: basic(Head::Unit), kind: Kind::Watch { link, who } }
    }

    pub fn receive(&mut self, n: N, want: Option<Ty>) -> Expr {
        let Syntax::Receive(list, after) = &n.kind else { unreachable!() };
        if let Some(a) = self.b.actor { return self.report(n.loc, format!("{} is an actor and receives through its handlers", a.name)) }
        if !self.is_main() {
            let name = self.b.f.name;
            return self.report(n.loc, format!("`receive` works in main. In `{name}` nobody can say which messages may arrive"));
        }
        let types = [basic(Head::Down)];
        let mut arms = vec![];
        for a in list {
            let inner = if let syntax::PatternKind::Whole(p, ..) = &a.pattern.kind { p } else { &a.pattern };
            match &inner.kind {
                syntax::PatternKind::Shape { name, .. } if *name != "Down" => {
                    self.report(a.pattern.loc, format!("{name} never arrives here. Only actors accept messages, and others just hear Down"));
                }
                _ => arms.push(self.arm(&[&a.pattern], &types, a.when, &a.body, true, want, "", false)),
            }
        }
        self.left_out(&arms, &types);
        let mut after = after.as_ref().map(|(limit, body)| (Box::new(self.duration(limit)), self.scoped(body, true, want)));
        let blocks: Vec<&mut Block> = arms.iter_mut().map(|a| &mut a.body).chain(after.iter_mut().map(|a| &mut a.1)).collect();
        // It is mostly a statement, so branches that differ just give nothing.
        let mut types = blocks.iter().map(|b| b.ty).filter(|t| !t.is(Head::Never));
        let is_same = types.next().is_none_or(|first| types.all(|t| same_type(t, first)));
        let ty = self.meet(blocks, is_same, want, n.loc);
        Expr { loc: n.loc, ty, kind: Kind::Receive(arms, after) }
    }
}
