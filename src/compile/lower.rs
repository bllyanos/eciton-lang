//! From the checked program to the tree that machine code is made of. Every function
//! is written out once for each set of types it is used with, names are numbers, and
//! a lambda says what it takes along from outside.

use super::tree::{self, Actor, Expr, Function, Handler, Op, Program, Super};
use crate::check::{self, basic, of, Block, Func, Head, Kind, Message, Over, Ref, Size, Start, State, Stored, Ty, TypeParam, Var};
use crate::rt::bytes::{self, Around};
use crate::rt::rules::{Limit, Rule};
use crate::rt::values::{Form, Names, Shape};
use crate::syntax::{self, Number, Restart, Str};
use std::collections::HashMap;

/// A type, and maybe a shape and a field in it.
type Place = (usize, Option<usize>, Option<usize>);

/// So many functions and types mean that there is no end to them.
const MOST: usize = 50_000;

/// So many parts in one type mean the same.
const LARGEST: usize = 1000;

/// What a name inside a function stands for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Var(Ref<Var>),
    State(Ref<State>),
    Own,
}

/// The function that is being written.
#[derive(Clone)]
struct Context {
    at: usize,
    name: Str,
    file: Str,
    line: u32,
    type_params: Vec<Ref<TypeParam>>, // and what they stand for here
    types: Vec<Ty>,
    vars: HashMap<Key, usize>,
    kinds: Vec<usize>,
    params: usize,
    state: HashMap<Key, usize>, // of the actor around it
    is_inner: bool,             // it stands inside of the one before it
    captures: Vec<Expr>,        // what comes from outside, as it is called out there
    taken: Vec<usize>,          // and in here
    source: Option<Ref<Func>>,  // if it may be written as a loop, see `tail`
    gathers: Option<usize>,     // the function this one gathers for. What it has is in name 0
}

#[derive(Clone)]
enum Job {
    Function(Ref<Func>),
    /// The same with one more argument: what stands before the result.
    Gathering(Ref<Func>),
    Default(Ref<check::Field>),
    Handler(Ref<Func>),
}

/// A message with type parameters, and what they stand for.
#[derive(Clone)]
struct Instance {
    of: usize, // the handler
    types: Vec<Ty>,
    forms: Vec<usize>,
    made: Handler,
}

/// What is known so far. `eciton repl` adds to it, so everything keeps its number.
#[derive(Clone)]
pub struct Lowerer {
    forms: Vec<Form>,
    form_at: HashMap<(Head, Vec<usize>), usize>,
    closure_at: HashMap<Vec<usize>, usize>,
    functions: Vec<Option<Function>>, // those that did not go out yet, behind so many others
    done: usize,
    function_at: HashMap<(Ref<Func>, Vec<usize>), usize>,
    gathering_at: HashMap<usize, usize>, // by the function it is for
    default_at: HashMap<(Ref<check::Field>, usize), usize>,
    queue: Vec<(Context, Job)>,
    globals: HashMap<Ref<check::Global>, usize>,
    numbers: HashMap<Ref<check::Global>, i64>, // constants that are one word in the source, so nobody has to look them up
    global_types: Vec<usize>,
    kept_defaults: HashMap<(usize, usize, usize), usize>, // the constant for a type, a shape and a field
    places: HashMap<Place, i64>, // of types, shapes and fields that something looks at
    annotations: HashMap<Ref<check::Annotation>, i64>,
    notes: Vec<(i64, i64, usize)>,
    rules: Option<Ref<check::Trait>>, // `validations.Rules`
    rules_at: Vec<(usize, usize)>, // the types with an impl of that, and the constants for it
    schemas: super::schema::Names,
    c: Vec<&'static crate::rt::c::Function>,
    first: Vec<Expr>, // gives those constants their values
    actors: HashMap<Ref<check::Actor>, usize>,
    all_actors: Vec<Ref<check::Actor>>,
    made: Vec<Option<Actor>>,
    instances: Vec<Vec<Instance>>, // by actor
    needed: Vec<bool>, // which of them something starts or writes to
    stack: Vec<Context>,
    endless: Option<Str>,
}

/// What the receiver finds a message by.
fn message_name(f: &Func) -> Str {
    if matches!(f.name, "Down" | "Ready") { f.name } else { crate::syntax::keep(format!("{}/{}", f.name, f.params.len())) }
}

fn unused(name: Str) -> Actor {
    Actor { name, home: String::new(), is_quiet: false, params: vec![], state: vec![], init: None, handlers: vec![], sup: None, keeps: vec![] }
}

/// Those of the library have no file, so their module says where they stand.
fn named(f: Ref<Func>) -> Str {
    if f.module.is_library { syntax::keep(format!("{}.{}", f.module.name, f.name)) } else { f.name }
}

pub fn lower(p: check::Program) -> Result<Program, String> {
    Lowerer::new().add(p)
}

impl Lowerer {
    pub fn new() -> Lowerer {
        let mut l = Lowerer {
            forms: vec![], form_at: HashMap::new(), closure_at: HashMap::new(), functions: vec![], function_at: HashMap::new(),
            gathering_at: HashMap::new(), default_at: HashMap::new(), queue: vec![], globals: HashMap::new(), numbers: HashMap::new(), global_types: vec![], kept_defaults: HashMap::new(), places: HashMap::new(), annotations: HashMap::new(), notes: vec![], rules: None, rules_at: vec![], schemas: Default::default(), c: vec![], first: vec![], actors: HashMap::new(), all_actors: vec![], made: vec![], done: 0, instances: vec![], needed: vec![], stack: vec![], endless: None,
        };
        // The runtime makes values of these types by itself. Unit has to be the first.
        for h in OWN { l.ty(basic(h)); }
        l
    }

