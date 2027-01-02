//! The tree that machine code is made of, and where each name is read for the last
//! time.

use crate::check::Stored;
use crate::rt::bytes::Around;
use crate::rt::values::Form;
use crate::syntax::Str;

pub struct Program {
    pub forms: Vec<Form>, // a type is the number of its form
    pub functions: Vec<Function>,
    pub registries: Vec<(Str, Option<usize>, Option<String>)>, // with what they hold, and what other nodes know them as
    pub actors: Vec<Actor>,
    pub globals: Vec<usize>,
    pub constants: usize, // the function that gives them their values
    pub prepare: Option<usize>, // the part of it for those that the compiler has added
    /// What stands at a place of a type, under an annotation, and the constant with that.
    pub notes: Vec<(i64, i64, usize)>,
    pub rules: Vec<(usize, usize)>, // types with an `impl Rules`, and the constants for that
    pub c: Vec<&'static crate::rt::c::Function>,
    pub main: Option<usize>,
    pub tests: Vec<(Str, Str, usize)>, // with their files
    pub shown: std::collections::HashMap<Str, String>, // files with another name for people
    pub address: usize,
    pub down: usize,
}

#[derive(Clone)]
pub struct Actor {
    pub name: Str,
    pub home: String, // the module and the name
    pub is_quiet: bool, // it works for others, who should not hear of it
    pub params: Vec<usize>,
    pub state: Vec<usize>,
    pub init: Option<usize>, // gives the state its first values, or plans a supervisor. Not for protocols
    pub handlers: Vec<Handler>,
    pub sup: Option<Super>,
    pub keeps: Vec<usize>, // these protocols
}

#[derive(Clone)]
pub struct Handler {
    pub name: Str,
    pub params: Vec<usize>,
    pub ret: usize,
    pub func: Option<usize>, // not for protocols
}

#[derive(Clone)]
pub struct Super {
    pub strategy: Str,
    pub count: usize,
    pub per: u64,
}

#[derive(Clone)]
pub struct Message {
    pub to: Part,
    pub actor: usize,
    pub handler: usize,
    pub args: Vec<Expr>,
    pub time: Maybe,
}

#[derive(Clone)]
pub struct Expr {
    pub op: Op,
    pub ty: usize,
    pub line: u32,
}

pub type Part = Box<Expr>;
pub type Maybe = Option<Box<Expr>>;

