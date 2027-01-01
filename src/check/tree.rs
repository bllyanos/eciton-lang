//! The checker turns the tree of the parser into this one. Every name leads to what
//! it stands for, every expression has a type, and what is only a shorter way to
//! write something is gone. Types are final once `check` returns, except for the type
//! parameters of a function, which every use of it fills in.

use super::types::*;
use crate::syntax::{self, Loc, Number, Restart, Str, N};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

/// An expression or a statement. A statement gives Unit, or Never if nothing after
/// it runs.
pub struct Expr {
    pub loc: Loc,
    pub ty: Ty,
    pub kind: Kind,
}

/// One file.
pub struct Module {
    pub name: Str, // the last part of its path
    pub file: Str,
    pub code: Str,
    pub is_library: bool,
    pub is_test: Cell<bool>,
    pub program: Cell<&'static syntax::Program>,
    pub imports: RefCell<HashMap<Str, Ref<Module>>>,
    pub funcs: RefCell<HashMap<Str, Vec<Ref<Func>>>>,
    pub all_funcs: RefCell<Vec<Ref<Func>>>,
    pub types: RefCell<HashMap<Str, Ref<TypeDef>>>,
    pub aliases: RefCell<HashMap<Str, Ref<Alias>>>,
    pub shapes: RefCell<HashMap<Str, Ref<Shape>>>,
    pub annotations: RefCell<HashMap<Str, Ref<Annotation>>>,
    pub actors: RefCell<HashMap<Str, Ref<Actor>>>,
    pub all_actors: RefCell<Vec<Ref<Actor>>>,
    pub globals: RefCell<HashMap<Str, Ref<Global>>>,
    pub traits: RefCell<HashMap<Str, Ref<Trait>>>,
    pub impls: RefCell<Vec<Ref<Impl>>>,
    pub is_trait: bool, // it is no file, but the functions of a trait: `Shape.area`
    pub texts: Option<Texts>, // it is made of the files in `locales`
}

/// What the module `texts` comes from. Its `file` is the first of them.
pub struct Texts {
    pub source: Str, // the functions, which nobody wrote
    pub files: Vec<(Str, Str)>, // with what is in them
}

/// Another name for a type.
pub struct Alias {
    pub node: &'static syntax::Alias,
    pub loc: Loc,
    pub module: Ref<Module>,
    pub busy: Cell<bool>,
}

/// A name inside a function. It never changes its value.
pub struct Var {
    pub name: Str,
    pub ty: Ty,
    pub loc: Loc,
    pub used: Cell<bool>, // or it may stay unused without a warning
    pub shape: Cell<Option<Ref<Shape>>>, // which variant it is, if a pattern looked at that
}

/// A function, a handler of an actor, or a test.
pub struct Func {
    pub name: Str,
    pub module: Ref<Module>,
    pub is_pub: bool,
    pub type_params: Vec<Ref<TypeParam>>,
    pub params: Vec<Ref<Var>>,
    pub ret: Ty,
    pub body: Later<Block>,
    pub loc: Loc,
    pub node: Option<&'static syntax::Fn>,
    pub in_rust: Option<Str>, // its name there, if it is no function of Eciton
    pub in_c: Option<Ref<crate::rt::c::Function>>, // or one of C
    pub is_test: bool, // a body with a description in place of a name
    pub of: Option<(Ref<Trait>, usize)>, // it stands for the same function of every impl, and has no body
    pub calls: RefCell<HashSet<Ref<Func>>>,
    pub reads: RefCell<HashSet<Ref<Global>>>,
}

impl Func {
    /// Its name, as somebody calls it.
    pub fn full_name(&self) -> String {
        self.of.map_or(self.name.into(), |(t, _)| format!("{}.{}", t.name, self.name))
    }

    /// What a handler calls whoever waits for its reply, if it wants to know.
    pub fn from(&self) -> Option<(Str, Loc)> {
        self.node.and_then(|n| n.from)
    }

    /// Whether two handlers take the same message: one with this name and so many values.
    pub fn is_same_message(&self, other: &Func) -> bool {
        self.name == other.name && self.params.len() == other.params.len()
    }
}

/// Functions that types can have in common. From outside, each of them takes any type
/// with an impl: its only type parameter is `Self`.
pub struct Trait {
    pub name: Str,
    pub module: Ref<Module>,
    pub is_pub: bool,
    pub loc: Loc,
    pub node: &'static syntax::Trait,
    pub own: Later<Ref<TypeParam>>, // `Self`
    pub space: Ref<Module>,         // what stands before the dot in `Shape.area`
    pub impls: RefCell<Vec<Ref<Impl>>>,
}

impl Trait {
    pub fn funcs(&self) -> Vec<Ref<Func>> {
        self.space.all_funcs.borrow().clone()
    }

    pub fn impl_for(&self, t: Ty) -> Option<Ref<Impl>> {
        self.impls.borrow().iter().copied().find(|i| i.target.head() == t.head())
    }
}