    /// Everything in there that is not known yet, and what it needs.
    pub fn add(&mut self, p: check::Program) -> Result<Program, String> {
        let l = self;
        let [_, _, address, down, _] = OWN.map(|h| l.ty(basic(h)));
        for a in p.modules.iter().flat_map(|m| m.all_actors.borrow().clone()) {
            if l.actors.contains_key(&a) { continue }
            l.actors.insert(a, l.all_actors.len());
            l.all_actors.push(a);
            // What stands in the library is only made if somebody uses it.
            l.needed.push(!a.module.is_library);
            l.instances.push(vec![]);
            l.made.push(None);
        }
        let all = l.all_actors.clone();
        l.rules = p.modules.iter().find(|m| m.is_library && m.name == "validations").map(|m| m.traits.borrow()["Rules"]);
        let mut keeps: Vec<Option<Vec<usize>>> = all.iter().map(|_| None).collect();
        let mut keeps_of = |i: usize| keeps[i].get_or_insert_with(|| {
            let is_kept = |p: &check::Actor| p.is_protocol() && !all[i].is_supervisor();
            (0..all.len()).filter(|k| *k != i && is_kept(&all[*k]) && check::lacks(all[i], all[*k]).is_none()).collect()
        }).clone();

        let mut c = l.new_function("a constant", "", 0);
        let constants = c.at;
        c.is_inner = false;
        l.stack.push(c);
        let mut body = vec![];
        for k in &p.constants {
            l.top().file = k.module.file;
            let made = l.expr(&k.made);
            if let (Op::Let(_, value), [(g, _)]) = (&made.op, &k.globals[..]) && let Op::Int(n) = value.op { l.numbers.insert(*g, n); }
            body.push(made);
            for (g, v) in &k.globals {
                let ty = l.ty(v.ty);
                let at = l.global_types.len();
                l.globals.insert(*g, at);
                let value = l.read(Key::Var(*v), v.ty, 0);
                body.push(stmt(0, Op::SetGlobal(at, Box::new(value))));
                l.global_types.push(ty);
            }
        }
        l.finish(basic(Head::Unit), stmt(0, Op::Block(body)));
        let main = p.main.map(|f| if f.ret.is(Head::Result) { l.main_that_can_fail(f) } else { l.instance(f, vec![]) });
        let tests = p.tests.iter().map(|t| (t.name, t.module.file, l.instance(*t, vec![]))).collect();
        loop {
            let next = (0..all.len()).find(|i| l.needed[*i] && l.made[*i].is_none());
            if let Some(i) = next {
                l.made[i] = Some(l.actor(all[i]));
                continue;
            }
            let Some((c, job)) = l.queue.pop() else {
                // What is sent to a protocol can arrive at everybody who keeps it.
                for i in (0..all.len()).filter(|i| l.needed[*i] && !all[*i].is_protocol()).collect::<Vec<_>>() {
                    for p in keeps_of(i) {
                        for n in 0..l.instances[p].len() {
                            let (of, types) = (l.instances[p][n].of, l.instances[p][n].types.clone());
                            let sent = all[p].handlers.all()[of].func;
                            let own = all[i].handlers.all().iter().position(|h| h.func.is_same_message(&sent)).unwrap();
                            l.handler_at(i, own, types);
                        }
                    }
                }
                if l.queue.is_empty() { break }
                continue;
            };
            l.stack.push(c);
            match job {
                Job::Function(f) => l.function(f),
                Job::Gathering(f) => {
                    let list = l.ty(f.ret);
                    let c = l.top();
                    c.kinds.push(list);
                    c.params = 1;
                    l.function(f);
                }
                Job::Default(f) => {
                    let body = l.expr(f.default.get().unwrap());
                    l.finish(f.ty, body);
                }
                Job::Handler(f) => l.handler(f),
            }
            if l.endless.is_some() { break }
        }
        if let Some(name) = l.endless.take() { return Err(format!("`{name}` needs itself with ever new types, so there is no end to it")) }
        // A constant can read data too, so the defaults for that come first.
        let first = std::mem::take(&mut l.first);
        let prepare = (!first.is_empty()).then(|| l.calls(first));
        let start = l.calls(prepare.into_iter().chain([constants]).map(|f| stmt(0, Op::Call(f, vec![]))).collect());
        let mut forms = l.forms.clone();
        for ((form, shape, field), constant) in &l.kept_defaults {
            if let Form::Shapes { shapes, .. } = &mut forms[*form] { shapes[*shape].defaults.push((*field, *constant)) }
        }
        Ok(Program {
            shown: p.shown,
            forms, functions: l.new_functions(), registries: p.registries.iter().map(|r| (r.name, r.holds.map(|a| l.actors[&a]), r.across.then(|| format!("{}.{}", r.module.name, r.name)))).collect(),
            actors: all.iter().enumerate().map(|(i, a)| {
                let mut made = l.made[i].clone().unwrap_or_else(|| unused(a.name));
                made.handlers.extend(l.instances[i].iter().map(|n| n.made.clone()));
                Actor { keeps: keeps_of(i), ..made }
            }).collect(), globals: l.global_types.clone(), constants: start, prepare, notes: l.notes.clone(), rules: l.rules_at.clone(), c: l.c.clone(), main, tests, address, down,
        })
    }

    /// The number of a constant, and that of its type.
    pub fn constant(&self, g: Ref<check::Global>) -> (usize, usize) {
        let at = self.globals[&g];
        (at, self.global_types[at])
    }

    /// A function for the runtime.
    fn calls(&mut self, body: Vec<Expr>) -> usize {
        let c = self.new_function("a constant", "", 0);
        let at = c.at;
        self.stack.push(c);
        self.finish(basic(Head::Unit), stmt(0, Op::Block(body)));
        at
    }

    /// The program crashed before all of `Program::prepare` was there, so the next one begins with it.
    pub fn prepare_again(&mut self, f: usize) { self.first.push(stmt(0, Op::Call(f, vec![]))) }

    fn new_functions(&mut self) -> Vec<Function> {
        self.done += self.functions.len();
        self.functions.drain(..).flatten().collect()
    }
}

const OWN: [Head; 5] = [Head::Unit, Head::Text, Head::Address(None), Head::Down, Head::Decimal];

impl Expr {
    /// Puts something behind a list or a text.
    fn plus(self, more: Expr) -> Expr {
        let (ty, line) = (self.ty, self.line);
        Expr { op: Op::Binary("+", Box::new(self), Box::new(more)), ty, line }
    }
}

/// Where an actor keeps what it was started with, and its state behind that.
fn slots(a: Ref<check::Actor>) -> HashMap<Key, usize> {
    let given = a.params.all().iter().map(|p| Key::Var(*p));
    given.chain(a.state.all().iter().map(|s| Key::State(*s))).enumerate().map(|(i, k)| (k, i)).collect()
}

/// Something without a value.
fn stmt(line: u32, op: Op) -> Expr {
    Expr { op, ty: 0, line }
}

/// Where a field stands in every shape of a type. A pattern may have looked at which one it is, and then the others
/// do not need to have it.
fn positions(all: &[Ref<check::Shape>], name: &str) -> Vec<usize> {
    let some = all.iter().find_map(|s| s.field(name)).expect("a field of this type");
    all.iter().map(|s| s.field(name).unwrap_or(some)).collect()
}

impl Lowerer {
    fn top(&mut self) -> &mut Context {
        self.stack.last_mut().unwrap()
    }

    /// A type with the parameters of this function filled in.
    fn filled(&self, t: Ty) -> Ty {
        self.stack.last().map_or(t.now(), |c| t.fill(&c.type_params, &c.types))
    }

    fn ty(&mut self, t: Ty) -> usize {
        self.full(self.filled(t))
    }

    fn full(&mut self, t: Ty) -> usize {
        let t = t.now();
        if let Some(def) = t.def().filter(|_| is_huge(t)) { self.endless = Some(def.name) }
        if self.endless.is_some() { return 0 }
        let head = match t.head {
            Head::Address(_) => Head::Address(None),
            Head::Never | Head::Invalid | Head::Open | Head::Number | Head::Param(_) => Head::Unit,
            head => head,
        };
        // All functions have one form.
        let args: Vec<usize> = if head == Head::Function { vec![] } else { t.args.iter().map(|a| self.full(a)).collect() };
        let key = (head, args.clone());
        if let Some(i) = self.form_at.get(&key) { return *i }
        let at = self.forms.len();
        if at > MOST {
            self.endless = Some(t.def().map_or("this", |d| d.name));
            return 0;
        }
        self.form_at.insert(key, at);
        self.forms.push(Form::Unit); // so it can hold itself
        let shape = |name: &str, types: &[usize]| Shape::new(name, types.iter().map(|t| (String::new(), *t)).collect());
        let shapes = |name: &str, shapes| Form::Shapes { name: name.into(), is_struct: false, shapes };
        self.forms[at] = match head {
            Head::Int => Form::Int,
            Head::Float => Form::Float,
            Head::Decimal => Form::Decimal,
            Head::Sized(size) => Form::Sized { name: size.to_string(), bits: size.bits, signed: size.signed },
            Head::Text => Form::Text,
            Head::Bytes => Form::Bytes,
            Head::Bool => Form::Bool,
            Head::Infinity => Form::Infinity,
            Head::Function => Form::Function,
            Head::Address(_) => Form::Address,
            Head::List => Form::List(args[0]),
            Head::Map => Form::Map(args[0], args[1]),
            Head::Tuple => shapes("", vec![shape("", &args)]),
            Head::Option => shapes("Option", vec![shape("Some", &args), shape("None", &[])]),
            Head::Result => shapes("Result", vec![shape("Ok", &args[..1]), shape("Err", &args[1..])]),
            Head::Down => {
                let parts = [Head::Address(None), Head::Text].map(|h| self.full(basic(h)));
                shapes("Down", vec![shape("Down", &parts)])
            }
            Head::Def(def) if def.is_caller() => Form::Caller(self.full(t.args[0])),
            Head::Def(def) if def.is_pointer() => Form::Pointer(def.name.into()),
            Head::Def(def) if def.is_table() => Form::Table(self.full(of(Head::Map, t.args.clone()))),
            Head::Def(def) => {
                let mut fields = |s: &check::Shape| s.fields.iter().map(|f| (f.name.to_string(), self.full(f.ty.fill(&def.params, &t.args)))).collect();
                if def.is_new() {
                    let inner: Vec<(String, usize)> = fields(&def.shapes.all()[0]);
                    Form::New(def.name.into(), inner[0].1, rules_in(&def.notes))
                } else {
                    let shapes = def.shapes.all().iter().map(|s| Shape { names: check::FORMATS.map(|f| names_in(f, s)), rules: rules_of(s), ..Shape::new(s.name, fields(s)) }).collect();
                    Form::Shapes { name: def.name.into(), is_struct: def.is_struct(), shapes }
                }
            }
            _ => Form::Unit,
        };
        at
    }

