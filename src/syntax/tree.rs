use super::{Loc, Str};

/// Any part of the tree that has a place in the file.
pub struct Node {
    pub loc: Loc,
    pub kind: Kind,
}

pub type N = &'static Node;
pub type Body = Vec<N>;

/// One file.
pub struct Program {
    pub body: Body,
}

/// A type as it is written. Functions are called Function, with the result last;
/// (A, B) is called Tuple.
#[derive(Clone)]
pub struct Type {
    pub loc: Loc,
    pub module: Option<(Str, Loc)>, // users.Row
    pub name: Str,
    pub args: Vec<Type>,
}

pub enum Kind {
    // ---- declarations
    Import(Str),
    Fn(Fn),
    /// Of the library of Eciton itself.
    Extern(Fn),
    C(C),
    Type(TypeDecl),
    Alias(Alias),
    Annotation(Annotation),
    Registry(Str, Option<Type>, bool),
    Server(Server),
    Supervisor(Supervisor),
    Protocol(Protocol),
    Trait(Trait),
    Impl(Impl),
    Test(Str, Body),

    // ---- statements
    Let(Let),
    /// Changes something, which Eciton does not have. The checker says so.
    Assign(N, N),
    Return(Option<N>),
    Defer(N),
    /// `reply value with (count: ...)`, or `next with (...)` without a value: ends a handler and changes the state.
    Reply(Option<N>, Vec<Arg>),
    /// Another process works out the reply.
    Delegate(N, Vec<Arg>),
    Stop,
    Monitor(N),
    Link(N),
    /// gives says whether it gives the address back, as a step of `|>`.
    Tell { target: N, message: N, delay: Option<N>, gives: bool },
    Break,
    Continue,
    While(N, Body),
    For { index: Option<Str>, name: Str, over: N, body: Body },

    // ---- expressions
    Name(Str),
    Number(Number),
    Text(Str),
    Bytes(&'static [u8]),
    Template(Vec<N>),
    /// `html"<p>#{name}</p>"`
    Html(Vec<HtmlPart>),
    Bool(bool),
    None,
    List(Vec<N>, Option<N>),
    Map(Vec<(N, N)>),
    Tuple(Vec<N>),
    /// `elsif` is an If in the last part.
    If(N, Body, Option<Body>),
    Match(N, Vec<Arm>),
    Receive(Vec<Arm>, Option<(N, Body)>),
    /// Has a Block as its body, or one expression.
    Lambda(Vec<Str>, N),
    Block(Body),
    Binary(Str, N, N),
    Unary(Str, N),
    Range(N, N),
    /// `<<size: U16, data: Bytes>>`
    Packed(Vec<(N, Option<Unit>)>, Option<N>),
    Pipe(N, N),
    Ask { target: N, message: N, limit: Option<N> },
    Spawn { value: N, address: Option<N>, under: Option<N>, unless_taken: bool },
    Call(N, Vec<N>),
    /// Makes a value by the names of its fields.
    Construct(Str, Vec<Arg>),
    MethodCall(N, Str, Vec<N>),
    /// `shapes.Point(x: 1)`
    NamedCall(N, Str, Vec<Arg>),
    Field(N, Str),
    Index(N, N),
    /// `value?`
    Try(N),
    /// `value with (...)`
    With(N, Vec<Arg>),
    /// The only thing in a function with versions: takes the first one that fits.
    Versions(Str, Vec<Version>),
}

#[derive(Clone)]
pub struct Fn {
    pub loc: Loc,
    pub name: Str,
    pub is_pub: bool,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub from: Option<(Str, Loc)>, // what a handler calls whoever waits for its reply
    pub when: Option<N>, // only before versions are joined
    pub body: Body,
    pub no_body: bool, // a line that only holds types
}

#[derive(Clone)]
pub struct TypeParam {
    pub name: Str,
    pub bounds: Vec<(Str, Loc)>,
}

/// `extern "libz.so.1" do ... end`: functions of a C library, and types for what they hand out.
pub struct C {
    pub library: Str,
    pub runs: Runs,
    pub types: Body, // each is a TypeDecl
    pub functions: Vec<(Fn, Option<Str>)>, // with their names in C, if those are others
}

/// Which thread calls the functions of a C library.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// The one that the actor runs in.
    Here,
    /// `on other threads`
    Others,
    /// `on one thread`: always the same.
    One,
}

#[derive(Clone)]
pub struct Param {
    pub loc: Option<Loc>,
    pub name: Str,
    pub ann: Option<Type>,
    pub pattern: Option<Pattern>, // only before versions are joined
}

pub struct Version {
    pub loc: Loc,
    pub patterns: Vec<Pattern>,
    pub when: Option<N>,
    pub body: Body,
}

/// Something that can be noted about fields, shapes and types.
pub struct Annotation {
    pub name: Str,
    pub is_pub: bool,
    pub params: Vec<Param>,
}

/// `@json.Name("userName")`, above or before what it is about.
pub struct Note {
    pub loc: Loc,
    pub module: Option<Str>,
    pub name: Str,
    pub args: Vec<N>,
}