#[derive(Clone)]
pub enum Op {
    Int(i64),
    Text(Str),
    Bytes(&'static [u8]),
    Decimal(String),
    /// Where these stand, one behind the other.
    Numbers(Vec<i64>),
    /// The flag says that nobody reads it afterwards, so its value can be handed on.
    Var(usize, bool),
    State(usize, bool),
    Global(usize),
    Own, // `self`
    Function(usize),
    Lambda(usize, Vec<Expr>),
    Call(usize, Vec<Expr>),
    CallValue(Part, Vec<Expr>),
    Runtime(Str, Vec<Expr>),
    C(usize, Vec<Expr>),
    Make(usize, Vec<(usize, Expr)>),
    Get(Part, Vec<usize>), // where it is in each shape
    With(Part, Vec<Vec<usize>>, Vec<Expr>),
    List(Vec<Expr>, Maybe),
    Map(Vec<(Expr, Expr)>),
    Binary(Str, Part, Part),
    Negative(Part),
    Not(Part),
    Widen(Part),
    Same(Part), // another type for the same value
    Block(Vec<Expr>),
    If(Part, Part, Maybe),
    Match(Vec<Expr>, Vec<Arm>),
    Try(Part, usize),
    Address(usize, Part),
    Registered(usize),
    Spawn(usize, Vec<Expr>, Maybe, Maybe, bool),
    SpawnFunction(Part, Str),
    Delegate(Part, Str, usize), // the type of the reply
    Plan(usize, Vec<Child>),
    Send(Message),
    Ask(Message),
    Watch(bool, Part),
    Receive(usize, Vec<Arm>, Maybe, Maybe),
    Let(Option<usize>, Part),
    Take(Vec<Pattern>, Part), // the ways in which it can fit, of which one does
    Return(Maybe),
    Defer(Part),
    Next(usize, Part),
    SetState(usize, Part),
    SetGlobal(usize, Part),
    Stop,
    /// Writes a 1 to this place, see `coverage.rs`.
    Note(i64),
    Break,
    Continue,
    While(Maybe, Part),
    Range { index: Option<usize>, item: Option<usize>, from: Part, to: Part, body: Part },
    Each { index: Option<usize>, item: Option<usize>, over: Part, body: Part },
}

#[derive(Clone)]
pub struct Arm {
    /// Every way in which the values can fit: more than one if there is an `or`.
    pub ways: Vec<Vec<Pattern>>,
    pub when: Option<Expr>,
    pub body: Expr,
}

#[derive(Clone)]
pub struct Child {
    pub line: u32,
    pub actor: usize,
    pub args: Vec<Expr>,
    pub address: Option<Expr>,
    pub restart: i64,
}

#[derive(Clone)]
pub enum Pattern {
    Any,
    Bind(usize),
    Same(Box<Expr>),
    Shape(usize, usize, Vec<Pattern>),
    Items(Vec<Pattern>, Option<Box<Pattern>>),
    Whole(Box<Pattern>, usize),
    Join(&'static Around, Box<Pattern>),
    Packed(Vec<(Pattern, usize, Stored)>, Option<Box<Pattern>>), // with the type of each part
}

#[derive(Clone)]
pub struct Function {
    pub name: Str,
    pub file: Str, // none for the library
    pub line: u32,
    pub params: usize,
    pub captures: Vec<usize>,
    pub closure: usize, // the type of what it takes along, or 0
    pub vars: Vec<usize>,
    pub ret: usize,
    pub body: Expr,
}

// ---- last uses

/// What is still needed after a place in the code: names, parts of the state that
/// are read again, and parts of the state that the next message will find.
#[derive(Clone)]
struct Live {
    vars: Vec<bool>,
    read: Vec<bool>,
    kept: Vec<bool>,
}

impl Live {
    fn or(&mut self, other: &Live) {
        for (a, b) in [(&mut self.vars, &other.vars), (&mut self.read, &other.read), (&mut self.kept, &other.kept)] {
            a.iter_mut().zip(b).for_each(|(a, b)| *a |= b);
        }
    }
}

struct Finder {
    leaving: Live,           // when the function is left
    loops: Vec<Live>,        // when a turn of a loop is over
}

/// Goes through a function backwards. slots is how much state its actor has.
pub fn find_last_uses(f: &mut Function, slots: usize) {
    let end = Live { vars: vec![false; f.vars.len()], read: vec![false; slots], kept: vec![true; slots] };
    let mut finder = Finder { leaving: end.clone(), loops: vec![] };
    let mut live = end;
    finder.expr(&mut f.body, &mut live);
}

pub fn names(p: &Pattern, out: &mut Vec<usize>) {
    match p {
        Pattern::Bind(v) => out.push(*v),
        Pattern::Shape(_, _, parts) => parts.iter().for_each(|p| names(p, out)),
        Pattern::Items(parts, rest) => {
            parts.iter().for_each(|p| names(p, out));
            if let Some(r) = rest { names(r, out) }
        }
        Pattern::Join(_, p) => names(p, out),
        Pattern::Packed(parts, rest) => {
            parts.iter().for_each(|p| names(&p.0, out));
            if let Some(r) = rest { names(r, out) }
        }
        Pattern::Whole(p, v) => {
            names(p, out);
            out.push(*v);
        }
        _ => {}
    }
}

impl Finder {
    fn all<'a>(&mut self, list: impl DoubleEndedIterator<Item = &'a mut Expr>, live: &mut Live) {
        list.rev().for_each(|e| self.expr(e, live));
    }

    fn maybe(&mut self, e: &mut Maybe, live: &mut Live) {
        if let Some(e) = e { self.expr(e, live) }
    }