    /// The type of what a function takes along. The first word is where its code is.
    fn closure(&mut self, kinds: Vec<usize>) -> usize {
        *self.closure_at.entry(kinds).or_insert_with_key(|kinds| {
            let fields = [0].iter().chain(kinds).map(|t| (String::new(), *t)).collect();
            self.forms.push(Form::Shapes { name: "Function".into(), is_struct: false, shapes: vec![Shape::new("", fields)] });
            self.forms.len() - 1
        })
    }

    // ---- functions

    fn new_function(&mut self, name: Str, file: Str, line: u32) -> Context {
        let at = self.done + self.functions.len();
        if at > MOST { self.endless = Some(name) }
        self.functions.push(None);
        Context {
            at, name, file, line, type_params: vec![], types: vec![], vars: HashMap::new(), kinds: vec![], params: 0, state: HashMap::new(),
            is_inner: false, captures: vec![], taken: vec![], source: None, gathers: None,
        }
    }

    /// Puts the function away that was being written.
    fn finish(&mut self, ret: Ty, body: Expr) -> Context {
        let ret = self.ty(ret);
        let mut c = self.stack.pop().unwrap();
        let kinds = c.taken.iter().map(|v| c.kinds[*v]).collect();
        let closure = if c.is_inner { self.closure(kinds) } else { 0 };
        let mut f = Function {
            name: c.name, file: c.file, line: c.line, params: c.params, captures: std::mem::take(&mut c.taken), closure, vars: std::mem::take(&mut c.kinds), ret, body,
        };
        tree::find_last_uses(&mut f, c.state.len());
        self.functions[c.at - self.done] = Some(f);
        c
    }

    fn declare(&mut self, key: Key, t: Ty) -> usize {
        let kind = self.ty(t);
        let c = self.top();
        c.kinds.push(kind);
        c.vars.insert(key, c.kinds.len() - 1);
        c.kinds.len() - 1
    }

    fn variable(&mut self, v: Option<Ref<Var>>) -> Option<usize> {
        v.map(|v| self.declare(Key::Var(v), v.ty))
    }

    fn param(&mut self, v: Ref<Var>) {
        self.declare(Key::Var(v), v.ty);
        self.top().params += 1;
    }

    fn read(&mut self, key: Key, t: Ty, line: u32) -> Expr {
        let ty = self.ty(t);
        Expr { op: self.reach(self.stack.len() - 1, key, ty, line), ty, line }
    }

    /// Reaches for a name, also through the functions around this one.
    fn reach(&mut self, level: usize, key: Key, ty: usize, line: u32) -> Op {
        let c = &self.stack[level];
        if let Some(i) = c.vars.get(&key) { return Op::Var(*i, false) }
        if c.is_inner {
            let op = self.reach(level - 1, key, ty, line);
            let c = &mut self.stack[level];
            c.captures.push(Expr { op, ty, line });
            c.kinds.push(ty);
            let i = c.kinds.len() - 1;
            c.vars.insert(key, i);
            c.taken.push(i);
            return Op::Var(i, false);
        }
        if key == Key::Own { Op::Own } else { Op::State(c.state[&key], false) }
    }

    /// A function with its type parameters filled in.
    /// Calls main, and ends the program with its error if there is one.
    fn main_that_can_fail(&mut self, main: Ref<Func>) -> usize {
        let loc = main.loc;
        let of = |ty, kind| check::Expr { loc, ty, kind };
        let mut c = self.new_function(named(main), main.module.file, loc.line);
        let at = c.at;
        c.is_inner = false;
        self.stack.push(c);
        let error = main.ret.now().args[1];
        let v = Ref::new(Var { name: "error", ty: error, loc, used: true.into(), shape: None.into() });
        let text = of(basic(Head::Text), Kind::Template(vec![of(error, Kind::Var(v))]));
        let ends = of(basic(Head::Unit), Kind::Builtin("main_failed", vec![text]));
        let shape = |name, part| check::Pattern::Shape(check::ShapePattern { name, shape: None, ty: main.ret, parts: vec![part] });
        let arm = |pattern, body| check::Arm { loc, patterns: vec![pattern], is_wrong: false, when: None, body: Block { loc, ty: basic(Head::Unit), body, points: vec![] } };
        let arms = vec![arm(shape("Ok", check::Pattern::Any), vec![]), arm(shape("Err", check::Pattern::Bind(v)), vec![ends])];
        let body = self.expr(&of(basic(Head::Unit), Kind::Match(vec![of(main.ret, Kind::Call(main, vec![], vec![]))], arms)));
        self.finish(basic(Head::Unit), body);
        at
    }

    fn instance(&mut self, f: Ref<Func>, types: Vec<Ty>) -> usize {
        let types: Vec<Ty> = types.into_iter().map(|t| self.filled(t)).collect();
        if types.iter().any(|t| is_huge(t)) { self.endless = Some(f.name) }
        if self.endless.is_some() { return 0 }
        if let Some((of, i)) = f.of {
            // By now it is known whose version this is.
            let own = of.impl_for(types[0]).expect("an impl for every type");
            return self.instance(own.funcs.all()[i], types[0].now().args.clone());
        }
        let key = (f, types.iter().map(|t| self.full(t)).collect());
        if let Some(i) = self.function_at.get(&key) { return *i }
        // A crash around C belongs to whoever called.
        let c = self.new_function(named(f), if f.in_c.is_some() { "" } else { f.module.file }, f.loc.line);
        let at = c.at;
        self.function_at.insert(key, at);
        self.queue.push((Context { type_params: f.type_params.clone(), types, ..c }, Job::Function(f)));
        at
    }

    fn function(&mut self, f: Ref<Func>) {
        f.params.iter().for_each(|p| self.param(*p));
        if let Some(c) = f.in_c {
            let (line, ty) = (f.loc.line, self.ty(f.ret));
            let args = f.params.iter().map(|p| self.read(Key::Var(*p), p.ty, line)).collect();
            self.c.push(c.get());
            self.finish(f.ret, Expr { op: Op::C(self.c.len() - 1, args), ty, line });
            return;
        }
        let body = f.body.get().unwrap();
        let body = if matches!(self.filled(f.ret).head, Head::List | Head::Text) {
            self.top().source = Some(f);
            self.tail_block(body)
        } else {
            self.block(body)
        };
        self.finish(f.ret, body);
    }

    // A function that ends with `[x | itself(...)]` or `a + itself(...)` would need its
    // stack until the last call comes back. So it hands on what it has, and the last
    // call puts its result behind that. Every step still runs in the same order.

