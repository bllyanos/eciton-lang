use super::marks;
use super::tree::*;
use crate::syntax::{Loc, Str, N};
use std::cell::{Cell, OnceCell, RefCell};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

/// Something the program declares. It stays until the end, and is the same as another
/// one only if it stands in the same place.
pub struct Ref<T: 'static>(&'static T);

impl<T> Ref<T> {
    pub fn new(value: T) -> Self {
        Ref(Box::leak(Box::new(value)))
    }
}

impl<T> Ref<T> {
    /// It stays for as long as the program.
    pub fn get(self) -> &'static T {
        self.0
    }
}

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Ref<T> {}

impl<T> Deref for Ref<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}

impl<T> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl<T> Eq for Ref<T> {}

impl<T> Hash for Ref<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.0 as *const T).hash(state)
    }
}

/// What gets its value once, after everything has been declared.
pub struct Later<T>(OnceCell<T>);

impl<T> Later<T> {
    pub fn new() -> Self {
        Later(OnceCell::new())
    }

    pub fn set(&self, value: T) {
        assert!(self.0.set(value).is_ok(), "this has its value already");
    }

    pub fn get(&self) -> Option<&T> {
        self.0.get()
    }
}

impl<T> Later<Vec<T>> {
    /// Nothing if a mistake kept it from getting its value.
    pub fn all(&self) -> &[T] {
        self.0.get().map_or(&[], |v| v)
    }
}

/// What a type is, without the types it is made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Head {
    /// A variable stands for whatever it is compared with first. Number is one for
    /// numbers only, and becomes Int if nothing else is known.
    Open,
    Number,
    Int,
    Float,
    Decimal,
    Sized(Size),
    Text,
    Bytes,
    Bool,
    Unit,
    Infinity,
    /// A type itself, for functions that look at any of them.
    Type,
    Down,
    List,
    Map,
    Option,
    Result,
    Tuple,
    Function,
    Address(Option<Ref<Actor>>),
    Def(Ref<TypeDef>),
    Param(Ref<TypeParam>),
    /// Of what never gives a value, like `return`.
    Never,
    /// Something was reported already.
    Invalid,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Size {
    pub bits: u32,
    pub signed: bool,
}

pub struct Type {
    pub head: Head,
    pub args: Vec<Ty>,
    to: Cell<Option<Ty>>, // what a variable stands for
}

pub type Ty = &'static Type;

/// The T in `fn first[T](...)`.
pub struct TypeParam {
    pub name: Str,
    pub bounds: Vec<Ability>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    Ord,
    Num,
    /// Has an impl of it.
    Has(Ref<Trait>),
}

impl Ability {
    pub fn named(name: &str) -> Option<Ability> {
        match name { "Ord" => Some(Ability::Ord), "Num" => Some(Ability::Num), _ => None }
    }

    pub fn does(self) -> &'static str {
        match self { Ability::Ord => "be compared", Ability::Num => "be calculated with", Ability::Has(_) => "do this" }
    }
}

impl fmt::Display for Ability {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self { Ability::Ord => "Ord", Ability::Num => "Num", Ability::Has(t) => t.name })
    }
}

/// A struct, a type with several shapes, or a newtype.
pub struct TypeDef {
    pub name: Str,
    pub module: Ref<Module>,
    pub is_pub: bool,
    pub form: crate::syntax::TypeForm,
    pub params: Vec<Ref<TypeParam>>,
    pub is_twice: Cell<bool>, // another module has one with this name
    pub shapes: Later<Vec<Ref<Shape>>>,
    pub shared: Later<Vec<Ref<Field>>>, // what every shape has
    pub loc: Loc,
    pub notes_begin: Loc, // or itself
    pub notes: Later<Vec<Note>>,
    pub defaults: Ref<Func>, // stands for what the defaults of its fields call and read
}