    fn arms(&mut self, arms: &mut [Arm], live: &mut Live, repeats: bool) {
        let after = live.clone();
        let nothing = Live { vars: vec![false; after.vars.len()], read: vec![false; after.read.len()], kept: vec![false; after.kept.len()] };
        let mut again = Uses { read: nothing, own: vec![] };
        if repeats { arms.iter().filter_map(|a| a.when.as_ref()).for_each(|w| again.expr(w)) }
        *live = again.read; // what is needed if no arm fits
        for a in arms.iter_mut().rev() {
            let mut inside = after.clone();
            self.expr(&mut a.body, &mut inside);
            live.or(&inside);
            if let Some(w) = &mut a.when {
                // It is asked again for the next way.
                if a.ways.len() > 1 {
                    let mut again = Uses { read: live.clone(), own: vec![] };
                    again.expr(w);
                    *live = again.read;
                }
                self.expr(w, live)
            }
        }
    }

    /// A loop needs what it reads from outside at every turn.
    fn repeated(&mut self, live: &mut Live, own: &[Option<usize>], parts: &mut [&mut Expr]) {
        let mut inside = Uses { read: live.clone(), own: own.iter().flatten().copied().collect() };
        parts.iter().for_each(|p| inside.expr(p));
        inside.own.iter().for_each(|v| inside.read.vars[*v] = false);
        inside.read.kept.fill(true);
        *live = inside.read;
        self.loops.push(live.clone());
        let mut turn = live.clone();
        parts.iter_mut().rev().for_each(|p| self.expr(p, &mut turn));
        self.loops.pop();
    }