    /// The last thing a function does, which is what it gives back.
    fn tail(&mut self, e: &check::Expr) -> Expr {
        let (line, gathers) = (e.loc.line, self.top().gathers);
        let ty = self.ty(e.ty);
        let op = match &e.kind {
            Kind::If(cond, then, Some(other)) => Op::If(self.part(cond), Box::new(self.tail_block(then)), Some(Box::new(self.tail_block(other)))),
            Kind::Match(subjects, arms) if !subjects.iter().any(|s| self.never_comes(s)) => self.matches(subjects, arms, |l, b| l.tail_block(b)),
            Kind::List(items, Some(rest)) if self.is_itself(rest) => {
                let mut list = if gathers.is_some() { Op::Var(0, false) } else { Op::List(self.all(items), None) };
                if gathers.is_some() {
                    for i in items { list = Op::Runtime("append", vec![Expr { op: list, ty, line }, self.expr(i)]) }
                }
                return self.gather(Expr { op: list, ty, line }, rest);
            }
            Kind::Binary("+", a, b) if self.is_itself(b) => {
                let a = if gathers.is_some() { Expr { op: Op::Var(0, false), ty, line }.plus(self.expr(a)) } else { self.expr(a) };
                return self.gather(a, b);
            }
            _ if gathers.is_none() || e.ty.is(Head::Never) => return self.expr(e),
            _ if self.is_itself(e) => {
                let list = Op::Var(0, false);
                return self.gather(Expr { op: list, ty, line }, e);
            }
            _ => return Expr { op: Op::Var(0, false), ty, line }.plus(self.expr(e)),
        };
        Expr { op, ty, line }
    }

    fn tail_block(&mut self, b: &Block) -> Expr {
        let Some((last, first)) = b.body.split_last() else { return self.block(b) };
        let mut body = self.statements(b, first);
        body.extend(self.note(b, first.len()));
        body.push(self.tail(last));
        Expr { ty: self.ty(b.ty), line: b.loc.line, op: Op::Block(body) }
    }

    /// Whether this calls the function it stands in, with the same types.
    fn is_itself(&mut self, e: &check::Expr) -> bool {
        let Kind::Call(f, types, _) = &e.kind else { return false };
        let c = self.top();
        let at = c.gathers.unwrap_or(c.at);
        c.source == Some(*f) && self.instance(*f, types.clone()) == at
    }

    /// Calls the gathering version of the function, with what there is so far.
    fn gather(&mut self, list: Expr, call: &check::Expr) -> Expr {
        let Kind::Call(f, _, args) = &call.kind else { unreachable!() };
        let mut given = vec![list];
        given.extend(self.all(args));
        let c = self.top();
        let plain = c.gathers.unwrap_or(c.at);
        let at = self.gathering_at.get(&plain).copied().unwrap_or_else(|| {
            let (type_params, types) = (self.top().type_params.clone(), self.top().types.clone());
            let c = self.new_function(named(*f), f.module.file, f.loc.line);
            let at = c.at;
            self.gathering_at.insert(plain, at);
            self.queue.push((Context { type_params, types, gathers: Some(plain), ..c }, Job::Gathering(*f)));
            at
        });
        Expr { op: Op::Call(at, given), ty: self.ty(call.ty), line: call.loc.line }
    }

    fn default_of(&mut self, f: Ref<check::Field>, t: Ty, line: u32) -> Expr {
        let t = self.filled(t);
        let def = t.def().unwrap();
        let key = (f, self.full(t));
        let at = self.default_at.get(&key).copied().unwrap_or_else(|| {
            let c = self.new_function(def.name, def.module.file, f.default.get().unwrap().loc.line);
            let at = c.at;
            self.default_at.insert(key, at);
            self.queue.push((Context { type_params: def.params.clone(), types: t.args.clone(), ..c }, Job::Default(f)));
            at
        });
        Expr { op: Op::Call(at, vec![]), ty: self.full(f.ty.fill(&def.params, &t.args)), line }
    }

    /// Data can leave out fields with a default value. The runtime takes that from a constant.
    fn keep_defaults(&mut self, t: Ty, line: u32, seen: &mut Vec<usize>) {
        let t = t.now();
        let form = self.full(t);
        if self.endless.is_some() || seen.contains(&form) { return }
        seen.push(form);
        for a in &t.args { self.keep_defaults(a, line, seen) }
        let Some(def) = t.def() else { return };
        for (i, s) in def.shapes.all().iter().enumerate() {
            for (j, f) in s.fields.iter().enumerate() {
                self.keep_defaults(f.ty.fill(&def.params, &t.args), line, seen);
                if f.default.get().is_none() || self.kept_defaults.contains_key(&(form, i, j)) { continue }
                let value = self.default_of(*f, t, line);
                let at = self.global_types.len();
                self.global_types.push(value.ty);
                self.kept_defaults.insert((form, i, j), at);
                self.first.push(stmt(0, Op::SetGlobal(at, Box::new(value))));
            }
        }
    }

    /// Finds every type in this one that has an `impl Rules`. The runtime goes through a value and
    /// gives back functions that list the rules of a part. It makes them from a constant, which is
    /// such a function without a value in it.
    fn keep_rules(&mut self, t: Ty, line: u32, seen: &mut Vec<usize>) {
        let t = t.now();
        let form = self.full(t);
        if self.endless.is_some() || seen.contains(&form) { return }
        seen.push(form);
        for a in &t.args { self.keep_rules(a, line, seen) }
        let Some(def) = t.def() else { return };
        for f in def.shapes.all().iter().flat_map(|s| &s.fields) { self.keep_rules(f.ty.fill(&def.params, &t.args), line, seen) }
        let Some(of) = self.rules.filter(|r| check::no_impl(t, *r).is_none()) else { return };
        if self.rules_at.iter().any(|r| r.0 == form) { return }
        let list = of.funcs()[0];
        let ask = self.inner("rules", line, &[], list.ret, |l| {
            let nothing = Expr { op: Op::Int(0), ty: form, line };
            let ty = l.ty(list.ret);
            let at = l.instance(list, vec![t]);
            let c = l.top();
            c.kinds.push(form);
            c.taken.push(0);
            c.captures.push(nothing);
            Expr { op: Op::Call(at, vec![Expr { op: Op::Var(0, false), ty: form, line }]), ty, line }
        });
        let at = self.global_types.len();
        self.global_types.push(ask.ty);
        self.rules_at.push((form, at));
        self.first.push(stmt(0, Op::SetGlobal(at, Box::new(ask))));
    }

    /// The number of a type, or of a shape or a field in it. What is noted there is kept.
    fn place_of(&mut self, t: Ty, shape: Option<usize>, field: Option<usize>) -> i64 {
        let t = self.filled(t);
        let key = (self.full(t), shape, field);
        if let Some(n) = self.places.get(&key) { return *n }
        let n = self.places.len() as i64;
        self.places.insert(key, n);
        let Some(def) = t.def() else { return n };
        let notes = match (shape, field) {
            (Some(s), Some(f)) => &def.shapes.all()[s].fields[f].notes,
            (Some(s), None) if !def.is_struct() => &def.shapes.all()[s].notes,
            _ => &def.notes,
        };
        for note in notes.get().into_iter().flatten() {
            let mut args = self.all(&note.args);
            let value = match args.len() {
                0 => Expr { ty: self.ty(basic(Head::Unit)), op: Op::Int(0), line: note.of.loc.line },
                1 => args.remove(0),
                _ => {
                    let ty = self.ty(of(Head::Tuple, note.of.params.all().iter().map(|p| p.ty).collect()));
                    Expr { ty, op: Op::Make(0, args.into_iter().enumerate().collect()), line: note.of.loc.line }
                }
            };
            let count = self.annotations.len() as i64;
            let id = *self.annotations.entry(note.of).or_insert(count);
            let at = self.global_types.len();
            self.global_types.push(value.ty);
            self.first.push(stmt(0, Op::SetGlobal(at, Box::new(value))));
            self.notes.push((n, id, at));
        }
        n
    }