/// A struct has one shape with its own name. So has a newtype, with the field `value`.
pub struct TypeDecl {
    pub form: TypeForm,
    pub name: Str,
    pub is_pub: bool,
    pub params: Vec<TypeParam>,
    pub shapes: Vec<Shape>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypeForm {
    Struct,
    Shapes,
    New,
    /// Of something that only C can look into.
    C,
}

pub struct Shape {
    pub loc: Loc, // where its annotations begin
    pub name: Str,
    pub fields: Vec<FieldDecl>,
    pub notes: Vec<Note>,
}

pub struct FieldDecl {
    pub loc: Loc, // where its annotations begin
    pub name: Str,
    pub ann: Option<Type>,
    pub default: Option<N>,
    pub notes: Vec<Note>,
}

pub struct Alias {
    pub name: Str,
    pub is_pub: bool,
    pub params: Vec<TypeParam>,
    pub to: Type,
}

pub struct Server {
    pub name: Str,
    pub is_pub: bool,
    pub params: Vec<Param>,
    pub state: Vec<StateVar>,
    pub handlers: Vec<Handler>,
}

pub struct StateVar {
    pub loc: Loc,
    pub name: Str,
    pub ann: Option<Type>,
    pub value: N,
}

pub struct Handler {
    pub f: Fn,
}

/// Messages that an actor has to accept, whatever else it does.
pub struct Protocol {
    pub name: Str,
    pub is_pub: bool,
    pub messages: Vec<Handler>, // without bodies
}

/// Functions that every type can have its own version of. `Self` stands for that type.
pub struct Trait {
    pub name: Str,
    pub is_pub: bool,
    pub functions: Vec<Fn>, // without bodies
}

/// The functions of a trait for one type.
pub struct Impl {
    pub of: Str,
    pub target: Str,
    pub params: Vec<TypeParam>, // the types that the target holds
    pub functions: Vec<Fn>,
}

pub struct Supervisor {
    pub name: Str,
    pub is_pub: bool,
    pub params: Vec<Param>,
    pub strategy: Str, // one, all or rest
    pub limit: Option<(i64, i64)>, // so many restarts in so many milliseconds
    pub children: Vec<Child>,
}

pub struct Child {
    pub loc: Loc,
    pub value: N, // a Call
    pub address: Option<N>,
    pub restart: Restart,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    Always,
    OnCrash,
    Never,
}

/// Gives names a value, or takes one apart if there is a pattern.
pub struct Let {
    pub is_pub: std::cell::Cell<bool>, // only a constant can be
    pub names: Vec<Str>,
    pub implicit: bool, // `x = 1`, without a type
    pub ann: Option<Type>,
    pub pattern: Option<Pattern>,
    pub value: N,
}

pub struct Arm {
    pub pattern: Pattern,
    pub when: Option<N>,
    pub body: Body,
}

pub struct Arg {
    pub loc: Loc,
    pub name: Option<Str>,
    pub value: N,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Number {
    /// The digits, as many as there are.
    Whole(String),
    Float(f64),
}

impl Number {
    pub fn negative(&self) -> Number {
        match self {
            Number::Whole(n) if n == "0" => self.clone(),
            Number::Whole(n) => Number::Whole(n.strip_prefix('-').map_or_else(|| format!("-{n}"), str::to_string)),
            Number::Float(x) => Number::Float(-x),
        }
    }

    /// The whole number, if it is not larger than any type.
    pub fn whole(&self) -> Option<i128> {
        match self { Number::Whole(n) => n.parse().ok(), Number::Float(_) => None }
    }
}

#[derive(Clone)]
pub struct Pattern {
    pub loc: Loc,
    pub kind: PatternKind,
}

#[derive(Clone)]
pub enum PatternKind {
    Any,
    Bind(Str),
    Number(Number),
    Text(Str),
    Bytes(&'static [u8]),
    Bool(bool),
    /// Has args in order, or fields by name. Open means that `..` leaves out the others.
    /// A module in front says whose shape it is.
    Shape { module: Option<(Str, Loc)>, name: Str, args: Vec<Pattern>, fields: Vec<(Str, Pattern, Loc)>, open: bool },
    List(Vec<Pattern>, Option<Box<Pattern>>),
    Tuple(Vec<Pattern>),
    /// `Circle(radius:) as shape`: a name for the whole value next to what is in it.
    Whole(Box<Pattern>, Str, Loc),
    /// `"GET " + path + " HTTP"`: a text or bytes with one part that is open.
    Join { is_text: bool, before: Option<&'static [u8]>, part: Box<Pattern>, after: Option<&'static [u8]> },
    /// `<<size: U16, data: Bytes(size) | rest>>`
    Packed(Vec<(Pattern, Option<Unit>)>, Option<Box<Pattern>>),
    /// `"food" or "snack"`: all of them have the same names.
    Or(Vec<Pattern>),
}

/// How a part of some bytes is stored.
#[derive(Clone)]
pub enum Unit {
    Number { name: Str, little: bool },
    Bits(u32),
    /// How many there are is only said where they are taken apart.
    Bytes(Option<N>),
}

impl Pattern {
    fn parts(&self) -> Vec<&Pattern> {
        match &self.kind {
            PatternKind::Shape { args, fields, .. } => args.iter().chain(fields.iter().map(|f| &f.1)).collect(),
            PatternKind::Tuple(items) => items.iter().collect(),
            PatternKind::List(items, rest) => items.iter().chain(rest.as_deref()).collect(),
            PatternKind::Whole(p, ..) => vec![p],
            PatternKind::Or(all) => vec![&all[0]],
            PatternKind::Join { part, .. } => vec![part],
            PatternKind::Packed(parts, rest) => parts.iter().map(|p| &p.0).chain(rest.as_deref()).collect(),
            _ => vec![],
        }
    }

    /// Calls f for every name that this gives to a part of the value. Those on both sides of an `or` are the same.
    pub fn each_name(&self, f: &mut dyn FnMut(Str, Loc)) {
        if let PatternKind::Bind(name) = self.kind { f(name, self.loc) }
        self.parts().into_iter().for_each(|p| p.each_name(f));
        if let PatternKind::Whole(_, name, loc) = self.kind { f(name, loc) }
    }
}

pub enum HtmlPart {
    Plain(Str),
    Value(N),
}