/// `annotation Name(value: String)`: something that can be noted about types, shapes and
/// fields. It is only data, and changes nothing by itself.
pub struct Annotation {
    pub name: Str,
    pub module: Ref<Module>,
    pub is_pub: bool,
    pub loc: Loc,
    pub params: Later<Vec<Ref<Var>>>,
}

pub struct Note {
    pub of: Ref<Annotation>,
    pub args: Vec<Expr>, // all of them are written out
}

/// The name that a format like JSON has for something, if it is noted.
pub fn name_in(format: &str, notes: &Later<Vec<Note>>) -> Option<Str> {
    let is_it = |n: &&Note| n.of.name == "Name" && n.of.module.is_library && n.of.module.name == format;
    match notes.get()?.iter().find(is_it)?.args[0].kind { super::Kind::Text(s) => Some(s), _ => None }
}

/// Whether a note is a rule for `validations`.
pub fn is_rule(n: &Note) -> bool {
    n.of.module.is_library && n.of.module.name == "validations"
}

impl TypeDef {
    pub fn is_new(&self) -> bool {
        self.form == crate::syntax::TypeForm::New
    }

    /// Whether this is the Topic of the module `topics`, whose type is only looked at there.
    pub fn is_topic(&self) -> bool { self.module.is_library && self.module.name == "topics" && self.name == "Topic" }

    /// Whether this is a Table or a View, which only the module `tables` makes.
    pub fn is_table(&self) -> bool {
        self.module.is_library && self.module.name == "tables"
    }

    /// Whether this is somebody who waits for a reply, which only `from` gives.
    pub fn is_caller(&self) -> bool {
        self.module.is_library && self.module.name == "actors"
    }

    /// Whether it leads to something outside of the heap, so nobody can write it down.
    pub fn is_door(&self) -> bool {
        self.is_table() || self.is_caller()
    }

    /// Whether only C knows what its values are.
    pub fn is_pointer(&self) -> bool {
        self.form == crate::syntax::TypeForm::C
    }

    pub fn is_struct(&self) -> bool {
        self.form == crate::syntax::TypeForm::Struct
    }
}

pub struct Shape {
    pub name: Str,
    pub begins: Loc,
    pub def: Ref<TypeDef>,
    pub index: usize,
    pub fields: Vec<Ref<Field>>,
    pub notes: Later<Vec<Note>>,
}

impl Shape {
    /// A place shortly before its name.
    pub fn starts(&self) -> Loc {
        if self.def.form == crate::syntax::TypeForm::Shapes { self.begins } else { self.def.loc }
    }

    pub fn field(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name)
    }

    /// Whether its fields can go without their names, as in a message. Those of a struct cannot.
    pub fn goes_in_order(&self) -> bool {
        !self.def.is_struct()
    }
}

pub struct Field {
    pub name: Str,
    pub begins: Loc,
    pub ty: Ty,
    pub node: Option<N>,
    pub notes: Later<Vec<Note>>,
    pub default: Later<Expr>, // worked out again for every value that needs it
}

pub fn of(head: Head, args: Vec<Ty>) -> Ty {
    Box::leak(Box::new(Type { head, args, to: Cell::new(None) }))
}

pub fn basic(head: Head) -> Ty {
    of(head, vec![])
}

pub fn list_of(t: Ty) -> Ty {
    of(Head::List, vec![t])
}

/// The types that the language has a name for, and how many types each is made of.
pub fn built_in(name: &str) -> Option<(Head, usize)> {
    Some(match name {
        "Int" => (Head::Int, 0),
        "Float" => (Head::Float, 0),
        "Decimal" => (Head::Decimal, 0),
        "String" => (Head::Text, 0),
        "Bytes" => (Head::Bytes, 0),
        "Bool" => (Head::Bool, 0),
        "Void" => (Head::Unit, 0),
        "Type" => (Head::Type, 1),
        "Address" => (Head::Address(None), 1),
        "List" => (Head::List, 1),
        "Option" => (Head::Option, 1),
        "Result" => (Head::Result, 2),
        "Map" => (Head::Map, 2),
        _ => return Size::named(name).map(|s| (Head::Sized(s), 0)),
    })
}