    /// Writes down what `reflection` says about a type.
    fn about_type(&mut self, e: &check::Expr, t: Ty, line: u32) -> Expr {
        let Kind::Builtin(what, args) = &e.kind else { unreachable!() };
        let t = self.filled(t).args[0].now();
        let ty = self.ty(e.ty);
        let text = |l: &mut Self, s: String| Expr { ty: l.ty(basic(Head::Text)), op: Op::Text(syntax::keep(s)), line };
        let def = t.def();
        let op = match *what {
            "reflection_field" => {
                let Kind::Text(name) = args[1].kind else { unreachable!() };
                let i = def.unwrap().shapes.all()[0].field(name).unwrap();
                return self.field_at(t, 0, i, e.ty, line);
            }
            "reflection_name" => return text(self, format!("{t:#}")),
            "reflection_docs" => return text(self, def.map_or(String::new(), |d| d.module.comment(d.notes_begin))),
            "reflection_variants" => {
                let def = def.filter(|d| !d.is_new());
                let item = e.ty.now().args[0];
                let fields_type = item.def().unwrap().shapes.all()[0].fields[3].ty;
                let count = def.map_or(0, |d| d.shapes.all().len());
                Op::List((0..count).map(|i| {
                    let (def, s) = (def.unwrap(), def.unwrap().shapes.all()[i]);
                    let begins = if def.is_struct() { def.notes_begin } else { s.begins };
                    let place = self.place_of(t, Some(i), None);
                    let parts = vec![
                        Expr { ty: self.ty(basic(Head::Int)), op: Op::Int(place), line }, text(self, s.name.into()), text(self, def.module.own_comment(begins)),
                        self.fields_of(t, i, fields_type, line),
                    ];
                    Expr { ty: self.ty(item), op: Op::Make(0, parts.into_iter().enumerate().collect()), line }
                }).collect(), None)
            }
            _ => match def {
                Some(d) if d.is_struct() => return self.fields_of(t, 0, e.ty, line),
                _ => {
                    let why = text(self, format!("{t} is no struct, so it has no fields of its own"));
                    return Expr { ty, op: Op::Runtime("panic", vec![why]), line };
                }
            },
        };
        Expr { ty, op, line }
    }

    fn fields_of(&mut self, t: Ty, shape: usize, list: Ty, line: u32) -> Expr {
        let item = list.now().args[0];
        let count = t.def().unwrap().shapes.all()[shape].fields.len();
        let items = (0..count).map(|i| self.field_at(t, shape, i, item, line)).collect();
        Expr { ty: self.ty(list), op: Op::List(items, None), line }
    }

    /// One field, as a `Field` or a `FieldOf`, which have the same parts.
    fn field_at(&mut self, t: Ty, shape: usize, i: usize, item: Ty, line: u32) -> Expr {
        let def = t.def().unwrap();
        let f = def.shapes.all()[shape].fields[i];
        let text = |l: &mut Self, s: String| Expr { ty: l.ty(basic(Head::Text)), op: Op::Text(syntax::keep(s)), line };
        let place = self.place_of(t, Some(shape), Some(i));
        let default = match f.default.get() {
            Some(d) if check::is_written_out(d) => {
                let value = self.default_of(f, t, line);
                let shown = Expr { ty: self.ty(basic(Head::Text)), op: Op::Runtime("str", vec![value]), line };
                Op::Make(0, vec![(0, shown)])
            }
            _ => Op::Make(1, vec![]),
        };
        let parts = vec![
            Expr { ty: self.ty(basic(Head::Int)), op: Op::Int(place), line }, text(self, f.name.into()), text(self, format!("{:#}", f.ty.fill(&def.params, &t.args))),
            Expr { ty: self.ty(of(Head::Option, vec![basic(Head::Text)])), op: default, line }, text(self, def.module.own_comment(f.begins)),
        ];
        Expr { ty: self.ty(item), op: Op::Make(0, parts.into_iter().enumerate().collect()), line }
    }

    /// A function that stands inside of another one.
    fn inner(&mut self, name: Str, line: u32, params: &[Ref<Var>], ret: Ty, body: impl FnOnce(&mut Self) -> Expr) -> Expr {
        let around = self.stack.last().unwrap();
        let (file, type_params, types) = (around.file, around.type_params.clone(), around.types.clone());
        let c = self.new_function(name, file, line);
        let at = c.at;
        self.stack.push(Context { type_params, types, is_inner: true, ..c });
        params.iter().for_each(|p| self.param(*p));
        let body = body(self);
        let captures = self.finish(ret, body).captures;
        Expr { op: Op::Lambda(at, captures), ty: self.ty(of_function()), line }
    }

    /// Something that runs on its own or later, and gives nothing back.
    fn thunk(&mut self, name: Str, line: u32, body: impl FnOnce(&mut Self) -> Expr) -> Expr {
        self.inner(name, line, &[], basic(Head::Unit), |l| {
            let e = body(l);
            stmt(line, Op::Block(vec![e]))
        })
    }

    fn actor_at(&mut self, a: Ref<check::Actor>) -> usize {
        let i = self.actors[&a];
        self.needed[i] = true;
        i
    }

    fn actor(&mut self, a: Ref<check::Actor>) -> Actor {
        let home = format!("{}.{}", a.module.name, a.name);
        if a.is_protocol() {
            let handlers = a.handlers.all().iter().map(|h| {
                if !h.func.type_params.is_empty() { return Handler { name: h.func.name, params: vec![], ret: 0, func: None } }
                let params = h.func.params.iter().map(|p| self.ty(p.ty)).collect();
                Handler { name: message_name(&h.func), params, ret: self.ty(h.func.ret), func: None }
            }).collect();
            return Actor { home, handlers, ..unused(a.name) };
        }
        let c = self.new_function(a.name, a.module.file, a.loc.line);
        let init = c.at;
        self.stack.push(c);
        let mut params = vec![];
        for p in a.params.all() { params.push(self.ty(p.ty)) }
        let mut out = Actor { name: a.name, home, is_quiet: a.module.is_library && !matches!(a.name, "Database" | "OpenFile"), params, state: vec![], init: Some(init), handlers: vec![], sup: None, keeps: vec![] };
        if let Some(sup) = a.sup.get() {
            a.params.all().iter().for_each(|p| self.param(*p));
            let children = sup.children.iter().map(|k| {
                let (actor, args, address) = self.start(&k.start);
                let restart = match k.restart { Restart::Always => 0, Restart::OnCrash => 1, Restart::Never => 2 };
                tree::Child { line: k.loc.line, actor, args, address: address.map(|e| *e), restart }
            }).collect();
            let own = self.actor_at(a);
            self.finish(basic(Head::Unit), stmt(a.loc.line, Op::Plan(own, children)));
            let (count, per) = sup.limit.unwrap_or((3, 5000));
            out.sup = Some(Super { strategy: sup.strategy, count: count as usize, per: per as u64 });
            return out;
        }
        let (slots, before) = (slots(a), a.params.all().len());
        self.top().state = slots.clone();
        let first = a.state.all().iter().enumerate().map(|(i, s)| {
            out.state.push(self.ty(s.ty));
            let value = self.expr(s.first.get().unwrap());
            stmt(value.line, Op::SetState(before + i, Box::new(value)))
        }).collect();
        self.finish(basic(Head::Unit), stmt(0, Op::Block(first)));
        for h in a.handlers.all() {
            let f = h.func;
            if !f.type_params.is_empty() {
                // This one is only there for its place. Its instances come behind all others.
                out.handlers.push(Handler { name: f.name, params: vec![], ret: 0, func: None });
                continue;
            }
            let c = self.handler_of(a, f);
            let func = c.at;
            self.stack.push(c);
            let params = f.params.iter().map(|p| self.ty(p.ty)).collect();
            let ret = self.ty(f.ret);
            self.handler(f);
            out.handlers.push(Handler { name: message_name(&f), params, ret, func: Some(func) });
        }
        out
    }

    fn handler_of(&mut self, a: Ref<check::Actor>, f: Ref<Func>) -> Context {
        let name = crate::syntax::keep(format!("{}.{}", a.name, f.name));
        Context { state: slots(a), ..self.new_function(name, a.module.file, f.loc.line) }
    }

    fn handler(&mut self, f: Ref<Func>) {
        f.params.iter().for_each(|p| self.param(*p));
        let body = self.block(f.body.get().unwrap());
        self.finish(f.ret, body);
    }

