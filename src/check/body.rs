//! Functions, blocks, and the names in them.

use super::*;
use crate::syntax::{Number, PatternKind};

/// What the checker knows while it is inside of one function.
pub struct Body {
    pub f: Ref<Func>,
    pub actor: Option<Ref<Actor>>, // the actor whose handler this is
    pub around: Option<Ref<Actor>>, // the supervisor
    pub scopes: Vec<HashMap<Str, Ref<Var>>>,
    hiding: Vec<Ref<Var>>, // names that mean something else outside of their block
    /// What `return` and `?` give back in a function without a name.
    pub lambda: Option<Ty>,
    pub delegates: bool, // another process works this out
    pub loops: Vec<Loop>,
    /// The names of an `or` that stand in its first pattern already.
    pub same: HashMap<Str, Ref<Var>>,
    /// The next block belongs to an `if` that has no `else`, though its value is used.
    pub lacks_else: bool,
    open: Vec<Ty>,        // variables that get a type at the end
    pub to_read: Vec<(Ty, Loc)>, // what data becomes, which has to be known by the end
    pub later: Vec<Box<dyn FnOnce(&mut Checker)>>,
}

impl Body {
    pub fn new(f: Ref<Func>) -> Body {
        Body { f, actor: None, around: None, scopes: vec![HashMap::new()], hiding: vec![], lambda: None, delegates: false, loops: vec![], same: HashMap::new(), lacks_else: false, open: vec![], to_read: vec![], later: vec![] }
    }

    pub fn find(&self, name: &str) -> Option<Ref<Var>> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }
}

/// How an editor finds these mistakes again.
pub const UNUSED: &str = "is never used";

/// A name that belongs to the actor or supervisor around.
pub enum OfActor {
    Param(Ref<Var>),
    State(Ref<State>),
}