impl Size {
    pub fn named(name: &str) -> Option<Size> {
        let bits = match name.get(1..)? { "8" => 8, "16" => 16, "32" => 32, "64" => 64, _ => return None };
        match &name[..1] { "I" => Some(Size { bits, signed: true }), "U" => Some(Size { bits, signed: false }), _ => None }
    }

    pub fn limits(self) -> (i128, i128) {
        if self.signed { (-(1 << (self.bits - 1)), (1 << (self.bits - 1)) - 1) } else { (0, (1 << self.bits) - 1) }
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", if self.signed { 'I' } else { 'U' }, self.bits)
    }
}

impl Type {
    /// The type itself, or what a variable stands for.
    pub fn now(&'static self) -> Ty {
        let mut t = self;
        while let Some(to) = t.to.get() { t = to }
        t
    }

    pub fn head(&'static self) -> Head {
        self.now().head
    }

    pub fn is(&'static self, head: Head) -> bool {
        self.head() == head
    }

    pub fn is_open(&'static self) -> bool {
        matches!(self.head(), Head::Open | Head::Number)
    }

    /// Whatever it would have been: a mistake kept it from being known.
    pub fn give_up(&'static self) {
        if self.is_open() { self.now().to.set(Some(basic(Head::Invalid))) }
    }

    /// Nothing at all is known about it.
    pub fn is_unknown(&'static self) -> bool {
        self.is(Head::Open)
    }

    /// Nothing more should be said about it.
    pub fn is_silent(&'static self) -> bool {
        matches!(self.head(), Head::Invalid | Head::Never)
    }

    /// Also yes for a number that may still become any type.
    pub fn is_number(&'static self) -> bool {
        matches!(self.head(), Head::Number | Head::Int | Head::Float | Head::Decimal | Head::Sized(_))
    }

    pub fn is_whole(&'static self) -> bool {
        matches!(self.head(), Head::Number | Head::Int | Head::Sized(_))
    }

    /// Whether an Int turns into it by itself.
    pub fn is_wide(&'static self) -> bool {
        matches!(self.head(), Head::Float | Head::Decimal)
    }

    pub fn def(&'static self) -> Option<Ref<TypeDef>> {
        match self.head() { Head::Def(d) => Some(d), _ => None }
    }

    /// Gives variables that nothing is known about a type.
    pub fn settle(&'static self) {
        let t = self.now();
        match t.head {
            Head::Number => t.to.set(Some(basic(Head::Int))),
            Head::Open => t.to.set(Some(basic(Head::Unit))),
            _ => t.args.iter().for_each(|a| a.settle()),
        }
    }

    /// Makes the numbers in a type Int, for a name that gets this value.
    pub fn fix(&'static self) -> Ty {
        let t = self.now();
        if t.head == Head::Number { t.to.set(Some(basic(Head::Int))) }
        t.args.iter().for_each(|a| { a.fix(); });
        t.now()
    }

    fn holds(&'static self, v: Ty) -> bool {
        let t = self.now();
        std::ptr::eq(t, v) || t.args.iter().any(|a| a.holds(v))
    }

    pub fn has_open(&'static self) -> bool {
        self.is_open() || self.now().args.iter().any(|a| a.has_open())
    }

    /// Replaces type parameters by types.
    pub fn fill(&'static self, params: &[Ref<TypeParam>], types: &[Ty]) -> Ty {
        let t = self.now();
        if let Head::Param(p) = t.head { return params.iter().position(|q| *q == p).map_or(t, |i| types[i]) }
        if t.args.is_empty() || params.is_empty() { return t }
        of(t.head, t.args.iter().map(|a| a.fill(params, types)).collect())
    }