    /// Where a handler of an actor stands, with its type parameters filled in.
    fn handler_at(&mut self, actor: usize, of: usize, types: Vec<Ty>) -> usize {
        let a = self.all_actors[actor];
        let f = a.handlers.all()[of].func;
        if f.type_params.is_empty() { return of }
        let types: Vec<Ty> = types.into_iter().map(|t| self.filled(t)).collect();
        if types.iter().any(|t| is_huge(t)) { self.endless = Some(f.name) }
        if self.endless.is_some() { return 0 }
        let forms: Vec<usize> = types.iter().map(|t| self.full(t)).collect();
        let before = a.handlers.all().len();
        if let Some(i) = self.instances[actor].iter().position(|n| n.of == of && n.forms == forms) { return before + i }
        let mut ty = |t: Ty| self.full(t.fill(&f.type_params, &types));
        let (params, ret) = (f.params.iter().map(|p| ty(p.ty)).collect(), ty(f.ret));
        // The receiver finds it by its name, also if it was sent to a protocol.
        let name = crate::syntax::keep(format!("{}{forms:?}", message_name(&f)));
        let func = (!a.is_protocol()).then(|| {
            let c = self.handler_of(a, f);
            let at = c.at;
            self.queue.push((Context { type_params: f.type_params.clone(), types: types.clone(), ..c }, Job::Handler(f)));
            at
        });
        self.instances[actor].push(Instance { of, types, forms, made: Handler { name, params, ret, func } });
        before + self.instances[actor].len() - 1
    }

    // ---- expressions

    fn all(&mut self, exprs: &[check::Expr]) -> Vec<Expr> {
        exprs.iter().map(|e| self.expr(e)).collect()
    }

    fn part(&mut self, e: &check::Expr) -> Box<Expr> {
        Box::new(self.expr(e))
    }

    fn maybe(&mut self, e: &Option<Box<check::Expr>>) -> Option<Box<Expr>> {
        e.as_ref().map(|e| self.part(e))
    }

    fn block(&mut self, b: &Block) -> Expr {
        Expr { ty: self.ty(b.ty), line: b.loc.line, op: Op::Block(self.statements(b, &b.body)) }
    }

    fn statements(&mut self, b: &Block, some: &[check::Expr]) -> Vec<Expr> {
        if b.points.is_empty() { return self.all(some) }
        some.iter().enumerate().flat_map(|(i, e)| [self.note(b, i), Some(self.expr(e))]).flatten().collect()
    }

    /// That the program comes to this statement.
    fn note(&self, b: &Block, i: usize) -> Option<Expr> {
        Some(stmt(b.loc.line, Op::Note(crate::coverage::place((*b.points.get(i)?)?))))
    }

    fn start(&mut self, s: &Start) -> (usize, Vec<Expr>, Option<Box<Expr>>) {
        (self.actor_at(s.actor), self.all(&s.args), self.maybe(&s.address))
    }

    fn message(&mut self, m: &Message) -> tree::Message {
        let to = self.part(&m.to);
        self.message_to(m, to)
    }

    fn message_to(&mut self, m: &Message, to: Box<Expr>) -> tree::Message {
        let actor = self.actor_at(m.actor);
        tree::Message { to, actor, handler: self.handler_at(actor, m.handler, m.types.clone()), args: self.all(&m.args), time: self.maybe(&m.time) }
    }

    fn number(&self, n: &Number, t: Ty) -> Op {
        match (n, self.filled(t).head) {
            (Number::Float(x), _) => Op::Int(x.to_bits() as i64),
            (Number::Whole(n), Head::Float) => Op::Int(n.parse::<f64>().unwrap().to_bits() as i64),
            (Number::Whole(n), Head::Decimal) => Op::Decimal(n.clone()),
            (n, _) => Op::Int(n.whole().unwrap() as i64),
        }
    }