impl Checker<'_> {
    pub fn enter(&mut self, f: Ref<Func>) -> Body {
        std::mem::replace(&mut self.b, Body::new(f))
    }

    pub fn leave(&mut self, around: Body) {
        for (t, loc) in std::mem::take(&mut self.b.to_read) {
            if !t.has_open() { continue }
            self.report(loc, "nothing says what to read here. Give the result a type, as in `user: Result[User, String] = json.read(text)`");
            t.give_up();
        }
        self.b.open.iter().for_each(|t| t.settle());
        for f in std::mem::take(&mut self.b.later) { f(self) }
        self.close_scope();
        self.b = around;
    }

    pub fn open_scope(&mut self) {
        self.b.scopes.push(HashMap::new());
    }

    pub fn close_scope(&mut self) {
        for v in self.b.scopes.pop().unwrap().into_values() { self.look_if_used(v) }
    }

    pub fn fresh(&mut self) -> Ty {
        let t = basic(Head::Open);
        self.b.open.push(t);
        t
    }

    pub fn fresh_number(&mut self) -> Ty {
        let t = basic(Head::Number);
        self.b.open.push(t);
        t
    }

    pub fn later(&mut self, f: impl FnOnce(&mut Checker) + 'static) {
        self.b.later.push(Box::new(f));
    }

    /// Checks the body of a function, a handler or a test.
    pub fn function(&mut self, f: Ref<Func>, server: Option<Ref<Actor>>, nodes: &'static [N]) {
        let around = self.enter(f);
        self.b.actor = server;
        let what = if server.is_some() { format!("the reply to {}", f.name) } else { quoted(f.name) };
        let has_value = !f.ret.is(Head::Unit);
        let mut caller = None;
        let mut body;
        if let (Some((name, loc)), Some(actors), true) = (f.from(), self.library("actors"), server.is_some()) {
            let def = actors.types.borrow()["Caller"];
            let v = new_var(name, of(Head::Def(def), vec![f.ret]), loc, false);
            self.mark(loc, name, Thing::Var(v));
            self.b.scopes[0].insert(name, v);
            caller = Some(Expr { loc, ty: basic(Head::Unit), kind: Kind::Let(Some(v), Box::new(Expr { loc, ty: v.ty, kind: Kind::Builtin("caller", vec![]) })) });
        }
        if let [syntax::Node { kind: Syntax::Versions(_, arms), loc }] = nodes {
            body = self.versions(f, arms, *loc, has_value, &what);
        } else {
            for p in f.params.iter().filter(|p| p.name != "_") { self.b.scopes[0].insert(p.name, *p); }
            body = self.block(nodes, has_value, Some(f.ret), &what);
            if has_value && nodes.is_empty() { self.report(f.loc, format!("{what} promises {} but gives nothing", f.ret)); }
        }
        body.body.splice(0..0, caller);
        f.body.set(body);
        self.leave(around);
    }

    fn versions(&mut self, f: Ref<Func>, versions: &'static [syntax::Version], loc: Loc, has_value: bool, what: &str) -> Block {
        let subjects = f.params.iter().map(|p| Expr { loc: p.loc, ty: p.ty, kind: Kind::Var(*p) }).collect();
        let types: Vec<Ty> = f.params.iter().map(|p| p.ty).collect();
        let arms: Vec<Arm> = versions.iter().map(|v| {
            if has_value && v.body.is_empty() { self.report(v.loc, format!("{what} promises {} but gives nothing here", f.ret)); }
            let patterns: Vec<_> = v.patterns.iter().collect();
            self.arm(&patterns, &types, v.when, &v.body, has_value, Some(f.ret), what, true)
        }).collect();
        let left = self.left_out(&arms, &types);
        if !left.is_empty() {
            let left: Vec<String> = left.iter().map(|row| format!("`{}({})`", f.name, pattern::shown_all(row))).collect();
            self.report(f.loc, format!("`{}` is not exhaustive: {} not covered", f.name, left.join(", ")));
        }
        let ty = if arms.iter().all(|a| a.body.ty.is(Head::Never)) { basic(Head::Never) } else { f.ret };
        Block { loc, ty, body: vec![Expr { loc, ty: f.ret, kind: Kind::Match(subjects, arms) }], points: vec![] }
    }

    /// Checks one branch in a scope of its own.
    #[allow(clippy::too_many_arguments)]
    pub fn arm(&mut self, patterns: &[&syntax::Pattern], types: &[Ty], when: Option<N>, nodes: &'static [N], has_value: bool, want: Option<Ty>, what: &str, are_params: bool) -> Arm {
        self.open_scope();
        let loc = patterns.first().map_or(Loc::default(), |p| p.loc);
        let errors = self.errors.len();
        let patterns = patterns.iter().zip(types).map(|(p, t)| {
            let q = self.pattern(p, t);
            if let (Pattern::Bind(v), true) = (&q, are_params) { v.used.set(true) }
            q
        }).collect();
        let is_wrong = self.errors.len() > errors;
        let when = when.map(|w| self.condition(w));
        let body = self.block(nodes, has_value, want, what);
        self.is_branch(&body);
        self.close_scope();
        Arm { loc, patterns, is_wrong, when, body }
    }

    /// A block that has names of its own.
    pub fn scoped(&mut self, nodes: &'static [N], has_value: bool, want: Option<Ty>) -> Block {
        self.open_scope();
        let b = self.block(nodes, has_value, want, "");
        self.close_scope();
        b
    }

    /// Checks statements. If it has a value, that is the last one. It has to fit want if
    /// what says whose value it is; else want is a hint.
    pub fn block(&mut self, nodes: &'static [N], has_value: bool, want: Option<Ty>, what: &str) -> Block {
        let mut b = Block { loc: nodes.first().map_or(Loc::default(), |n| n.loc), ty: basic(Head::Unit), body: vec![], points: vec![] };
        let lacks_else = std::mem::take(&mut self.b.lacks_else);
        for (i, n) in nodes.iter().enumerate() {
            if self.is_measured() { b.points.push((!is_hidden(n)).then(|| self.point(n.loc))) }
            let mut e;
            if has_value && i == nodes.len() - 1 {
                // In a function without a name, nobody may want the value.
                let is_open = matches!(n.kind, Syntax::If(_, _, None)) && self.b.lambda.is_some();
                e = if is_open { self.expr(n, want) } else { self.value(n, want) };
                if let Some(want) = want.filter(|_| !what.is_empty()) { e = self.fit(e, want, what) }
                b.ty = e.ty;
            } else if lacks_else && i == nodes.len() - 1 {
                e = self.expr(n, None);
                let t = e.ty;
                self.later(move |c| if !t.is_silent() && !t.is(Head::Unit) {
                    c.report(n.loc, "this `if` has no value if its condition is false, so it needs an `else`");
                });
            } else {
                e = self.discard(n);
            }
            let never = e.ty.is(Head::Never);
            b.body.push(e);
            if never {
                b.ty = basic(Head::Never);
                if let Some(next) = nodes.get(i + 1) {
                    self.warn(next.loc, "this never runs".into());
                    for (j, rest) in nodes.iter().enumerate().skip(i + 1) {
                        // The last one is still the value of the block, so nobody ignores it.
                        if has_value && j == nodes.len() - 1 { self.value(rest, want) } else { self.discard(rest) };
                    }
                }
                break;
            }
        }
        b
    }

    /// Only what belongs to the project itself, and no tests.
    fn is_measured(&self) -> bool {
        self.project.measures && !self.m.is_library && self.m.texts.is_none() && !self.m.is_test.get() && !self.m.file.starts_with("packages/")
    }

    /// The number of what begins here. Some code is looked at more than once.
    fn point(&mut self, loc: Loc) -> usize {
        let (file, all) = (self.m.file, &mut self.points);
        *self.point_at.entry((file, loc)).or_insert_with(|| {
            all.push(Point { file, loc, is_branch: false });
            all.len() - 1
        })
    }

    fn is_branch(&mut self, b: &Block) {
        if let Some(p) = b.points.iter().flatten().next() { self.points[*p].is_branch = true }
    }

    /// A statement, or an expression nobody uses.
    pub fn discard(&mut self, n: N) -> Expr {
        match &n.kind {
            Syntax::If(..) => return self.if_else(n, false, None),
            Syntax::Match(..) => return self.match_on(n, false, None),
            _ => {}
        }
        let e = self.expr(n, None);
        let t = e.ty;
        // `io.inspect` gives back what somebody else has already.
        if matches!(e.kind, Kind::Builtin("inspect", _)) { return e }
        let is_lost = !self.project.shows && self.only_has_a_value(&e);
        self.later(move |c| if t.is(Head::Result) {
            c.report(n.loc, "this can fail, and nobody looks at the result. Handle it, or write `_ = ...` to ignore it");
        } else if is_lost && !t.is_silent() && !t.is(Head::Unit) {
            c.report(n.loc, "nobody uses this value. Give it a name, or write `_ = ...` to ignore it");
        });
        e
    }

    /// Whether something is only there for its value: it changes nothing, and says nothing to anybody. Functions of the
    /// project can do anything, so they do not count.
    fn only_has_a_value(&self, e: &Expr) -> bool {
        match &e.kind {
            Kind::Number(_) | Kind::Text(_) | Kind::Bytes(_) | Kind::Bool(_) | Kind::Var(_) | Kind::Global(_) | Kind::State(_) | Kind::Param(_) | Kind::Own | Kind::Func(..) | Kind::Make(..)
            | Kind::Field(..) | Kind::With(..) | Kind::List(..) | Kind::Map(_) | Kind::Tuple(_) | Kind::Packed(..) | Kind::Template(_) | Kind::Html(_) | Kind::Unary(..) | Kind::Lambda(..) => true,
            // `a and f()` can be a short `if`.
            Kind::Binary(op, _, right) => !matches!(*op, "&&" | "||") || self.only_has_a_value(right),
            Kind::Widen(e) => self.only_has_a_value(e),
            // `None` alone does nothing where a branch has to say something.
            Kind::Builtin(name, args) => matches!(*name, "Some" | "Ok" | "Err" | "index" | "Decimal") || self.only_computes(|f| f.in_rust == Some(*name)) && args.iter().all(|a| self.does_nothing(a)),
            Kind::Call(f, _, args) => self.only_computes(|own| *own == *f) && args.iter().all(|a| self.does_nothing(a)),
            _ => false,
        }
    }

    /// Whether an argument brings no effect along, like a function that prints.
    fn does_nothing(&self, e: &Expr) -> bool {
        match &e.kind {
            Kind::Func(f, _) => self.only_computes(|own| *own == *f),
            Kind::Lambda(_, _, body) => body.body.iter().all(|e| self.does_nothing(e)),
            Kind::Var(_) | Kind::Param(_) | Kind::State(_) | Kind::Global(_) if e.ty.is(Head::Function) => false,
            _ => self.only_has_a_value(e),
        }
    }

    fn only_computes(&self, is_it: impl Fn(&Ref<Func>) -> bool) -> bool {
        ONLY_VALUES.iter().filter_map(|m| self.library(m)).any(|m| m.all_funcs.borrow().iter().any(|f| !matches!(f.name, "unwrap" | "unwrap_err" | "each" | "for_each") && is_it(f)))
    }

    /// Makes an Int a Float or a Decimal if that is wanted, and leaves everything else alone.
    pub fn widen(&mut self, e: &mut Expr, want: Ty) {
        if want.now().is_wide() && e.ty.is(Head::Int) { self.look_at_division(e, want) }
        widen(e, want)
    }

    /// The division comes before the conversion, and by then the fraction is gone.
    fn look_at_division(&mut self, e: &Expr, want: Ty) {
        let Kind::Binary("/", left, _) = &e.kind else { return };
        let way = match (&left.kind, want.is(Head::Decimal)) {
            (Kind::Number(Number::Whole(n)), false) => format!("`{n}.0 / ...`"),
            (_, false) => "`math.to_float(...) / ...`".into(),
            (_, true) => "`Decimal(...) / ...`".into(),
        };
        self.warn(e.loc, format!("this divides two integers, so the fraction is gone before it becomes a {want}. Write {way} to keep it"));
    }

    /// An expression that somebody uses.
    pub fn value(&mut self, n: N, want: Option<Ty>) -> Expr {
        match &n.kind {
            Syntax::If(_, _, Some(_)) => self.if_else(n, true, want),
            Syntax::If(cond, then, None) => {
                let cond = Box::new(self.condition(cond));
                self.b.lacks_else = true;
                let then = self.scoped(then, false, None);
                self.b.lacks_else = false;
                self.is_branch(&then);
                Expr { loc: n.loc, ty: basic(Head::Unit), kind: Kind::If(cond, then, None) }
            }
            Syntax::Match(..) => self.match_on(n, true, want),
            _ => self.expr(n, want),
        }
    }

    /// Makes a value fit a type. An Int turns into a Float or Decimal by itself.
    pub fn fit(&mut self, e: Expr, want: Ty, what: &str) -> Expr {
        if e.ty.is_silent() || want.is(Head::Invalid) { return e }
        if want.is_wide() && e.ty.is(Head::Int) {
            self.look_at_division(&e, want);
            return widened(e, want);
        }
        let (w, g) = (want.to_string(), e.ty.to_string());
        if fits(want, e.ty) { return e }
        let hint = match (want.head(), e.ty.head()) {
            (Head::Address(_), Head::Text) => format!(". {}", self.ask_registry()),
            (Head::Address(_), Head::Address(None)) => ", which can be any actor".into(),
            (Head::Address(Some(p)), Head::Address(Some(a))) if p.is_protocol() => lacks(a, p).map_or(String::new(), |why| format!(". {why}")),
            (Head::Def(def), Head::Text) if def.name == "Html" && def.module.is_library => ". Write a page as `html\"...\"`".into(),
            (_, Head::Option | Head::Result) if e.ty.now().args.first().is_some_and(|inner| fits(want, *inner)) => builtins::take_out(e.ty).into(),
            _ if w == g => twins(want, e.ty).map_or(String::new(), |(a, b)| format!(". These are two types with one name: one is in {a}, and the other in {b}")),
            _ => String::new(),
        };
        self.report(e.loc, format!("{what} expects {w}, got {g}{hint}"))
    }

    pub fn ask_registry(&self) -> String {
        format!("Ask a registry for an address, as in {}(name)", self.own_registries().next().map_or("users", |r| r.name))
    }

    /// An expression that has to fit a type.
    pub fn fitting(&mut self, n: N, want: Ty, what: &str) -> Expr {
        let e = self.value(n, Some(want));
        self.fit(e, want, what)
    }

    pub fn condition(&mut self, n: N) -> Expr {
        let bool = basic(Head::Bool);
        let e = self.value(n, Some(bool));
        if fits(bool, e.ty) { return e }
        let hint = match e.ty.now().head {
            Head::Option => ". Compare it, as in `value != None`, or take it apart with `match`",
            Head::Result => ". Take it apart with `match`, or ask `results.is_ok(value)`",
            _ if e.ty.now().is_number() => ". Compare it, as in `n != 0`",
            Head::Text => ". Compare it, as in `text != \"\"`",
            Head::List => ". Ask `lists.is_empty(list)`, for example",
            _ => "",
        };
        self.report(n.loc, format!("a condition must be Bool, got {}{hint}", e.ty))
    }

    /// Gives values in one place, like the items of a list, one type.
    pub fn together(&mut self, values: &mut [Expr], want: Option<Ty>, problem: impl FnOnce(&mut Self, Ty, Ty)) -> Ty {
        let want = want.or_else(|| values.iter().map(|e| e.ty).find(|t| t.is_wide())).unwrap_or_else(|| self.fresh());
        for e in values {
            if e.ty.is(Head::Never) { continue }
            if want.is_wide() && e.ty.is(Head::Int) {
                self.widen(e, want);
            } else if !fits(want, e.ty) {
                problem(self, want, e.ty);
                return invalid();
            }
        }
        want.now()
    }

    pub fn if_else(&mut self, n: N, has_value: bool, want: Option<Ty>) -> Expr {
        let Syntax::If(cond, then, other) = &n.kind else { unreachable!() };
        let cond = Box::new(self.condition(cond));
        let Some(other) = other else {
            let then = self.scoped(then, false, None);
            self.is_branch(&then);
            return Expr { loc: n.loc, ty: basic(Head::Unit), kind: Kind::If(cond, then, None) };
        };
        let mut then = self.scoped(then, has_value, want);
        let mut other = self.scoped(other, has_value, want);
        self.is_branch(&then);
        self.is_branch(&other);
        let ty = self.meet(vec![&mut then, &mut other], has_value, want, n.loc);
        Expr { loc: n.loc, ty, kind: Kind::If(cond, then, Some(other)) }
    }

    /// Gives the values of branches one type.
    pub fn meet(&mut self, blocks: Vec<&mut Block>, has_value: bool, mut want: Option<Ty>, loc: Loc) -> Ty {
        let mut from: Vec<&mut Block> = blocks.into_iter().filter(|b| !b.ty.is(Head::Never)).collect();
        if from.is_empty() { return basic(Head::Never) }
        if !has_value { return basic(Head::Unit) }
        let mut ends: Vec<Expr> = from.iter_mut()
            .map(|b| b.body.pop().unwrap_or(Expr { loc: b.loc, ty: basic(Head::Unit), kind: Kind::Nothing })).collect();
        // What is wanted helps numbers, but a clash between branches is said as one.
        if !want.is_some_and(|w| w.is_number()) || !ends.iter().all(|e| e.ty.is_number()) { want = None }
        let t = self.together(&mut ends, want, |c, a, b| {
            c.report(loc, format!("this value is {a} or {b}, depending on the branch. It needs one type"));
        });
        for (b, e) in from.into_iter().zip(ends) {
            b.body.push(e);
            b.ty = t;
        }
        t
    }

    pub fn match_on(&mut self, n: N, has_value: bool, want: Option<Ty>) -> Expr {
        let Syntax::Match(subject, list) = &n.kind else { unreachable!() };
        let subject = self.value(subject, None);
        let types = [if subject.ty.is(Head::Never) { invalid() } else { subject.ty }];
        let mut arms: Vec<Arm> = list.iter().map(|a| self.arm(&[&a.pattern], &types, a.when, &a.body, has_value, want, "", false)).collect();
        let mut ty = self.meet(arms.iter_mut().map(|a| &mut a.body).collect(), has_value, want, n.loc);
        let left = self.left_out(&arms, &types);
        if !left.is_empty() {
            let left: Vec<String> = left.iter().map(|row| quoted(&pattern::shown(&row[0]))).collect();
            self.report(n.loc, format!("match is not exhaustive: {} not covered", left.join(", ")));
        }
        if subject.ty.is(Head::Never) { ty = basic(Head::Never) }
        Expr { loc: n.loc, ty, kind: Kind::Match(vec![subject], arms) }
    }

    // ---- names

    pub fn introduce(&mut self, name: Str, ty: Ty, loc: Loc) -> Ref<Var> {
        if let Some(v) = self.b.same.get(name).copied() {
            self.mark(loc, name, Thing::Var(v));
            v.shape.set(None);
            let (a, b) = (v.ty.to_string(), ty.to_string());
            if !fits(v.ty, ty) { self.report(loc, format!("`{name}` is {a} on one side of `or`, and {b} on another")); }
            return v;
        }
        let v = new_var(name, ty, loc, name == "_");
        self.mark(loc, name, Thing::Var(v));
        if name == "_" { return v }
        if let Some(old) = self.b.scopes.last_mut().unwrap().insert(name, v) {
            self.look_if_used(old);
            return v;
        }
        if self.b.scopes.iter().rev().skip(1).any(|s| s.contains_key(name)) { self.b.hiding.push(v) }
        v
    }

    fn look_if_used(&mut self, v: Ref<Var>) {
        if v.used.get() || v.ty.is(Head::Invalid) { return }
        let message = if self.b.hiding.contains(&v) {
            format!("this `{}` {UNUSED}, and is gone at the end of its block. The one outside keeps its value", v.name)
        } else {
            let way = if self.m.code.contains(&format!("${{{}", v.name)) { "A string takes a value with `#{...}`, not `${...}`" } else { "Take it out, write `_` for it, or end the line with `# --ignore`" };
            format!("`{}` {UNUSED}. {way}", v.name)
        };
        self.unused.push((self.m, Problem { file: self.m.file, error: Error { loc: v.loc, message } }));
    }

    pub fn of_actor(&self, name: &str) -> Option<OfActor> {
        let actor = self.b.actor.or(self.b.around)?;
        if actor.handles(self.b.f) {
            if let Some(s) = actor.state.all().iter().find(|s| s.name == name) { return Some(OfActor::State(*s)) }
        }
        actor.params.all().iter().find(|p| p.name == name).map(|p| OfActor::Param(*p))
    }

    pub fn let_be(&mut self, l: &'static syntax::Let, loc: Loc) -> Expr {
        let made = |kind| Expr { loc, ty: basic(Head::Unit), kind };
        // A new name that hides the state would look like a change of it, and do nothing.
        for name in &l.names {
            if self.b.find(name).is_none() && matches!(self.of_actor(name), Some(OfActor::State(_))) {
                self.report(loc, format!("state is never reassigned in Eciton: write `next with ({name}: ...)`"));
            }
        }
        if let Some(p) = &l.pattern {
            let value = self.value(l.value, None);
            value.ty.fix();
            let before = self.errors.len();
            let q = self.pattern(p, if value.ty.is(Head::Never) { invalid() } else { value.ty });
            if self.errors.len() == before {
                let arm = Arm { loc, patterns: vec![q.clone()], is_wrong: false, when: None, body: Block { loc, ty: value.ty, body: vec![], points: vec![] } };
                if let Some(row) = self.left_out(&[arm], &[value.ty]).first() {
                    self.report(p.loc, format!("this may not fit, because it could be `{}`. A binding has no other branch, so take it apart with `match`", pattern::shown(&row[0])));
                }
            }
            return made(Kind::Take(q, Box::new(value)));
        }
        if l.names.len() > 1 {
            let value = self.value(l.value, None);
            let (mut t, n) = (value.ty.fix(), l.names.len());
            if t.is_unknown() {
                let parts = (0..n).map(|_| self.fresh()).collect();
                fits(t, of(Head::Tuple, parts));
                t = t.now();
            }
            let mut types = vec![invalid(); n];
            if t.is(Head::Tuple) && t.args.len() == n {
                types.clone_from(&t.args);
            } else if t.is(Head::Tuple) {
                self.report(loc, format!("there are {n} names for {} values", t.args.len()));
            } else if !t.is_silent() {
                self.report(loc, format!("there are {n} names for one value of the type {t}"));
            }
            let parts = l.names.iter().zip(types).map(|(name, t)| Pattern::Bind(self.introduce(name, t, loc))).collect();
            return made(Kind::Take(Pattern::Tuple(t, parts), Box::new(value)));
        }
        let name = l.names[0];
        let (value, ty);
        if let Some(ann) = &l.ann {
            let params = self.b.f.type_params.clone();
            ty = self.type_of(ann, &params, loc);
            value = self.fitting(l.value, ty, &quoted(name));
        } else {
            value = self.value(l.value, None);
            let t = value.ty.fix();
            if name == "_" { return made(Kind::Let(None, Box::new(value))) }
            ty = if t.is(Head::Never) { invalid() } else { t };
        }
        made(Kind::Let(Some(self.introduce(name, ty, loc)), Box::new(value)))
    }

    /// The type of a number in the source. Once it is known, the number has to fit.
    pub fn number(&mut self, n: &Number, loc: Loc) -> Ty {
        if let Number::Float(_) = n { return basic(Head::Float) }
        let t = self.fresh_number();
        let n = n.clone();
        self.later(move |c| {
            let Number::Whole(digits) = &n else { unreachable!() };
            let fits = |(low, high): (i128, i128)| n.whole().is_some_and(|n| n >= low && n <= high);
            match t.head() {
                Head::Int if !fits((i64::MIN as i128, i64::MAX as i128)) => {
                    c.report(loc, format!("{digits} does not fit in an Int, which has 64 bits{}", if fits((0, u64::MAX as i128)) { format!(". It fits in a U64: `n: U64 = {digits}`") } else { String::new() }));
                }
                Head::Sized(size) if !fits(size.limits()) => {
                    let (low, high) = size.limits();
                    let article = if size.limits().0 < 0 { "an" } else { "a" };
                    c.report(loc, format!("{digits} does not fit in {article} {size}, which goes from {low} to {high}"));
                }
                _ => {}
            }
        });
        t
    }

    pub fn literal(&mut self, kind: &PatternKind, loc: Loc) -> (Pattern, Ty) {
        match kind {
            PatternKind::Number(n) => {
                let t = self.number(n, loc);
                (Pattern::Number(n.clone(), t), t)
            }
            PatternKind::Bytes(b) => (Pattern::Bytes(b), basic(Head::Bytes)),
            PatternKind::Text(s) => (Pattern::Text(s), basic(Head::Text)),
            PatternKind::Bool(b) => (Pattern::Bool(*b), basic(Head::Bool)),
            _ => unreachable!(),
        }
    }
}