    fn expr(&mut self, e: &mut Expr, live: &mut Live) {
        match &mut e.op {
            Op::Var(v, last) => {
                *last = !live.vars[*v];
                live.vars[*v] = true;
            }
            Op::State(i, last) => {
                *last = !live.read[*i] && !live.kept[*i];
                live.read[*i] = true;
            }
            Op::Next(i, value) => {
                live.kept[*i] = false;
                self.expr(value, live);
            }
            Op::Return(value) => {
                *live = self.leaving.clone();
                self.maybe(value, live);
            }
            Op::Try(value, _) => {
                live.or(&self.leaving.clone());
                self.expr(value, live);
            }
            Op::Stop => *live = self.leaving.clone(),
            Op::Break | Op::Continue => *live = self.loops.last().unwrap().clone(),
            Op::If(cond, then, other) => {
                let mut no = live.clone();
                self.expr(then, live);
                self.maybe(other, &mut no);
                live.or(&no);
                self.expr(cond, live);
            }
            Op::Binary("&&" | "||", a, b) => {
                let without = live.clone();
                self.expr(b, live);
                live.or(&without);
                self.expr(a, live);
            }
            Op::Match(subjects, arms) => {
                self.arms(arms, live, false);
                self.all(subjects.iter_mut(), live);
            }
            Op::Receive(_, arms, limit, after) => {
                let mut late = live.clone();
                self.maybe(after, &mut late);
                self.arms(arms, live, true);
                live.or(&late);
                if let Some(limit) = limit { self.expr(limit, live) }
            }
            Op::While(cond, body) => {
                let mut parts: Vec<&mut Expr> = cond.iter_mut().map(|c| &mut **c).collect();
                parts.push(body);
                self.repeated(live, &[], &mut parts);
            }
            Op::Range { index, item, from, to, body } => {
                self.repeated(live, &[*index, *item], &mut [body]);
                self.expr(to, live);
                self.expr(from, live);
            }
            Op::Each { index, item, over, body } => {
                self.repeated(live, &[*index, *item], &mut [body]);
                self.expr(over, live);
            }
            op => {
                let mut parts = vec![];
                each_part(op, &mut |p| parts.push(p as *mut Expr));
                parts.into_iter().rev().for_each(|p| self.expr(unsafe { &mut *p }, live));
            }
        }
    }
}

/// Everything that is read somewhere, and what is declared there.
struct Uses {
    read: Live,
    own: Vec<usize>,
}

impl Uses {
    fn expr(&mut self, e: &Expr) {
        match &e.op {
            Op::Var(v, _) => self.read.vars[*v] = true,
            Op::State(i, _) => self.read.read[*i] = true,
            Op::Let(Some(v), _) => self.own.push(*v),
            Op::Take(ways, _) => names(&ways[0], &mut self.own),
            Op::Match(_, arms) | Op::Receive(_, arms, ..) => arms.iter().for_each(|a| a.ways[0].iter().for_each(|p| names(p, &mut self.own))),
            Op::Range { index, item, .. } | Op::Each { index, item, .. } => self.own.extend(index.iter().chain(item)),
            _ => {}
        }
        look(e, &mut |p| self.expr(p));
    }
}

/// Calls f for every expression in another one, which only gets looked at.
pub fn look(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    let op = &raw const e.op as *mut Op;
    each_part(unsafe { &mut *op }, &mut |p| f(p));
}

/// Calls f for every expression in another one, in the order they run.
fn each_part(op: &mut Op, f: &mut dyn FnMut(&mut Expr)) {
    let arm = |arms: &mut Vec<Arm>, f: &mut dyn FnMut(&mut Expr)| arms.iter_mut().for_each(|a| {
        if let Some(w) = &mut a.when { f(w) }
        f(&mut a.body);
    });
    match op {
        Op::Int(_) | Op::Text(_) | Op::Bytes(_) | Op::Decimal(_) | Op::Numbers(_) | Op::Var(..) | Op::State(..) | Op::Global(_) | Op::Own | Op::Function(_)
        | Op::Registered(_) | Op::Stop | Op::Note(_) | Op::Break | Op::Continue => {}
        Op::Lambda(_, all) | Op::Call(_, all) | Op::Runtime(_, all) | Op::C(_, all) | Op::Block(all) => all.iter_mut().for_each(f),
        Op::CallValue(a, all) | Op::With(a, _, all) => {
            f(a);
            all.iter_mut().for_each(f);
        }
        Op::Make(_, all) => all.iter_mut().for_each(|p| f(&mut p.1)),
        Op::Get(a, _) | Op::Negative(a) | Op::Not(a) | Op::Widen(a) | Op::Same(a) | Op::Try(a, _) | Op::Address(_, a) | Op::SpawnFunction(a, _) | Op::Delegate(a, ..)
        | Op::Watch(_, a) | Op::Let(_, a) | Op::Take(_, a) | Op::Defer(a) | Op::Next(_, a) | Op::SetState(_, a) | Op::SetGlobal(_, a) => f(a),
        Op::List(all, rest) => {
            all.iter_mut().for_each(&mut *f);
            rest.iter_mut().for_each(|r| f(r));
        }
        Op::Map(all) => all.iter_mut().for_each(|(k, v)| { f(k); f(v) }),
        Op::Binary(_, a, b) => { f(a); f(b) }
        Op::If(a, b, c) => {
            f(a);
            f(b);
            c.iter_mut().for_each(|c| f(c));
        }
        Op::Match(all, arms) => {
            all.iter_mut().for_each(&mut *f);
            arm(arms, f);
        }
        Op::Receive(_, arms, a, b) => {
            a.iter_mut().for_each(|e| f(e));
            arm(arms, f);
            b.iter_mut().for_each(|e| f(e));
        }
        Op::Spawn(_, all, a, b, _) => {
            all.iter_mut().for_each(&mut *f);
            a.iter_mut().chain(b).for_each(|e| f(e));
        }
        Op::Plan(_, children) => children.iter_mut().for_each(|c| {
            c.args.iter_mut().for_each(&mut *f);
            c.address.iter_mut().for_each(&mut *f);
        }),
        Op::Send(m) | Op::Ask(m) => {
            f(&mut m.to);
            m.args.iter_mut().for_each(&mut *f);
            m.time.iter_mut().for_each(|e| f(e));
        }
        Op::Return(a) => a.iter_mut().for_each(|e| f(e)),
        Op::While(a, b) => {
            a.iter_mut().for_each(|e| f(e));
            f(b);
        }
        Op::Range { from, to, body, .. } => { f(from); f(to); f(body) }
        Op::Each { over, body, .. } => { f(over); f(body) }
    }
}