    /// The parts are written in the order they run, as a name has to be there before it
    /// is read.
    fn expr(&mut self, e: &check::Expr) -> Expr {
        let line = e.loc.line;
        let op = match &e.kind {
            Kind::Number(n) => self.number(n, e.ty),
            Kind::Text(s) => Op::Text(s),
            Kind::Bytes(b) => Op::Bytes(b),
            Kind::Bool(b) => Op::Int(*b as i64),
            Kind::Nothing => Op::Int(if e.ty.is(Head::Infinity) { i64::MAX } else { 0 }),
            Kind::Var(v) | Kind::Param(v) => return self.read(Key::Var(*v), v.ty, line),
            Kind::State(s) => return self.read(Key::State(*s), s.ty, line),
            Kind::Own => return self.read(Key::Own, e.ty, line),
            Kind::Global(g) => self.numbers.get(g).map_or_else(|| Op::Global(self.globals[g]), |n| Op::Int(*n)),
            Kind::Func(f, types) => Op::Function(self.instance(*f, types.clone())),
            Kind::Call(f, types, args) => {
                let args = self.all(args);
                Op::Call(self.instance(*f, types.clone()), args)
            }
            Kind::CallValue(f, args) => Op::CallValue(self.part(f), self.all(args)),
            Kind::Builtin("reflection_name" | "reflection_field" | "reflection_docs" | "reflection_fields" | "reflection_variants", args) => return self.about_type(e, args[0].ty, line),
            // Only the type of the example matters.
            Kind::Builtin("openapi_schema", args) => {
                let t = self.filled(args[0].ty);
                Op::Text(syntax::keep(super::schema::of(t, &mut self.schemas)))
            }
            Kind::NoteOf(what, a) => {
                let count = self.annotations.len() as i64;
                let id = *self.annotations.entry(*a).or_insert(count);
                let int = |l: &mut Self, n| Expr { ty: l.ty(basic(Head::Int)), op: Op::Int(n), line };
                let place = if what.ty.is(Head::Type) {
                    let t = self.filled(what.ty).args[0];
                    let n = self.place_of(t, None, None);
                    int(self, n)
                } else {
                    let what = self.part(what);
                    Expr { ty: self.ty(basic(Head::Int)), op: Op::Get(what, vec![0]), line }
                };
                let id = int(self, id);
                Op::Runtime("reflection_find", vec![place, id])
            }
            Kind::Builtin(name, args) => {
                if matches!(*name, "json_read" | "csv_build" | "yaml_read" | "validations_read" | "validations_read_form" | "reflection_build" | "args_fit" | "sqlite_query" | "sqlite_first" | "sqlite_query_plain" | "sqlite_first_plain") {
                    let t = self.filled(e.ty);
                    self.keep_defaults(t.args[0], line, &mut vec![]);
                }
                if *name == "validations_steps" {
                    let t = self.filled(args[0].ty);
                    self.keep_rules(t, line, &mut vec![]);
                }
                // Which type to make is known from the result.
                let args = if matches!(*name, "reflection_build" | "args_fit") { &args[1..] } else { args };
                self.builtin(name, args)
            }
            Kind::Make(shape, parts) if shape.def.is_new() => Op::Same(self.part(parts[0].1.as_ref().unwrap())),
            Kind::Make(shape, parts) => Op::Make(shape.index, parts.iter().map(|(i, value)| {
                (*i, match value { Some(value) => self.expr(value), None => self.default_of(shape.fields[*i], e.ty, line) })
            }).collect()),
            Kind::Field(object, name) => {
                let t = self.filled(object.ty);
                let object = self.part(object);
                match t.head {
                    Head::Address(_) => Op::Runtime("name", vec![*object]),
                    Head::Def(def) if def.is_new() => Op::Same(object),
                    _ => Op::Get(object, positions(t.def().unwrap().shapes.all(), name)),
                }
            }
            Kind::With(object, changes) => {
                let shapes = self.filled(object.ty).def().unwrap();
                let all = shapes.shapes.all();
                let by_name: Vec<_> = changes.iter().map(|(name, _)| positions(all, name)).collect();
                let places = (0..all.len()).map(|i| by_name.iter().map(|p| p[i]).collect()).collect();
                let object = self.part(object);
                Op::With(object, places, changes.iter().map(|(_, value)| self.expr(value)).collect())
            }
            Kind::List(items, rest) => Op::List(self.all(items), self.maybe(rest)),
            Kind::Map(entries) => Op::Map(entries.iter().map(|(k, v)| (self.expr(k), self.expr(v))).collect()),
            Kind::Tuple(items) => Op::Make(0, self.all(items).into_iter().enumerate().collect()),
            Kind::Packed(tuple, stored) => {
                let how: &'static Vec<i64> = Box::leak(Box::new(stored.iter().map(how_stored).collect()));
                let how = Expr { ty: self.ty(basic(Head::Int)), op: Op::Int(how as *const Vec<i64> as i64), line };
                Op::Runtime("bytes_pack", vec![*self.part(tuple), how])
            }
            Kind::Template(parts) => Op::Runtime("template", self.all(parts)),
            Kind::Html(parts) => Op::Runtime("html", self.all(parts)),
            Kind::Binary(op, a, b) => Op::Binary(op, self.part(a), self.part(b)),
            Kind::Unary("-", value) => Op::Negative(self.part(value)),
            Kind::Unary(_, value) => Op::Not(self.part(value)),
            Kind::Widen(value) => match &value.kind {
                Kind::Number(n) => self.number(n, e.ty),
                _ => Op::Widen(self.part(value)),
            },
            Kind::If(cond, then, other) => {
                let (cond, then) = (self.part(cond), Box::new(self.block(then)));
                Op::If(cond, then, other.as_ref().map(|b| Box::new(self.block(b))))
            }
            Kind::Match(subjects, _) if subjects.iter().any(|s| self.never_comes(s)) => Op::Block(self.all(subjects)),
            Kind::Match(subjects, arms) => self.matches(subjects, arms, |l, b| l.block(b)),
            Kind::Lambda(params, ret, body) => {
                let name = self.top().name;
                return self.inner(name, line, params, ret, |l| l.block(body));
            }
            Kind::Try(value, leave) => Op::Try(self.part(value), self.ty(leave)),
            Kind::Address(r, name) => Op::Address(r.index, self.part(name)),
            Kind::Registered(r) => Op::Registered(r.index),
            Kind::LeadsTo(who, a) => {
                let kind = Expr { ty: self.ty(basic(Head::Int)), op: Op::Int(self.actors[a] as i64), line };
                Op::Runtime("address_as", vec![*self.part(who), kind])
            }
            Kind::Spawn(start, under, unless_taken) => {
                let (actor, args, address) = self.start(start);
                Op::Spawn(actor, args, address, self.maybe(under), *unless_taken)
            }
            Kind::SpawnCall(f, types, args) => {
                // The arguments are worked out here, and the new task takes them along.
                let mut body = vec![];
                let mut given = vec![];
                for a in args {
                    let v = Ref::new(Var { name: "argument", ty: a.ty, loc: a.loc, used: true.into(), shape: None.into() });
                    let value = self.part(a);
                    body.push(stmt(line, Op::Let(self.variable(Some(v)), value)));
                    given.push(v);
                }
                let task = self.thunk(f.name, line, |l| {
                    let args = given.iter().map(|v| l.read(Key::Var(*v), v.ty, line)).collect();
                    Expr { ty: l.ty(f.ret.fill(&f.type_params, types)), op: Op::Call(l.instance(*f, types.clone()), args), line }
                });
                let ty = self.ty(e.ty);
                body.push(Expr { op: Op::SpawnFunction(Box::new(task), f.name), ty, line });
                Op::Block(body)
            }
            Kind::Send(m) if !e.ty.is(Head::Unit) => {
                let v = Ref::new(Var { name: "to", ty: m.to.ty, loc: e.loc, used: true.into(), shape: None.into() });
                let to = self.part(&m.to);
                let first = stmt(line, Op::Let(self.variable(Some(v)), to));
                let again = Box::new(self.read(Key::Var(v), v.ty, line));
                let sent = self.message_to(m, again);
                Op::Block(vec![first, stmt(line, Op::Send(sent)), self.read(Key::Var(v), v.ty, line)])
            }
            Kind::Send(m) => Op::Send(self.message(m)),
            Kind::Ask(m) => Op::Ask(self.message(m)),
            Kind::Receive(arms, after) => {
                let down = self.ty(basic(Head::Down));
                let arms = self.arms(arms);
                let after = after.as_ref().map(|(limit, body)| (self.part(limit), Box::new(self.block(body))));
                let (limit, body) = after.unzip();
                Op::Receive(down, arms, limit, body)
            }
            Kind::Let(v, value) => {
                let value = self.part(value);
                Op::Let(self.variable(*v), value)
            }
            Kind::Take(pattern, value) => {
                let never = self.never_comes(value);
                let value = self.part(value);
                Op::Take(if never { vec![self.only_names(pattern)] } else { self.ways(std::slice::from_ref(pattern)).into_iter().flatten().collect() }, value)
            }
            Kind::Return(Some(value)) if self.top().source.is_some() => Op::Return(Some(Box::new(self.tail(value)))),
            Kind::Return(value) => Op::Return(self.maybe(value)),
            Kind::Defer(value) => {
                let name = self.top().name;
                Op::Defer(Box::new(self.thunk(name, line, |l| l.expr(value))))
            }
            Kind::Next(s, value) => {
                let value = self.part(value);
                Op::Next(self.top().state[&Key::State(*s)], value)
            }
            Kind::Delegate(ret, value) => {
                let name = self.top().name;
                let work = self.inner(name, line, &[], *ret, |l| l.expr(value));
                Op::Delegate(Box::new(work), name, self.ty(*ret))
            }
            Kind::Reply(steps) => Op::Block(steps.iter().map(|s| self.expr(s)).collect()),
            Kind::Stop => Op::Stop,
            Kind::Watch { link, who } => Op::Watch(*link, self.part(who)),
            Kind::Break => Op::Break,
            Kind::Continue => Op::Continue,
            Kind::While(cond, body) => Op::While(self.maybe(cond), Box::new(self.block(body))),
            Kind::For { index, item, over: Over::Range(from, to), body } => {
                let (from, to) = (self.part(from), self.part(to));
                let (index, item) = (self.variable(*index), self.variable(*item));
                Op::Range { index, item, from, to, body: Box::new(self.block(body)) }
            }
            Kind::For { over: Over::Value(over), .. } if self.never_comes(over) => Op::Block(vec![self.expr(over)]),
            Kind::For { index, item, over: Over::Value(over), body } => {
                let over = self.part(over);
                let (index, item) = (self.variable(*index), self.variable(*item));
                Op::Each { index, item, over, body: Box::new(self.block(body)) }
            }
        };
        Expr { op, ty: self.ty(e.ty), line }
    }

    fn builtin(&mut self, name: Str, args: &[check::Expr]) -> Op {
        if let ("index", [object, check::Expr { kind: Kind::Number(n), .. }]) = (name, args) {
            if object.ty.is(Head::Tuple) { return Op::Get(self.part(object), vec![n.whole().unwrap() as usize]) }
        }
        let args = self.all(args);
        match name {
            "Some" | "Ok" => Op::Make(0, args.into_iter().enumerate().collect()),
            "None" | "Err" => Op::Make(1, args.into_iter().enumerate().collect()),
            _ => Op::Runtime(name, args),
        }
    }

    /// `match (a, b) do` never makes the tuple if every branch takes it apart.
    fn matches(&mut self, subjects: &[check::Expr], arms: &[check::Arm], body: impl Fn(&mut Self, &Block) -> Expr) -> Op {
        use check::Pattern as P;
        let apart: Vec<Option<&Vec<check::Expr>>> = subjects.iter().enumerate().map(|(i, s)| match &s.kind {
            Kind::Tuple(items) if arms.iter().all(|a| ways(&a.patterns).iter().all(|w| matches!(w[i], P::Tuple(..) | P::Any))) => Some(items),
            _ => None,
        }).collect();
        let values = subjects.iter().zip(&apart).flat_map(|(s, items)| match items {
            Some(items) => self.all(items),
            None => vec![self.expr(s)],
        }).collect();
        let mut made = self.arms_with(arms, body);
        for way in made.iter_mut().flat_map(|a| &mut a.ways) {
            *way = std::mem::take(way).into_iter().zip(&apart).flat_map(|(p, items)| match (p, items) {
                (tree::Pattern::Shape(_, _, parts), Some(_)) => parts,
                (_, Some(items)) => items.iter().map(|_| tree::Pattern::Any).collect(),
                (p, None) => vec![p],
            }).collect();
        }
        Op::Match(values, made)
    }

