//! Expressions and statements.

use super::body::OfActor;
use super::call::{nodes, Arg};
use super::*;

pub const NO_POSITIONS: &str = "a String has no positions in Eciton. strings.chars(text) makes a list of its characters";

impl Checker<'_> {
    /// Checks an expression or a statement. want is only a hint: it says what a function
    /// without a name gets, and what an empty list holds.
    pub fn expr(&mut self, n: N, want: Option<Ty>) -> Expr {
        let loc = n.loc;
        let made = |head: Head, kind: Kind| Expr { loc, ty: basic(head), kind };
        match &n.kind {
            Syntax::Number(x) => Expr { loc, ty: self.number(x, loc), kind: Kind::Number(x.clone()) },
            Syntax::Bytes(b) => made(Head::Bytes, Kind::Bytes(b)),
            Syntax::Text(s) => made(Head::Text, Kind::Text(s)),
            Syntax::Bool(b) => made(Head::Bool, Kind::Bool(*b)),
            Syntax::None => {
                self.mark(loc, "None", Thing::Builtin("None"));
                Expr { loc, ty: of(Head::Option, vec![self.fresh()]), kind: Kind::Builtin("None", vec![]) }
            }
            Syntax::Template(parts) => {
                let parts = parts.iter().map(|p| self.known(p)).collect();
                made(Head::Text, Kind::Template(parts))
            }
            Syntax::Html(parts) => self.html(parts, loc),
            Syntax::Name(name) => self.name(name, loc, want),
            Syntax::List(items, rest) => self.list(items, *rest, loc, want),
            Syntax::Map(entries) => self.map(entries, loc, want),
            Syntax::Tuple(items) => {
                let hints = want.map(|w| w.now()).filter(|w| w.head == Head::Tuple && w.args.len() == items.len());
                let items: Vec<Expr> = items.iter().enumerate().map(|(i, x)| {
                    let hint = hints.map(|h| h.args[i]);
                    let mut e = self.value(x, hint);
                    if let Some(hint) = hint { self.widen(&mut e, hint) }
                    e
                }).collect();
                // What never comes, as with `panic`, goes with every type.
                let types = items.iter().map(|e| if e.ty.is(Head::Never) { invalid() } else { e.ty }).collect();
                Expr { loc, ty: of(Head::Tuple, types), kind: Kind::Tuple(items) }
            }
            Syntax::Packed(parts, rest) => self.packed(parts, *rest, loc),
            Syntax::If(_, _, other) => self.if_else(n, other.is_some(), want),
            Syntax::Match(..) => self.match_on(n, true, want),
            Syntax::Receive(..) => self.receive(n, want),
            Syntax::Lambda(params, body) => self.lambda(params, body, loc, want),
            Syntax::Binary(op, a, b) => self.binary(op, a, b, loc),
            Syntax::Unary(op, value) => self.unary(op, value, loc),
            Syntax::Range(a, b) => {
                let ends = vec![self.range_end(a), self.range_end(b)];
                Expr { loc, ty: list_of(basic(Head::Int)), kind: Kind::Builtin("range", ends) }
            }
            // `x |> f()?` is `f(x)?`: the value goes in first.
            Syntax::Pipe(left, syntax::Node { kind: Syntax::Try(step), loc: at }) => {
                let whole = Box::leak(Box::new(syntax::Node { loc, kind: Syntax::Pipe(left, step) }));
                self.try_out(whole, *at)
            }
            Syntax::Pipe(left, right) => {
                let mut args = vec![Arg::Node(left)];
                if matches!(right.kind, Syntax::Name(name) | Syntax::Field(_, name) if is_here(name)) {
                    let left = self.known(left);
                    self.here.before = Some(left.ty);
                    args = vec![Arg::Done(left)];
                }
                match &right.kind {
                    Syntax::Call(callee, more) => {
                        args.extend(nodes(more));
                        self.call(callee, args, right.loc, want)
                    }
                    Syntax::MethodCall(object, name, more) if let Some(m) = self.space(object) => {
                        args.extend(nodes(more));
                        self.call_named(Some(m), name, args, right.loc, want)
                    }
                    Syntax::NamedCall(object, name, more) if let Some(m) = self.space(object) => self.call_by_name(m, name, Some(left), more, right.loc, want),
                    _ => self.call(right, args, right.loc, want),
                }
            }
            Syntax::Call(callee, args) => self.call(callee, nodes(args), loc, want),
            Syntax::MethodCall(..) => self.method_call(n, want),
            Syntax::Construct(name, args) => self.construct(None, name, args, loc, want),
            Syntax::NamedCall(object, name, args) => match self.space(object) {
                Some(m) => self.call_by_name(m, name, None, args, loc, want),
                None => {
                    // What stands before the dot can be a module that is not imported.
                    let object = self.known(object);
                    if object.ty.now().is_silent() { return object }
                    self.report(loc, format!("`{name}` takes its arguments by position"))
                }
            },
            Syntax::Field(object, name) => {
                if let Some(m) = self.space(object) { return self.named(Some(m), name, loc, want) }
                if let Some(e) = self.field_itself(object, name, loc) { return e }
                let object = self.known(object);
                self.field_of(object, name, loc)
            }
            Syntax::Index(object, i) => self.index(object, i, loc),
            Syntax::Try(value) => self.try_out(value, loc),
            Syntax::With(object, changes) => self.with(object, changes, loc),
            Syntax::Ask { target, message, limit } => self.message(loc, target, message, *limit, true, false),
            Syntax::Tell { target, message, delay, gives } => self.message(loc, target, message, *delay, false, *gives),
            Syntax::Spawn { value, address, under, unless_taken } => self.spawn(loc, value, *address, *under, *unless_taken),

            // ---- statements
            Syntax::Let(l) => self.let_be(l, loc),
            Syntax::Assign(_, value) => {
                self.value(value, None);
                self.report(loc, "nothing can be changed in Eciton. `with` makes a new value with another field, `lists.put` a new list, and `maps.put` a new map")
            }
            Syntax::Return(value) => self.leaves(*value, loc),
            Syntax::Defer(value) => {
                // It runs later, when nobody waits for a value and no loop is left.
                let (lambda, loops) = (self.b.lambda.replace(basic(Head::Unit)), std::mem::take(&mut self.b.loops));
                let value = Box::new(self.discard(value));
                (self.b.lambda, self.b.loops) = (lambda, loops);
                made(Head::Unit, Kind::Defer(value))
            }
            Syntax::Reply(value, changes) => {
                self.leaves_loop(if value.is_some() { "reply" } else { "next" });
                self.reply(*value, changes, loc, false)
            }
            Syntax::Delegate(value, changes) => {
                self.leaves_loop("delegate");
                self.reply(Some(*value), changes, loc, true)
            }
            Syntax::Stop if self.b.actor.is_none() => self.report(loc, "`stop` only works inside a message handler"),
            Syntax::Stop => {
                self.leaves_loop("stop");
                made(Head::Never, Kind::Stop)
            }
            Syntax::Monitor(who) => self.watch(who, loc, false),
            Syntax::Link(who) => self.watch(who, loc, true),
            Syntax::Break => match self.b.loops.last_mut() {
                Some(l) => {
                    l.breaks = true;
                    made(Head::Never, Kind::Break)
                }
                None => self.report(loc, "`break` only works inside a loop"),
            },
            Syntax::Continue if self.b.loops.is_empty() => self.report(loc, "`continue` only works inside a loop"),
            Syntax::Continue => {
                self.b.loops.last_mut().unwrap().continues = true;
                made(Head::Never, Kind::Continue)
            }
            Syntax::While(cond, body) => {
                let cond = if let Syntax::Bool(true) = cond.kind { None } else { Some(Box::new(self.condition(cond))) };
                self.b.loops.push(body::Loop::default());
                let body = self.scoped(body, false, None);
                let breaks = self.b.loops.last().unwrap().breaks;
                self.end_loop(&body, loc);
                if !breaks && let Some(c) = &cond && let Some(name) = stays_as_it_is(c) {
                    return self.report(loc, format!("this loop never ends once it began: `{name}` keeps its value. A function that calls itself goes on with another one, and `for` goes through a range or a list"));
                }
                made(if cond.is_none() && !breaks { Head::Never } else { Head::Unit }, Kind::While(cond, body))
            }
            Syntax::For { index, name, over, body } => self.for_in(*index, name, over, body, loc),
            Syntax::Import(_) | Syntax::Test(..) | Syntax::Type(_) | Syntax::Alias(_) | Syntax::Server(_) | Syntax::Supervisor(_) | Syntax::Protocol(_) | Syntax::Trait(_) | Syntax::Impl(_)
            | Syntax::Annotation(_) | Syntax::Registry(..) | Syntax::Extern(_) | Syntax::C(_) => self.report(loc, "declarations stand at the top level of a file"),
            Syntax::Fn(f) => self.report(loc, format!("functions with a name stand at the top level of a file. Write `{} = x -> ...` here", f.name)),
            Syntax::Block(_) | Syntax::Versions(..) => unreachable!("only stands in a function"),
        }
    }

    /// A value whose type has to be known by now.
    pub fn known(&mut self, n: N) -> Expr {
        let e = self.value(n, None);
        match builtins::riddle(&e) { Some(message) => self.report(e.loc, message), None => e }
    }

    fn list(&mut self, items: &[N], rest: Option<N>, loc: Loc, want: Option<Ty>) -> Expr {
        let mut item = want.map(|w| w.now()).filter(|w| w.head == Head::List).map(|w| w.args[0]);
        let mut items: Vec<Expr> = items.iter().map(|x| self.value(x, item)).collect();
        item = item.filter(|t| t.is_wide());
        let mut tail = None;
        if let Some(rest) = rest {
            let e = self.value(rest, want);
            if !fits(list_of(self.fresh()), e.ty) { return self.report(rest.loc, format!("the rest of a list has to be a list, not {}", e.ty)) }
            if e.ty.is(Head::List) { item = Some(e.ty.now().args[0]) }
            tail = Some(Box::new(e));
        }
        let t = self.together(&mut items, item, |c, a, b| {
            c.report(loc, format!("a list holds values of one type, and this one has {a} and {b}"));
        });
        Expr { loc, ty: list_of(t), kind: Kind::List(items, tail) }
    }

    fn map(&mut self, entries: &[(N, N)], loc: Loc, want: Option<Ty>) -> Expr {
        let hints = want.map(|w| w.now()).filter(|w| w.head == Head::Map);
        let hint = |i: usize| hints.map(|h| h.args[i]);
        let (mut keys, mut values): (Vec<Expr>, Vec<Expr>) = entries.iter().map(|(k, v)| {
            let before = self.errors.len();
            let key = self.value(k, hint(0));
            // `{name: 1}` has a text as its key in many languages.
            if let (Syntax::Name(name), Some(p)) = (&k.kind, self.errors.get_mut(before)) { p.error.message = format!("no value is called `{name}` here. A key that is a string has quotes: `\"{name}\": ...`") }
            (key, self.value(v, hint(1)))
        }).unzip();
        let mut side = |list: &mut [Expr], i: usize, what: &str| self.together(list, hint(i).filter(|t| t.is_wide()), |c, a, b| {
            c.report(loc, format!("{what} have one type, and these are {a} and {b}"));
        });
        let types = vec![side(&mut keys, 0, "the keys of a map"), side(&mut values, 1, "the values of a map")];
        self.needs_equality(loc, types[0], "a key");
        Expr { loc, ty: of(Head::Map, types), kind: Kind::Map(keys.into_iter().zip(values).collect()) }
    }

    pub fn needs_equality(&mut self, loc: Loc, t: Ty, what: &str) {
        let what = what.to_string();
        self.later(move |c| if !t.can_equal(&mut vec![]) {
            c.report(loc, format!("{what} has to be comparable, and functions are not"));
        });
    }

    fn range_end(&mut self, n: N) -> Expr {
        let e = self.value(n, None);
        if fits(basic(Head::Int), e.ty) { e } else { self.report(n.loc, format!("a range needs Int, got {}", e.ty)) }
    }

    fn for_in(&mut self, index: Option<Str>, name: Str, over: N, body: &'static [N], loc: Loc) -> Expr {
        let int = basic(Head::Int);
        let (mut first, mut second) = (int, invalid());
        let source = if let Syntax::Range(a, b) = over.kind {
            second = int;
            Over::Range(Box::new(self.range_end(a)), Box::new(self.range_end(b)))
        } else {
            let e = self.known(over);
            let t = e.ty.fix();
            match t.head {
                Head::List => second = t.args[0],
                Head::Map => {
                    (first, second) = (t.args[0], t.args[1]);
                    if index.is_none() { self.report(loc, "a map gives two values each time: for key, value in ..."); }
                }
                Head::Text => { self.report(over.loc, NO_POSITIONS); }
                Head::Bytes => { self.report(over.loc, "Bytes are no list: `bytes.to_list` gives them as one"); }
                Head::Invalid | Head::Never => {}
                _ => { self.report(over.loc, builtins::unknown_or(t, format!("cannot loop over {t}{}", if t.is_whole() { ". `1..n` counts from 1 to n" } else { "" }))); }
            }
            Over::Value(Box::new(e))
        };
        self.open_scope();
        let index = index.filter(|n| *n != "_").map(|n| self.introduce(n, first, loc));
        let item = Some(name).filter(|n| *n != "_").map(|n| self.introduce(n, second, loc));
        self.b.loops.push(body::Loop::default());
        let body = self.block(body, false, None, "");
        self.end_loop(&body, loc);
        self.close_scope();
        Expr { loc, ty: basic(Head::Unit), kind: Kind::For { index, item, over: source, body } }
    }

    /// Looks whether a loop can come to a second round at all.
    fn end_loop(&mut self, body: &Block, loc: Loc) {
        let l = self.b.loops.pop().unwrap();
        if !body.ty.is(Head::Never) || l.continues { return }
        let message = match l.leaves {
            Some("next") => "this loop ends after its first round, because `next` ends the whole handler. Compute the new state first, for example with `lists.reduce`, and write `next with (...)` once, after it".to_string(),
            Some(word) => format!("this loop ends after its first round, because `{word}` stands on every way through it"),
            None if l.breaks => "this loop ends after its first round, because `break` stands on every way through it".into(),
            None => return,
        };
        self.report(loc, message);
    }

    /// Notes that something leaves the function from within a loop.
    pub fn leaves_loop(&mut self, word: Str) {
        if let Some(l) = self.b.loops.last_mut() { l.leaves = Some(word) }
    }

    /// What `return` and `?` have to give back here, and who says so.
    pub fn returns(&self) -> (Ty, String) {
        match self.b.lambda { Some(ret) => (ret, "this function".into()), None => (self.b.f.ret, quoted(self.b.f.name)) }
    }

    fn leaves(&mut self, value: Option<N>, loc: Loc) -> Expr {
        if self.is_line() { return self.report(loc, "there is nothing around this line that `return` could leave") }
        self.leaves_loop("return");
        let (ret, what) = self.returns();
        let mut out = None;
        if let Some(value) = value {
            if ret.is(Head::Unit) {
                let e = self.value(value, None);
                if !e.ty.is_silent() && !e.ty.is(Head::Unit) { self.report(loc, format!("{what} gives nothing back, so `return` stands alone")); }
                out = Some(Box::new(e));
            } else {
                out = Some(Box::new(self.fitting(value, ret, &what)));
            }
        } else {
            let t = ret.to_string();
            if !fits(ret, basic(Head::Unit)) { self.report(loc, format!("{what} gives back {t}, so `return` needs a value")); }
        }
        Expr { loc, ty: basic(Head::Never), kind: Kind::Return(out) }
    }

    fn lambda(&mut self, names: &'static [Str], body: N, loc: Loc, want: Option<Ty>) -> Expr {
        let mut ret = self.fresh();
        let mut types: Vec<Ty> = names.iter().map(|_| self.fresh()).collect();
        let (mut tuple, mut fails) = (None, false);
        if let Some(want) = want.map(|w| w.now()).filter(|w| w.head == Head::Function) {
            let (r, args) = want.args.split_last().unwrap();
            if args.len() == types.len() {
                types = args.to_vec();
                ret = r;
            } else if let ([whole], true) = (args, types.len() > 1) {
                // One tuple comes, and each of its parts gets a name. If nothing else says what comes, this does.
                ret = r;
                let n = types.len();
                if whole.is_unknown() { fits(whole, of(Head::Tuple, types.clone())); }
                let t = whole.now();
                if t.is(Head::Tuple) && t.args.len() == n {
                    types.clone_from(&t.args);
                } else {
                    types.fill(invalid());
                    if t.is(Head::Tuple) {
                        self.report(loc, format!("this function has {n} names for the {} values of {t}. Write `_` for what it does not need", t.args.len()));
                    } else if !t.is_silent() {
                        self.report(loc, format!("this function takes {n} arguments, but it is called with one, which is {t}"));
                    }
                }
                tuple = Some(new_var("the tuple", whole, loc, true));
            } else {
                self.report(loc, format!("this function takes {}, but it is called with {}", counted(types.len(), "argument"), args.len()));
                types.fill(invalid());
                fails = true;
            }
        }
        let (around, loops) = (self.b.lambda.replace(ret), std::mem::take(&mut self.b.loops));
        self.open_scope();
        let mut params: Vec<Ref<Var>> = names.iter().zip(&types).map(|(name, t)| {
            let v = self.introduce(name, t, loc);
            // What comes has to have a name, and a part of a tuple does not.
            v.used.set(tuple.is_none());
            v
        }).collect();
        let nodes: &'static [N] = match &body.kind {
            Syntax::Block(b) => b,
            _ => Box::leak(Box::new([body])),
        };
        let mut b = if ret.is(Head::Unit) {
            // The last value is dropped, whatever it is.
            let (last, first) = nodes.split_last().map_or((None, nodes), |(l, f)| (Some(l), f));
            let mut b = self.block(first, false, None, "");
            if let Some(last) = last {
                let e = self.expr(last, None);
                if e.ty.is(Head::Never) { b.ty = e.ty }
                b.body.push(e);
            }
            b
        } else {
            let b = self.block(nodes, true, Some(ret), "this function");
            if nodes.is_empty() { fits(ret, basic(Head::Unit)); }
            b
        };
        self.close_scope();
        (self.b.lambda, self.b.loops) = (around, loops);
        if fails { return self.nothing(loc) }
        if let Some(v) = tuple {
            let parts = params.iter().map(|p| if p.name == "_" { Pattern::Any } else { Pattern::Bind(*p) }).collect();
            let value = Box::new(Expr { loc, ty: v.ty, kind: Kind::Var(v) });
            b.body.insert(0, Expr { loc, ty: basic(Head::Unit), kind: Kind::Take(Pattern::Tuple(v.ty, parts), value) });
            (params, types) = (vec![v], vec![v.ty]);
        }
        types.push(ret);
        Expr { loc, ty: of(Head::Function, types), kind: Kind::Lambda(params, ret, b) }
    }

    fn unary(&mut self, op: Str, value: N, loc: Loc) -> Expr {
        if let (Syntax::Number(x), "-") = (&value.kind, op) {
            let x = x.negative();
            return Expr { loc, ty: self.number(&x, loc), kind: Kind::Number(x) };
        }
        let e = self.known(value);
        if op == "!" {
            if !fits(basic(Head::Bool), e.ty) { return self.report(loc, format!("`not` needs Bool, got {}", e.ty)) }
            return Expr { loc, ty: basic(Head::Bool), kind: Kind::Unary(op, Box::new(e)) };
        }
        if !e.ty.can(Ability::Num) || e.ty.is_unknown() { return self.report(loc, format!("cannot negate {}", e.ty)) }
        Expr { loc, ty: e.ty.fix(), kind: Kind::Unary(op, Box::new(e)) }
    }

    /// Makes two numbers one type, if they go together by themselves. If they are
    /// numbers and do not, that is reported.
    pub fn alike(&mut self, a: &mut Expr, b: &mut Expr, loc: Loc) -> bool {
        self.widen(a, b.ty);
        self.widen(b, a.ty);
        let (s, t) = (a.ty, b.ty);
        if fits(s, t) { return true }
        if s.is_number() && t.is_number() {
            let has = |head| s.is(head) || t.is(head);
            let to = if has(Head::Float) { "math.to_float" } else if has(Head::Decimal) { "Decimal" } else { "math.to_int" };
            self.report(loc, format!("{s} and {t} do not mix by themselves. Convert one of them, as in {to}(...)"));
        }
        false
    }

    fn binary(&mut self, op: Str, a: N, b: N, loc: Loc) -> Expr {
        let mut left = self.value(a, None);
        let is_logic = op == "&&" || op == "||";
        let want = matches!(b.kind, Syntax::Name(name) if is_here(name)).then(|| if is_logic { basic(Head::Bool) } else { left.ty });
        let mut right = self.value(b, want);
        let (a, b) = (left.ty.now(), right.ty.now());
        let bool = basic(Head::Bool);
        let made = |ty, left, right| Expr { loc, ty, kind: Kind::Binary(op, Box::new(left), Box::new(right)) };
        let is_order = matches!(op, "<" | ">" | "<=" | ">=");
        let is_silent = a.is_silent() || b.is_silent();
        if op == "&&" || op == "||" {
            if let Some(t) = [a, b].into_iter().find(|t| !fits(bool, t)) {
                return self.report(loc, format!("`{}` needs Bool, got {t}", if op == "&&" { "and" } else { "or" }));
            }
            return made(bool, left, right);
        }
        // An Int and a Float are compared as they are, so nothing gets lost.
        let is_mixed = matches!((a.head, b.head), (Head::Int, Head::Float) | (Head::Float, Head::Int));
        let (x, y) = (a.to_string(), b.to_string());
        let before = self.errors.len();
        if op == "==" || op == "!=" {
            if is_silent { return made(bool, left, right) }
            if !is_mixed && !self.alike(&mut left, &mut right, loc) && !fits(right.ty, left.ty) {
                if self.errors.len() == before {
                    let hint = match (a.head, b.head) {
                        (Head::Option, _) | (_, Head::Option) => ". Compare it with `Some(...)`, or look into it with `match`",
                        (Head::Result, _) | (_, Head::Result) => ". Compare it with `Ok(...)`, or look into it with `match`",
                        _ => "",
                    };
                    self.report(loc, format!("{x} and {y} are never equal{hint}"));
                }
                return self.nothing(loc);
            }
            self.needs_equality(loc, a, &format!("what stands beside `{op}`"));
            return made(bool, left, right);
        }
        if is_silent {
            let t = [a, b].into_iter().find(|t| !t.is_silent()).unwrap_or_else(invalid);
            return made(if is_order { bool } else { t }, left, right);
        }
        if a.is_unknown() && b.is_unknown() {
            if let Some(message) = builtins::riddle(&left).or(builtins::riddle(&right)) { return self.report(loc, message) }
        }
        let ability = if is_order { Ability::Ord } else { Ability::Num };
        for t in [a, b] {
            if let Head::Param(p) = t.head {
                if !p.bounds.contains(&ability) {
                    return self.report(loc, format!("`{0}` can be any type, so `{op}` may not work on it. Ask for it in the signature: {0}: {ability}", p.name));
                }
            }
        }
        if !(is_order && is_mixed) && !self.alike(&mut left, &mut right, loc) {
            if self.errors.len() > before { return self.nothing(loc) }
            if is_order { return self.report(loc, format!("cannot compare {x} with {y}")) }
            let is_text_and_bytes = [a.head, b.head].contains(&Head::Text) && [a.head, b.head].contains(&Head::Bytes);
            let boxed = [a, b].map(builtins::take_out).into_iter().find(|h| !h.is_empty());
            let hint = if let Some(hint) = boxed { hint } else if op == "+" && is_text_and_bytes { "; `strings.bytes` turns a string into bytes" } else if op == "+" && (a.head == Head::Text || b.head == Head::Text) { "; convert with strings.from(...), or put the values into one string: `\"#{a} #{b}\"`" } else { "" };
            return self.report(loc, format!("cannot apply `{op}` to {x} and {y}{hint}"));
        }
        let t = left.ty.now();
        if !t.can(ability) && !(op == "+" && matches!(t.head, Head::Text | Head::Bytes | Head::List)) {
            return self.report(loc, if is_order { format!("cannot compare {x} with {y}") } else { format!("cannot apply `{op}` to {x} and {y}{}", builtins::take_out(t)) });
        }
        if is_order { return made(bool, left, right) }
        // 1 / 2 is a division of whole numbers, wherever it goes.
        made(if t.head == Head::Number { t.fix() } else { t }, left, right)
    }

    fn try_out(&mut self, value: N, loc: Loc) -> Expr {
        let e = self.known(value);
        let t = e.ty.now();
        if t.is_silent() { return e }
        let is_result = t.head == Head::Result;
        if !is_result && t.head != Head::Option { return self.report(loc, builtins::unknown_or(t, format!("`?` needs a Result or Option, got {t}"))) }
        if self.is_line() {
            let way = if is_result { "results" } else { "options" };
            return self.report(loc, format!("there is nothing around this line that `?` could leave. `{way}.unwrap` gives the value, or crashes"));
        }
        if self.b.f.is_test && self.b.lambda.is_none() { return self.or_fail(e, t, is_result, loc) }
        let (ret, name) = self.returns();
        if ret.is_unknown() {
            let inner = self.fresh();
            fits(ret, of(t.head, if is_result { vec![inner, t.args[1]] } else { vec![inner] }));
        }
        let ret = ret.now();
        if ret.head != t.head && ret.head != Head::Invalid {
            let (what, needs) = if is_result { ("the error", "a Result") } else { ("None", "an Option") };
            let hint = if !is_result && ret.head == Head::Result { ". `options.ok_or` turns an Option into a Result" } else { "" };
            let back = if ret.head == Head::Unit { "nothing".into() } else { ret.to_string() };
            return self.report(loc, format!("`?` leaves {name} with {what}, so {name} has to return {needs}, not {back}{hint}"));
        }
        if is_result && ret.head == Head::Result {
            let (x, y) = (ret.args[1].to_string(), t.args[1].to_string());
            if !fits(ret.args[1], t.args[1]) {
                return self.report(loc, format!("{name} fails with {x}, but this fails with {y}. Turn one into the other with results.map_err"));
            }
        }
        Expr { loc, ty: t.args[0], kind: Kind::Try(Box::new(e), ret) }
    }

    /// `?` in a test: there is nobody to give the error to, so the test fails with it.
    fn or_fail(&mut self, value: Expr, t: Ty, is_result: bool, loc: Loc) -> Expr {
        let made = |ty, kind| Expr { loc, ty, kind };
        let (text, never) = (basic(Head::Text), basic(Head::Never));
        let v = new_var("value", t.args[0], loc, true);
        let shape = |name, parts| Pattern::Shape(ShapePattern { name, shape: None, ty: value.ty, parts });
        let (bad, why) = if is_result {
            let e = new_var("error", t.args[1], loc, true);
            let parts = vec![made(text, Kind::Text("this failed: ")), made(t.args[1], Kind::Var(e))];
            (shape("Err", vec![Pattern::Bind(e)]), made(text, Kind::Template(parts)))
        } else {
            (shape("None", vec![]), made(text, Kind::Text("this was None")))
        };
        let good = shape(if is_result { "Ok" } else { "Some" }, vec![Pattern::Bind(v)]);
        let arm = |pattern, e: Expr| Arm { loc, patterns: vec![pattern], is_wrong: false, when: None, body: Block { loc, ty: e.ty, body: vec![e], points: vec![] } };
        let arms = vec![arm(good, made(t.args[0], Kind::Var(v))), arm(bad, made(never, Kind::Builtin("panic", vec![why])))];
        made(t.args[0], Kind::Match(vec![value], arms))
    }

    fn index(&mut self, object: N, i: N, loc: Loc) -> Expr {
        let object = self.known(object);
        let mut i = self.value(i, None);
        let t = object.ty.now();
        if t.is_silent() { return object }
        let ty = match t.head {
            Head::Map => {
                i = self.fit(i, t.args[0], "this map");
                t.args[1]
            }
            Head::List if !fits(basic(Head::Int), i.ty) => return self.report(loc, format!("an index must be Int, got {}{}", i.ty, if i.ty.now().head == Head::List { ". A part of a list is `lists.slice(list, from, to)`" } else { "" })),
            Head::List => t.args[0],
            Head::Tuple => {
                let at = match &i.kind { Kind::Number(n) => n.whole().filter(|n| (0..t.args.len() as i128).contains(n)), _ => None };
                let Some(at) = at else {
                    return self.report(loc, format!("a position in a tuple is a number from 0 to {}, written out", t.args.len() - 1));
                };
                t.args[at as usize]
            }
            Head::Text => return self.report(loc, NO_POSITIONS),
            Head::Bytes => return self.report(loc, "Bytes have no `[...]`: `bytes.at` gives the byte at a position, if there is one"),
            _ => return self.report(loc, builtins::unknown_or(t, format!("cannot index {t}"))),
        };
        Expr { loc, ty, kind: Kind::Builtin("index", vec![object, i]) }
    }

    pub fn field_of(&mut self, object: Expr, name: Str, loc: Loc) -> Expr {
        let t = object.ty.now();
        if is_here(name) { self.offer_members(t) }
        let ty = match (t.head, name) {
            (Head::Invalid | Head::Never, _) => return object,
            (Head::Address(_), "name") => basic(Head::Text),
            (Head::Address(_), _) => return self.report(loc, "an address has nothing but a `name`"),
            (Head::Def(def), _) => match def.shared.all().iter().find(|f| f.name == name) {
                Some(f) => {
                    let ty = f.ty.fill(&def.params, &t.args);
                    if let Some(s) = def.shapes.all().first() { self.mark(loc, name, Thing::Field(*f, *s, ty)) }
                    ty
                }
                None => {
                    let own = if let Kind::Var(v) = object.kind { v.shape.get().filter(|s| s.def == def) } else { None };
                    if let Some((s, f)) = own.and_then(|s| Some((s, s.fields[s.field(name)?]))) {
                        let ty = f.ty.fill(&def.params, &t.args);
                        self.mark(loc, name, Thing::Field(f, s, ty));
                        return Expr { loc, ty, kind: Kind::Field(Box::new(object), name) };
                    }
                    let some: Vec<Str> = def.shapes.all().iter().filter(|s| s.field(name).is_some()).map(|s| s.name).collect();
                    if some.is_empty() { return self.no_field(loc, def.name, name, def.shapes.all().iter().flat_map(|s| s.fields.iter().map(|f| f.name)).collect()) }
                    let verb = if some.len() > 1 { "have" } else { "has" };
                    return self.report(loc, format!("only {} {verb} `{name}`, so look first which {} it is", some.join(", "), def.name));
                }
            },
            _ => {
                let hint = self.in_library(t, name).unwrap_or_default();
                return self.report(loc, builtins::unknown_or(t, format!("{t} has no field `{name}`{hint}")));
            }
        };
        Expr { loc, ty, kind: Kind::Field(Box::new(object), name) }
    }

    /// `User.age`: a field on its own, without a value that has it. None if this is no type.
    fn field_itself(&mut self, object: N, name: Str, loc: Loc) -> Option<Expr> {
        let (m, of) = match object.kind {
            Syntax::Name(of) if syntax::is_upper(of) && self.b.find(of).is_none() && self.of_actor(of).is_none() => (None, of),
            Syntax::Field(module, of) if syntax::is_upper(of) => (Some(self.space(module)?), of),
            _ => return None,
        };
        // A constant can be written like a type.
        if m.unwrap_or(self.m).globals.borrow().contains_key(of) { return None }
        let is_type = |m: &Ref<Module>| type_named(of)(*m).is_some();
        if !m.map_or_else(|| self.b.f.type_params.iter().any(|p| p.name == of) || self.modules.iter().any(is_type), |m| is_type(&m)) { return None }
        if m.is_none() && self.b.f.type_params.iter().any(|p| p.name == of) {
            return Some(self.report(loc, format!("`{of}` can be any type, so nobody knows whether it has a field `{name}`. `reflection.fields` lists those that it has")));
        }
        let found = match m { Some(m) => self.inside(m, of, type_named(of), object.loc), None => self.reach(of, type_named(of), object.loc) };
        let Ok(found) = found else { return Some(self.nothing(loc)) };
        // What its parameters are shows where the field is used.
        let t = found.map_or(invalid(), |found| {
            let count = match &found { Ok(def) => def.params.len(), Err(alias) => alias.node.params.len() };
            let args = (0..count).map(|_| self.fresh()).collect();
            self.declared_type(found, of, args, object.loc).now()
        });
        if t.is(Head::Invalid) { return Some(self.nothing(loc)) }
        let Some(def) = t.def().filter(|d| d.is_struct()) else {
            return Some(self.report(loc, format!("`{of}` is no struct, so there is no field `{of}.{name}`")));
        };
        if is_here(name) { self.offer_members(t) }
        let shape = def.shapes.all()[0];
        let Some(i) = shape.field(name) else { return Some(self.no_field(loc, def.name, name, shape.fields.iter().map(|f| f.name).collect())) };
        let ty = shape.fields[i].ty.fill(&def.params, &t.now().args);
        self.mark(loc, name, Thing::Field(shape.fields[i], shape, ty));
        // What is compared with it is the value, if there is one.
        let value = if ty.is(Head::Option) { ty.now().args[0] } else { ty };
        let kind = self.library("reflection")?.types.borrow()["FieldOf"];
        let args = vec![Expr { loc, ty: super::of(Head::Type, vec![t]), kind: Kind::Nothing }, Expr { loc, ty: basic(Head::Text), kind: Kind::Text(name) }];
        Some(Expr { loc, ty: super::of(Head::Def(kind), vec![t, value]), kind: Kind::Builtin("reflection_field", args) })
    }

    fn with(&mut self, object: N, changes: &'static [syntax::Arg], loc: Loc) -> Expr {
        let mut object = self.known(object);
        let t = object.ty.now();
        if t.is_silent() { return object }
        if !t.def().is_some_and(|d| !d.is_new()) { return self.report(loc, format!("{t} has no fields to change")) }
        let mut values: Vec<(Str, Expr)> = vec![];
        for c in changes {
            let name = c.name.unwrap();
            if values.iter().any(|v| v.0 == name) { self.report(loc, format!("`{name}` is given twice")); }
            let field = self.field_of(object, name, c.loc);
            let Kind::Field(back, _) = field.kind else { return field };
            object = *back;
            values.push((name, self.fitting(c.value, field.ty, &quoted(name))));
        }
        Expr { loc, ty: t, kind: Kind::With(Box::new(object), values) }
    }

    // ---- names

    /// The module a name stands for, as in users.name_of.
    pub fn space(&self, n: N) -> Option<Ref<Module>> {
        let Syntax::Name(name) = n.kind else { return None };
        if self.b.find(name).is_some() || self.m.funcs.borrow().contains_key(name) || self.m.globals.borrow().contains_key(name) || self.of_actor(name).is_some() {
            return None;
        }
        let m = self.m.imports.borrow().get(name).copied();
        let Some(m) = m.or_else(|| self.library(name)) else {
            let t = self.trait_here(name)?;
            self.mark(n.loc, name, Thing::Trait(t));
            return Some(t.space);
        };
        self.uses(m, name, n.loc);
        self.mark(n.loc, name, Thing::Module(m));
        Some(m)
    }

    fn name(&mut self, name: Str, loc: Loc, want: Option<Ty>) -> Expr {
        if let Some(v) = self.b.find(name) {
            v.used.set(true);
            self.mark(loc, name, Thing::Var(v));
            return Expr { loc, ty: v.ty, kind: Kind::Var(v) };
        }
        match self.of_actor(name) {
            Some(OfActor::Param(p)) => {
                self.mark(loc, name, Thing::Var(p));
                return Expr { loc, ty: p.ty, kind: Kind::Param(p) };
            }
            Some(OfActor::State(s)) => {
                self.mark(loc, name, Thing::State(s));
                return Expr { loc, ty: s.ty, kind: Kind::State(s) };
            }
            None => {}
        }
        if name == "self" {
            return match self.b.actor {
                Some(a) => Expr { loc, ty: basic(Head::Address(Some(a))), kind: Kind::Own },
                None => self.report(loc, "`self` is the address of an actor, and works in its handlers"),
            };
        }
        self.named(None, name, loc, want)
    }

    /// What a name outside functions stands for. m is the module in front of it.
    pub fn named(&mut self, m: Option<Ref<Module>>, name: Str, loc: Loc, want: Option<Ty>) -> Expr {
        let within = m.unwrap_or(self.m);
        if within.is_library && within.name == "time" && name == "infinity" {
            self.mark(loc, name, Thing::Builtin("infinity"));
            return Expr { loc, ty: basic(Head::Infinity), kind: Kind::Nothing };
        }
        let global = within.globals.borrow().get(name).copied();
        if let Some(g) = global {
            if let Some(m) = m.filter(|m| !g.is_pub && *m != self.m) { return self.report(loc, format!("`{name}` is private to module `{}`", m.name)) }
            self.mark(loc, name, Thing::Global(g, within));
            let Some(ty) = g.ty.get() else { return self.report(loc, format!("`{name}` gets its value further down")) };
            self.b.f.reads.borrow_mut().insert(g);
            return Expr { loc, ty, kind: Kind::Global(g) };
        }
        let takes = want.map(|w| w.now()).filter(|w| w.head == Head::Function).map(|w| w.args.len() - 1);
        let all = within.funcs.borrow().get(name).cloned();
        if let Some(all) = all {
            let mut f = all[0];
            if all.len() > 1 {
                let Some(n) = takes else {
                    return self.report(loc, format!("there are several functions called `{name}`, and nothing says how many arguments this one gets"));
                };
                match all.iter().find(|f| f.params.len() == n) {
                    Some(found) => f = *found,
                    None => return self.report(loc, format!("no clause of `{name}` takes {}", counted(n, "argument"))),
                }
            }
            if let Some(m) = m.filter(|_| !f.is_pub) { return self.report(loc, format!("`{name}` is private to module `{}`", m.name)) }
            if f.in_rust.is_some() { return self.as_function(f.params.len(), loc, want, |c, args| c.call_named(m, name, args, loc, None)) }
            self.mark(loc, name, Thing::Func(f));
            self.b.f.calls.borrow_mut().insert(f);
            let types = self.instance(f, loc);
            let parts = f.params.iter().map(|p| p.ty).chain([f.ret]).map(|t| t.fill(&f.type_params, &types)).collect();
            return Expr { loc, ty: of(Head::Function, parts), kind: Kind::Func(f, types) };
        }
        if syntax::is_upper(name) && want.is_some_and(|w| w.is(Head::Type)) { return self.type_itself(m, name, loc) }
        if syntax::is_upper(name) {
            match self.shape_in(m, name, loc) {
                Ok(Some(s)) if s.fields.is_empty() => return self.make(s, vec![], loc, want),
                Ok(Some(s)) if s.def.is_new() || s.goes_in_order() => return self.as_function(s.fields.len(), loc, want, |c, args| c.make(s, args, loc, None)),
                Ok(Some(s)) => return self.report(loc, format!("`{name}` is made by name, like `{}`", pattern::like(s, "..."))),
                Err(e) => return e,
                Ok(None) => {}
            }
        }
        if let Some(m) = m.filter(|_| is_here(name)) { self.offer_module(m, true) }
        if let Some(m) = m { return self.missing(m, name, loc) }
        if let Some(r) = self.registry(name) { return self.as_function(1, loc, want, |c, args| c.address_at(r, args, loc)) }
        if self.is_builtin(name) {
            let n = self.builtins[name].params.len();
            return self.as_function(n, loc, want, |c, args| c.builtin(name, args, loc, None));
        }
        self.wanted = want;
        let out = self.undefined(name, loc);
        self.wanted = None;
        out
    }

    pub fn undefined(&mut self, name: Str, loc: Loc) -> Expr {
        if is_here(name) { self.offer_names() }
        if let Some(message) = self.about_traits(name) { return self.report(loc, message) }
        let owner = self.modules.iter().copied().find(|m| {
            *m != self.m && !m.is_library && (m.funcs.borrow().contains_key(name) || m.globals.borrow().contains_key(name)
                || m.shapes.borrow().contains_key(name) || m.actors.borrow().contains_key(name))
        });
        let message = if let Some(m) = owner {
            let is_imported = self.m.imports.borrow().get(m.name) == Some(&m);
            if is_imported { format!("`{name}` belongs to module `{0}`: write `{0}.{name}`", m.name) } else { format!("`{name}` belongs to module `{}` and is not imported here", m.name) }
        } else if self.m.actors.borrow().contains_key(name) {
            format!("`{name}` is an actor: start it with spawn")
        } else if self.library(name).is_some() {
            format!("`{name}` is a module: write `{name}.` and one of its functions")
        } else if let Some(hint) = self.moved_to(name) {
            hint
        } else if let Some(way) = builtins::made_with(name) {
            format!("`{name}` is a type, and no function that converts: {way}")
        } else if let Some(hint) = syntax::foreign_name(name) {
            format!("`{name}` is not a word in Eciton: {hint}")
        } else {
            let hint = self.meant(name, "", |c| c.offer_all_names());
            format!("`{name}` is not defined{hint}")
        };
        self.report(loc, message)
    }

    /// Wraps something that can only be called into a function without a name.
    fn as_function(&mut self, n: usize, loc: Loc, want: Option<Ty>, call: impl FnOnce(&mut Self, Vec<Arg>) -> Expr) -> Expr {
        let hints = want.map(|w| w.now()).filter(|w| w.head == Head::Function && w.args.len() == n + 1);
        let params: Vec<Ref<Var>> = (0..n).map(|i| {
            let ty = hints.map_or_else(|| self.fresh(), |h| h.args[i]);
            new_var("argument", ty, loc, true)
        }).collect();
        let args = params.iter().map(|v| Arg::Done(Expr { loc, ty: v.ty, kind: Kind::Var(*v) })).collect();
        let e = call(self, args);
        let ret = e.ty;
        let types = params.iter().map(|v| v.ty).chain([ret]).collect();
        Expr { loc, ty: of(Head::Function, types), kind: Kind::Lambda(params, ret, Block { loc, ty: ret, body: vec![e], points: vec![] }) }
    }

    /// Finds a shape for a pattern: here, or public in an imported module.
    pub fn find_shape(&mut self, name: Str, loc: Loc) -> Result<Option<Ref<Shape>>, Expr> {
        self.reach(name, |m| m.shapes.borrow().get(name).map(|s| (*s, s.def.is_pub)), loc)
    }

    /// Finds a shape for an expression. It needs its module in front only if several imported ones have that name.
    pub fn shape_in(&mut self, m: Option<Ref<Module>>, name: Str, loc: Loc) -> Result<Option<Ref<Shape>>, Expr> {
        let Some(m) = m else { return self.find_shape(name, loc) };
        let found = m.shapes.borrow().get(name).copied();
        match found.filter(|s| !s.def.is_pub) {
            Some(_) => Err(self.report(loc, format!("`{name}` is private to module `{}`", m.name))),
            None => Ok(found),
        }
    }
}

/// Whether nothing in a condition can become something else, and the first name in it. A call can give another value every time.
fn stays_as_it_is(e: &Expr) -> Option<Str> {
    fn names(e: &Expr, all: &mut Vec<Str>) -> bool {
        match &e.kind {
            Kind::Var(v) | Kind::Param(v) => { all.push(v.name); true }
            Kind::State(s) => { all.push(s.name); true }
            Kind::Number(_) | Kind::Text(_) | Kind::Bool(_) => true,
            Kind::Field(of, _) | Kind::Unary(_, of) | Kind::Widen(of) => names(of, all),
            Kind::Binary(_, a, b) => names(a, all) && names(b, all),
            _ => false,
        }
    }
    let mut all = vec![];
    if names(e, &mut all) { all.first().copied() } else { None }
}