/// What a trait does for one type.
pub struct Impl {
    pub loc: Loc,
    pub node: &'static syntax::Impl,
    pub params: Vec<Ref<TypeParam>>,
    pub target: Ty,                   // made of these parameters
    pub funcs: Later<Vec<Ref<Func>>>, // in the order of the trait
}

/// A constant outside functions.
pub struct Global {
    pub name: Str,
    pub is_pub: bool,
    pub ty: Later<Ty>,
    pub loc: Loc,
    pub order: Cell<usize>, // which of the constants gives it its value
}

/// Works out one or more constants before main runs.
pub struct Constant {
    pub module: Ref<Module>,
    pub made: Expr, // a Let or a Take
    pub globals: Vec<(Ref<Global>, Ref<Var>)>,
    pub uses: Ref<Func>,
}

/// An actor or a supervisor.
pub struct Actor {
    pub name: Str,
    pub module: Ref<Module>,
    pub is_pub: bool,
    pub loc: Loc,
    pub node: N,
    pub params: Later<Vec<Ref<Var>>>,
    pub state: Later<Vec<Ref<State>>>,
    pub handlers: Later<Vec<Ref<Handler>>>,
    pub sup: Later<Super>,
    pub is_twice: Cell<bool>, // another module has one with this name
}

impl Actor {
    pub fn is_supervisor(&self) -> bool {
        matches!(self.node.kind, syntax::Kind::Supervisor(_))
    }

    /// Whether it only names messages. Nothing starts it, but addresses lead to it, and
    /// behind them is some actor that accepts the same.
    pub fn is_protocol(&self) -> bool {
        matches!(self.node.kind, syntax::Kind::Protocol(_))
    }

    /// Whether a function is a handler of it, and no first value of the state.
    pub fn handles(&self, f: Ref<Func>) -> bool {
        self.handlers.all().iter().any(|h| h.func == f)
    }
}

/// One part of what an actor knows.
pub struct State {
    pub loc: Loc,
    pub name: Str,
    pub ty: Ty,
    pub first: Later<Expr>,
}

/// Answers one kind of message.
pub struct Handler {
    pub func: Ref<Func>,
    pub is_news: bool,
}

pub struct Super {
    pub strategy: Str,
    pub limit: Option<(i64, i64)>,
    pub children: Vec<Child>,
}

pub struct Child {
    pub loc: Loc,
    pub start: Start,
    pub restart: Restart,
}

/// An actor that starts.
pub struct Start {
    pub actor: Ref<Actor>,
    pub args: Vec<Expr>,
    pub address: Option<Box<Expr>>,
}

/// Holds the names of one kind of actor.
pub struct Registry {
    pub module: Ref<Module>,
    pub name: Str,
    pub holds: Option<Ref<Actor>>,
    pub across: bool, // all nodes of a cluster share it
    pub loc: Loc,
    pub index: usize,
}

pub struct Block {
    pub loc: Loc,
    pub ty: Ty,
    pub body: Vec<Expr>, // the last one is the value, if there is one
    pub points: Vec<Option<usize>>, // their numbers, if `eciton test --coverage` asks for them
}

pub struct Arm {
    pub loc: Loc,
    pub patterns: Vec<Pattern>,
    pub is_wrong: bool, // something is wrong with a pattern, so nobody knows what it covers
    pub when: Option<Expr>,
    pub body: Block,
}

/// Who a message goes to, and what it says.
pub struct Message {
    pub to: Box<Expr>,
    pub actor: Ref<Actor>,
    pub handler: usize,
    pub types: Vec<Ty>, // what its type parameters stand for
    pub args: Vec<Expr>,
    pub time: Option<Box<Expr>>, // when it goes, or how long to wait for the reply
}

pub type Part = Box<Expr>;