    fn arms(&mut self, arms: &[check::Arm]) -> Vec<tree::Arm> {
        self.arms_with(arms, |l, b| l.block(b))
    }

    fn arms_with(&mut self, arms: &[check::Arm], body: impl Fn(&mut Self, &Block) -> Expr) -> Vec<tree::Arm> {
        arms.iter().map(|a| tree::Arm {
            ways: self.ways(&a.patterns),
            when: a.when.as_ref().map(|w| self.expr(w)),
            body: body(self, &a.body),
        }).collect()
    }

    fn ways(&mut self, patterns: &[check::Pattern]) -> Vec<Vec<tree::Pattern>> {
        patterns.iter().for_each(|p| p.each_name(&mut |v| { self.declare(Key::Var(v), v.ty); }));
        ways(patterns).iter().map(|w| w.iter().map(|p| self.pattern(p)).collect()).collect()
    }

    /// The name of a pattern, which is there already if it stands on another side of an `or`.
    fn declared(&mut self, v: Ref<Var>) -> usize {
        match self.top().vars.get(&Key::Var(v)) { Some(i) => *i, None => self.declare(Key::Var(v), v.ty) }
    }

    /// Whether there never is such a value, as after `panic`. Then nobody knows its type, and what
    /// would be done with it is left out.
    fn never_comes(&self, e: &check::Expr) -> bool {
        matches!(self.filled(e.ty).head, Head::Never | Head::Invalid)
    }

    /// The names of a pattern, for code that stands below and never runs.
    fn only_names(&mut self, p: &check::Pattern) -> tree::Pattern {
        let mut out = tree::Pattern::Any;
        p.each_name(&mut |v| out = tree::Pattern::Whole(Box::new(std::mem::replace(&mut out, tree::Pattern::Any)), self.declare(Key::Var(v), v.ty)));
        out
    }

    fn pattern(&mut self, p: &check::Pattern) -> tree::Pattern {
        use check::Pattern as P;
        let all = |l: &mut Self, list: &[P]| list.iter().map(|p| l.pattern(p)).collect();
        let literal = |ty, op| tree::Pattern::Same(Box::new(Expr { op, ty, line: 0 }));
        match p {
            P::Any => tree::Pattern::Any,
            P::Or(_) => unreachable!("taken apart before"),
            P::Bind(v) => tree::Pattern::Bind(self.declared(*v)),
            P::Whole(p, v) => tree::Pattern::Whole(Box::new(self.pattern(p)), self.declared(*v)),
            P::Number(n, t) => literal(self.ty(t), self.number(n, t)),
            P::Bytes(b) => literal(self.ty(basic(Head::Bytes)), Op::Bytes(b)),
            P::Text(s) => literal(self.ty(basic(Head::Text)), Op::Text(s)),
            P::Bool(b) => literal(self.ty(basic(Head::Bool)), Op::Int(*b as i64)),
            P::Join { is_text, before, part, after } => {
                let around = Box::leak(Box::new(Around { is_text: *is_text, before, after }));
                tree::Pattern::Join(around, Box::new(self.pattern(part)))
            }
            P::Packed(parts, rest) => {
                let parts = parts.iter().map(|(p, how)| {
                    let t = match how {
                        Stored::Bytes(_) => basic(Head::Bytes),
                        Stored::Bits(_) => basic(Head::Int),
                        Stored::Float { .. } => basic(Head::Float),
                        Stored::Number { bits, signed, .. } => basic(Head::Sized(Size { bits: *bits, signed: *signed })),
                    };
                    (self.pattern(p), self.ty(t), how.clone())
                }).collect();
                tree::Pattern::Packed(parts, rest.as_ref().map(|r| Box::new(self.pattern(r))))
            }
            P::Tuple(t, parts) => tree::Pattern::Shape(self.ty(t), 0, all(self, parts)),
            P::List(items, rest) => {
                let items = all(self, items);
                tree::Pattern::Items(items, rest.as_ref().map(|r| Box::new(self.pattern(r))))
            }
            P::Shape(s) if s.shape.is_some_and(|s| s.def.is_new()) => self.pattern(&s.parts[0]),
            P::Shape(s) => {
                let index = s.shape.map_or(matches!(s.name, "None" | "Err") as usize, |s| s.index);
                tree::Pattern::Shape(self.ty(s.ty), index, all(self, &s.parts))
            }
        }
    }
}

fn ways(patterns: &[check::Pattern]) -> Vec<Vec<check::Pattern>> {
    check::each_way(patterns).expect("the checker counted them")
}

/// What a format like JSON calls a shape, if something is noted there.
fn names_in(format: &str, s: &check::Shape) -> Option<Names> {
    let own = check::name_in(format, &s.notes);
    let fields: Vec<_> = s.fields.iter().map(|f| check::name_in(format, &f.notes)).collect();
    if own.is_none() && fields.iter().all(Option::is_none) { return None }
    Some(Names { own: own.unwrap_or(s.name).into(), fields: fields.iter().zip(&s.fields).map(|(n, f)| n.unwrap_or(f.name).into()).collect() })
}

/// The rules for every field, or nothing if there are none.
fn rules_of(s: &check::Shape) -> Vec<Vec<Rule>> {
    let all: Vec<_> = s.fields.iter().map(|f| rules_in(&f.notes)).collect();
    if all.iter().all(Vec::is_empty) { vec![] } else { all }
}

fn rules_in(notes: &check::Later<Vec<check::Note>>) -> Vec<Rule> {
    let Some(notes) = notes.get() else { return vec![] };
    notes.iter().filter(|n| check::is_rule(n)).map(|n| match n.of.name {
        "Min" => Rule::Min(limit_in(&n.args[0])),
        "Max" => Rule::Max(limit_in(&n.args[0])),
        "Email" => Rule::Email,
        "Pattern" => {
            let text = |i: usize| match n.args[i].kind { Kind::Text(s) => s, _ => unreachable!("a note is written out") };
            Rule::Pattern(crate::rt::regex::Regex::whole(text(0)).expect("the checker looked at it"), text(1).into())
        }
        _ => Rule::Url,
    }).collect()
}

fn limit_in(e: &check::Expr) -> Limit {
    fn number(e: &check::Expr) -> i64 {
        match &e.kind {
            Kind::Number(n) => n.whole().unwrap() as i64,
            Kind::Unary(_, x) => number(x).wrapping_neg(),
            _ => unreachable!("a limit is written out"),
        }
    }
    let Kind::Make(_, parts) = &e.kind else { unreachable!("a limit is made here") };
    let part = parts[0].1.as_ref().unwrap();
    if let Kind::Text(key) = part.kind { Limit::Config(key.into()) } else { Limit::Fixed(number(part)) }
}

fn is_huge(t: Ty) -> bool {
    fn count(t: Ty, left: &mut usize) {
        if *left == 0 { return }
        *left -= 1;
        t.now().args.iter().for_each(|a| count(a, left));
    }
    let mut left = LARGEST;
    count(t, &mut left);
    left == 0
}

/// Any function: they all have one form.
fn of_function() -> Ty {
    basic(Head::Function)
}

/// How a part of some bytes is stored, as `bytes::pack` and `bytes::number` read it: how many
/// bits, then whether they are only bits, have a sign, are a float, and begin with the lowest byte.
pub fn how_stored(how: &Stored) -> i64 {
    match how {
        Stored::Bytes(_) => 0,
        Stored::Bits(n) => *n as i64 | bytes::BITS,
        Stored::Float { bits, little } => *bits as i64 | bytes::FLOAT | if *little { bytes::LITTLE } else { 0 },
        Stored::Number { bits, signed, little } => *bits as i64 | if *signed { bytes::SIGNED } else { 0 } | if *little { bytes::LITTLE } else { 0 },
    }
}