/// The modules of the library with functions that only compute something.
const ONLY_VALUES: &[&str] = &["bytes", "csv", "html", "json", "lists", "maps", "math", "options", "paths", "queues", "results", "sets", "strings", "toml", "urls", "xml", "yaml"];

fn widened(e: Expr, want: Ty) -> Expr {
    Expr { loc: e.loc, ty: want.now(), kind: Kind::Widen(Box::new(e)) }
}

/// Makes an Int a Float or a Decimal if that is wanted, and leaves everything else alone.
fn widen(e: &mut Expr, want: Ty) {
    if want.is_wide() && e.ty.is(Head::Int) {
        let inner = std::mem::replace(e, Expr { loc: e.loc, ty: want, kind: Kind::Nothing });
        *e = widened(inner, want);
    }
}

/// Whether the parser has put this in, to take a tuple apart. No program can write such a name.
fn is_hidden(n: N) -> bool {
    matches!(&n.kind, Syntax::Let(l) if matches!(l.value.kind, Syntax::Name(name) if name.starts_with('(')))
}

/// What is known about a loop once its body was looked at.
#[derive(Default)]
pub struct Loop {
    pub breaks: bool,
    pub continues: bool,
    /// The last word in there that ends the whole function.
    pub leaves: Option<Str>,
}

/// Where two types are declared that look the same and are not, or parts of them.
fn twins(a: Ty, b: Ty) -> Option<(Str, Str)> {
    let (a, b) = (a.now(), b.now());
    if let (Some(x), Some(y)) = (a.def(), b.def()) && x != y && x.name == y.name { return Some((x.module.file, y.module.file)) }
    a.args.iter().zip(b.args.iter()).find_map(|(a, b)| twins(*a, *b))
}