pub enum Kind {
    /// Its type says which kind it became.
    Number(Number),
    Text(Str),
    Bytes(&'static [u8]),
    Bool(bool),
    /// What an annotation says about something: a `Field` or `Variant` of `reflection`, or a type.
    NoteOf(Box<Expr>, Ref<Annotation>),
    /// (), or infinity if that is its type.
    Nothing,
    Var(Ref<Var>),
    Global(Ref<Global>),
    State(Ref<State>),
    /// A parameter of the actor or supervisor.
    Param(Ref<Var>),
    Own, // `self`
    Func(Ref<Func>, Vec<Ty>),
    Call(Ref<Func>, Vec<Ty>, Vec<Expr>),
    CallValue(Part, Vec<Expr>),
    /// A function or operator of the language itself.
    Builtin(Str, Vec<Expr>),
    /// A value of a declared type. The arguments are worked out in this order. Those
    /// without a value get the default.
    Make(Ref<Shape>, Vec<(usize, Option<Expr>)>),
    Field(Part, Str),
    With(Part, Vec<(Str, Expr)>),
    List(Vec<Expr>, Option<Part>),
    Map(Vec<(Expr, Expr)>),
    Tuple(Vec<Expr>),
    /// Bytes made of the values in a tuple.
    Packed(Part, Vec<Stored>),
    Template(Vec<Expr>),
    /// The first one says what the others are, see `html.rs`.
    Html(Vec<Expr>),
    /// The operands have one type, or are an Int and a Float that are compared.
    Binary(Str, Part, Part),
    Unary(Str, Part),
    /// Turns an Int into a Float or a Decimal.
    Widen(Part),
    If(Part, Block, Option<Block>),
    /// Compares several values at once for the versions of a function.
    Match(Vec<Expr>, Vec<Arm>),
    Lambda(Vec<Ref<Var>>, Ty, Block),
    /// `value?`. It leaves the function or lambda it stands in with this type.
    Try(Part, Ty),
    Address(Ref<Registry>, Part),
    Registered(Ref<Registry>),
    LeadsTo(Part, Ref<Actor>), // whether it does, as an Option
    Spawn(Start, Option<Part>, bool),
    /// Runs a function on its own.
    SpawnCall(Ref<Func>, Vec<Ty>, Vec<Expr>),
    Send(Message),
    Ask(Message),
    /// Waits for the end of a monitored actor. Patterns look at a Down.
    Receive(Vec<Arm>, Option<(Part, Block)>),

    Let(Option<Ref<Var>>, Part),
    /// Takes a value apart that always fits.
    Take(Pattern, Part),
    Return(Option<Part>),
    Defer(Part),
    Next(Ref<State>, Part),
    /// `reply` and `next`: works everything out, then changes the state and leaves.
    Reply(Vec<Expr>),
    /// Lets another process work out a reply of this type.
    Delegate(Ty, Box<Expr>),
    Stop,
    Watch { link: bool, who: Part },
    Break,
    Continue,
    /// Without a condition it is a `loop`.
    While(Option<Part>, Block),
    For { index: Option<Ref<Var>>, item: Option<Ref<Var>>, over: Over, body: Block },
}

pub enum Over {
    /// A list or a map.
    Value(Part),
    /// Without making a list of it.
    Range(Part, Part),
}

/// A pattern with its parts in the order of the fields.
#[derive(Clone)]
pub enum Pattern {
    Any,
    Bind(Ref<Var>),
    Number(Number, Ty),
    Text(Str),
    Bytes(&'static [u8]),
    Bool(bool),
    Shape(ShapePattern),
    Tuple(Ty, Vec<Pattern>),
    List(Vec<Pattern>, Option<Box<Pattern>>),
    Whole(Box<Pattern>, Ref<Var>),
    /// Known text or bytes around one part.
    Join { is_text: bool, before: &'static [u8], part: Box<Pattern>, after: &'static [u8] },
    /// Bytes, part by part. What is nowhere in here stands in the last pattern, or cannot be there.
    Packed(Vec<(Pattern, Stored)>, Option<Box<Pattern>>),
    /// The names are the same in all of them.
    Or(Vec<Pattern>),
}

impl Pattern {
    /// Calls f for every name in there.
    pub fn each_name(&self, f: &mut dyn FnMut(Ref<Var>)) {
        match self {
            Pattern::Bind(v) => f(*v),
            Pattern::Whole(p, v) => {
                p.each_name(f);
                f(*v);
            }
            Pattern::Shape(s) => s.parts.iter().for_each(|p| p.each_name(f)),
            Pattern::Tuple(_, parts) => parts.iter().for_each(|p| p.each_name(f)),
            Pattern::List(parts, rest) => parts.iter().chain(rest.as_deref()).for_each(|p| p.each_name(f)),
            Pattern::Join { part, .. } => part.each_name(f),
            Pattern::Or(all) => all[0].each_name(f),
            Pattern::Packed(parts, rest) => parts.iter().map(|p| &p.0).chain(rest.as_deref()).for_each(|p| p.each_name(f)),
            Pattern::Any | Pattern::Number(..) | Pattern::Text(_) | Pattern::Bytes(_) | Pattern::Bool(_) => {}
        }
    }
}

/// How a part of some bytes is stored.
#[derive(Clone, Debug)]
pub enum Stored {
    Number { bits: u32, signed: bool, little: bool },
    Float { bits: u32, little: bool },
    Bits(u32),
    /// Where they are made, all of them go in.
    Bytes(Option<Length>),
}

/// How many bytes a part has.
#[derive(Clone, Debug)]
pub enum Length {
    Known(i64),
    /// What the part at this place says.
    Part(usize),
    Of(char, Box<Length>, Box<Length>),
}

/// A declared shape, or Some, None, Ok, Err or Down. Parts are empty or complete.
#[derive(Clone)]
pub struct ShapePattern {
    pub name: Str,
    pub shape: Option<Ref<Shape>>,
    pub ty: Ty, // of the whole value
    pub parts: Vec<Pattern>,
}