    /// Whether its values can do what a bound asks for.
    pub fn can(&'static self, ability: Ability) -> bool {
        if let Ability::Has(t) = ability { return no_impl(self, t).is_none() }
        match self.head() {
            Head::Param(p) => p.bounds.contains(&ability),
            Head::Text => ability == Ability::Ord,
            Head::Tuple => ability == Ability::Ord && self.now().args.iter().all(|a| a.can(ability)),
            _ => self.is_number() || self.is_open() || self.is_silent(),
        }
    }

    /// Whether == works. Functions have no equality.
    pub fn can_equal(&'static self, seen: &mut Vec<Ref<TypeDef>>) -> bool {
        let t = self.now();
        if t.head == Head::Function || !t.args.iter().all(|a| a.can_equal(seen)) { return false }
        let Some(def) = t.def().filter(|d| !seen.contains(d)) else { return true };
        seen.push(def);
        def.shapes.all().iter().all(|s| s.fields.iter().all(|f| f.ty.can_equal(seen)))
    }
}

pub fn same_type(a: Ty, b: Ty) -> bool {
    let (a, b) = (a.now(), b.now());
    a.head == b.head && a.args.len() == b.args.len() && a.args.iter().zip(&b.args).all(|(a, b)| same_type(a, b))
}

/// Why a type does not have a trait, if it does not. A list can have one only if what it
/// holds has it.
pub fn no_impl(t: Ty, of: Ref<Trait>) -> Option<String> {
    let t = t.now();
    match t.head {
        Head::Param(p) if p.bounds.contains(&Ability::Has(of)) => return None,
        Head::Param(p) => return Some(format!("`{0}` can be any type. Ask for the trait in the signature: {0}: {1}", p.name, of.name)),
        Head::Open | Head::Never | Head::Invalid => return None,
        _ => {}
    }
    let Some(found) = of.impl_for(t) else { return Some(format!("there is no `impl {} for {t}`", of.name)) };
    found.params.iter().zip(&t.args).find_map(|(p, held)| p.bounds.iter().find_map(|b| match b {
        Ability::Has(other) => no_impl(held, *other),
        b if held.can(*b) => None,
        b => Some(format!("{held} cannot {}, which `impl {} for {}` asks for", b.does(), of.name, found.target)),
    }))
}

thread_local! {
    /// What is being compared, as protocols can mention each other.
    static COMPARED: RefCell<Vec<(Ref<Actor>, Ref<Actor>)>> = const { RefCell::new(vec![]) };
}

/// Why an actor does not keep a protocol, if it does not. It may accept more than that.
pub fn lacks(a: Ref<Actor>, protocol: Ref<Actor>) -> Option<String> {
    if a == protocol || COMPARED.with_borrow(|all| all.contains(&(a, protocol))) { return None }
    if a.is_supervisor() { return Some(format!("{} is a supervisor and takes no messages", a.name)) }
    COMPARED.with_borrow_mut(|all| all.push((a, protocol)));
    let missing = protocol.handlers.all().iter().find_map(|m| {
        let named = || a.handlers.all().iter().filter(|h| h.func.name == m.func.name);
        let own = named().find(|h| h.func.is_same_message(&m.func)).or(named().next());
        // Values are not converted on their way: what arrives is what was sent.
        let is_same = own.is_some_and(|h| {
            let (given, taken) = (&m.func.params, &h.func.params);
            // Both name their type parameters as they like.
            let (open, own) = (&m.func.type_params, &h.func.type_params);
            let types: Vec<Ty> = open.iter().map(|p| basic(Head::Param(*p))).collect();
            given.len() == taken.len() && open.len() == own.len() && own.iter().zip(open).all(|(o, p)| o.bounds.iter().all(|b| p.bounds.contains(b)))
                && given.iter().zip(taken).all(|(g, t)| fits(t.ty.fill(own, &types), g.ty)) && fits(m.func.ret, h.func.ret.fill(own, &types))
        });
        if is_same { return None }
        let wanted = marks::Thing::Handler(*m).show();
        Some(match own {
            None => format!("{} has no `{wanted}`", a.name),
            Some(h) => format!("{} has `{}`, not `{wanted}`", a.name, marks::Thing::Handler(*h).show()),
        })
    });
    COMPARED.with_borrow_mut(|all| all.pop());
    missing
}

/// Whether a value of the type got can go where want is written. Finds out what
/// variables stand for on the way. Numbers are not widened here.
pub fn fits(want: Ty, got: Ty) -> bool {
    let (want, got) = (want.now(), got.now());
    if std::ptr::eq(want, got) || want.head == Head::Invalid || got.is_silent() { return true }
    if want.is_open() || got.is_open() {
        let (v, other) = if !want.is_open() || want.head == Head::Number && got.is_open() { (got, want) } else { (want, got) };
        if v.head == Head::Number && !other.is_number() || other.holds(v) { return false }
        v.to.set(Some(other));
        return true;
    }
    if let (Head::Address(w), Head::Address(g)) = (want.head, got.head) {
        return match (w, g) {
            (Some(w), Some(g)) => w == g || w.is_protocol() && lacks(g, w).is_none(),
            (w, _) => w.is_none(),
        };
    }
    if let (Head::Def(w), Head::Def(g)) = (want.head, got.head) && w.is_door() && g.is_door() {
        // Who only looks may look at a value as something wider. Who writes may not.
        let mut args = want.args.iter().zip(&got.args);
        return if w.name == "View" { args.all(|(w, g)| fits(w, g)) } else { w == g && args.all(|(w, g)| fits(w, g) && fits(g, w)) };
    }
    if want.head != got.head || want.args.len() != got.args.len() { return false }
    let last = want.args.len().wrapping_sub(1);
    want.args.iter().zip(&got.args).enumerate().all(|(i, (w, g))| {
        if want.head == Head::Function && i < last { fits(g, w) } else { fits(w, g) }
    })
}

/// Two types with the same name are told apart by their modules, for messages. `{:#}` only has the names, which stay
/// the same whatever other modules have.
impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(to) = self.to.get() { return to.fmt(f) }
        let is_plain = f.alternate();
        let all = |types: &[Ty]| types.iter().map(|t| if is_plain { format!("{t:#}") } else { t.to_string() }).collect::<Vec<_>>().join(", ");
        let name = match self.head {
            Head::Open => "_",
            Head::Number | Head::Int => "Int",
            Head::Float => "Float",
            Head::Decimal => "Decimal",
            Head::Sized(size) => return size.fmt(f),
            Head::Text => "String",
            Head::Bytes => "Bytes",
            Head::Bool => "Bool",
            Head::Unit => "Void",
            Head::Infinity => "Infinity",
            Head::Type => "Type",
            Head::Down => "Down",
            Head::List => "List",
            Head::Map => "Map",
            Head::Option => "Option",
            Head::Result => "Result",
            Head::Tuple => return write!(f, "({})", all(&self.args)),
            Head::Function => {
                let (ret, args) = self.args.split_last().unwrap();
                write!(f, "fn({})", all(args))?;
                return if ret.is(Head::Unit) { Ok(()) } else { f.write_str(" ")?; ret.fmt(f) };
            }
            Head::Address(None) => "Address",
            Head::Address(Some(a)) if a.is_twice.get() && !is_plain => return write!(f, "Address[{}.{}]", a.module.name, a.name),
            Head::Address(Some(a)) => return write!(f, "Address[{}]", a.name),
            Head::Def(d) if d.is_twice.get() && !is_plain => {
                write!(f, "{}.", d.module.name)?;
                d.name
            }
            Head::Def(d) => d.name,
            Head::Param(p) => p.name,
            Head::Never => "Never",
            Head::Invalid => "invalid",
        };
        f.write_str(name)?;
        if self.args.is_empty() { Ok(()) } else { write!(f, "[{}]", all(&self.args)) }
    }
}

pub fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
