//! What all values have in common: they are compared, shown, copied and given back.

use crate::rt::actors::with_room;
use crate::rt::decimal::Decimal;
use crate::rt::heap::*;
use crate::rt::rules::Rule;
use crate::rt::{bytes, list, map, table, text};
use std::cmp::Ordering;
use std::sync::LazyLock;
use std::fmt::Write;
use std::sync::atomic::{self, AtomicPtr, AtomicUsize};

#[derive(Clone)]
pub enum Form {
    Unit,
    Int,
    Infinity,
    Float,
    Bool,
    Text,
    Bytes,
    Decimal,
    Sized { name: String, bits: u32, signed: bool },
    List(usize),
    Map(usize, usize),
    /// Everything with parts: declared types, Option, Result, tuples, and what functions take along.
    Shapes { name: String, is_struct: bool, shapes: Vec<Shape> },
    New(String, usize, Vec<Rule>),
    Function,
    Address,
    /// With the type of a map that has the same keys and values.
    Table(usize),
    /// Somebody who waits for a reply of this type.
    Caller(usize),
    /// What a C library handed out, with the name of its type.
    Pointer(String),
}

#[derive(Clone)]
pub struct Shape {
    pub name: String,
    pub fields: Vec<(String, usize)>,
    /// What JSON, YAML and tables call it and its fields, where that is something else.
    pub names: [Option<Names>; 4],
    /// The rules for each field, or nothing where no field has any.
    pub rules: Vec<Vec<Rule>>,
    /// The constants that hold the default values of its fields, for `json.read`.
    pub defaults: Vec<(usize, usize)>,
}

#[derive(Clone)]
pub struct Names {
    pub own: String,
    pub fields: Vec<String>,
}

impl Shape {
    pub fn new(name: &str, fields: Vec<(String, usize)>) -> Shape {
        Shape { name: name.into(), fields, names: Default::default(), rules: vec![], defaults: vec![] }
    }

    pub fn name_in(&self, format: usize) -> &str {
        self.names.get(format).and_then(Option::as_ref).map_or(&self.name, |n| &n.own)
    }

    pub fn field_in(&self, format: usize, i: usize) -> &str {
        self.names.get(format).and_then(Option::as_ref).map_or(&self.fields[i].0, |n| &n.fields[i])
    }
}

pub struct Type {
    pub form: Form,
    /// Whether its values are pointers.
    pub counted: bool,
    /// The constant with the function for its `impl Rules`, if there is one and something looks.
    pub rules: Option<usize>,
}

/// Where they are, and how many. `amerta repl` puts more in their place while others look, and never fewer. So
/// whoever reads the number first is right with either place.
static TYPES: (AtomicPtr<Type>, AtomicUsize) = (AtomicPtr::new(std::ptr::null_mut()), AtomicUsize::new(0));

pub fn types() -> &'static [Type] {
    let count = TYPES.1.load(atomic::Ordering::Acquire);
    unsafe { std::slice::from_raw_parts(TYPES.0.load(atomic::Ordering::Acquire), count) }
}

pub fn ty(i: usize) -> &'static Type {
    &types()[i]
}

/// The type behind newtypes.
pub fn base(mut i: usize) -> usize {
    while let Form::New(_, inner, _) = ty(i).form { i = inner }
    i
}

/// Takes the constants of types with rules of their own too.
pub fn set_types(forms: Vec<Form>, rules: &[(usize, usize)]) {
    let is_counted = |f: &Form| !matches!(f, Form::Unit | Form::Int | Form::Infinity | Form::Float | Form::Bool | Form::Sized { .. } | Form::Pointer(_));
    let counted: Vec<bool> = (0..forms.len()).map(|mut at| {
        while let Form::New(_, inner, _) = forms[at] { at = inner }
        is_counted(&forms[at])
    }).collect();
    let mut types: Vec<Type> = forms.into_iter().zip(counted).map(|(form, counted)| Type { form, counted, rules: None }).collect();
    for (t, constant) in rules { types[*t].rules = Some(*constant) }
    let count = types.len();
    TYPES.0.store(types.leak().as_mut_ptr(), atomic::Ordering::Release);
    TYPES.1.store(count, atomic::Ordering::Release);
}

pub fn shapes(t: usize) -> &'static [Shape] {
    match &ty(t).form {
        Form::Shapes { shapes, .. } => shapes,
        _ => &[],
    }
}

/// Which shape a value has. Those without parts are small numbers.
pub fn tag(w: i64) -> usize {
    if is_object(w) { head(w).tag as usize } else { w as usize - 1 }
}

/// Calls f for every place in an object that holds another one.
fn each_part(w: i64, mut f: impl FnMut(*mut i64)) {
    let h = head(w);
    match h.kind {
        Kind::Parts => {
            for (i, (_, t)) in shapes(h.ty as usize)[h.tag as usize].fields.iter().enumerate() {
                if ty(*t).counted { f(slot(w, i)) }
            }
        }
        Kind::List | Kind::Bytes => f(slot(w, 0)),
        Kind::Items => {
            let Form::List(item) = ty(h.ty as usize).form else { unreachable!() };
            if ty(item).counted {
                (word(w, list::FROM)..word(w, list::TO)).for_each(|i| f(slot(w, list::FIRST + i as usize)));
            }
        }
        Kind::Map => map::each_part(w, f),
        Kind::Address => f(slot(w, 2)),
        Kind::Text | Kind::Decimal | Kind::Door => {}
    }
}

/// Lets go of a value. What nobody else holds is given back, however deep it goes.
pub fn release(w: i64) {
    if !is_object(w) || lasts(w) { return }
    let h = head(w);
    h.count -= 1;
    if h.count == 0 { destroy(w) }
}

pub extern "C" fn destroy(first: i64) {
    if matches!(head(first).kind, Kind::Text | Kind::Decimal) { return drop_shell(first) }
    // Nobody holds these any more, so instead of a count each has the next one that has to go.
    head(first).count = 0;
    let mut rest = first;
    while rest != 0 {
        let w = rest;
        rest = head(w).count;
        if head(w).kind == Kind::Door { table::leave(w) }
        let mut let_go = |part: i64| {
            if is_object(part) && !lasts(part) {
                let h = head(part);
                h.count -= 1;
                if h.count == 0 {
                    if matches!(h.kind, Kind::Text | Kind::Decimal) { return drop_shell(part) }
                    h.count = rest;
                    rest = part;
                }
            }
        };
        if head(w).kind == Kind::List { list::leave(w, &mut let_go) }
        each_part(w, |p| let_go(unsafe { *p }));
        drop_shell(w);
    }
}

/// Copies a value and all that it holds into the heap in use.
pub fn copy(mut w: i64, t: usize) -> i64 {
    if ty(t).counted { copy_with(&mut w, 1) }
    w
}

/// A copy that never goes.
pub fn copy_forever(mut w: i64, t: usize) -> i64 {
    if ty(t).counted { copy_with(&mut w, FOREVER) }
    w
}

fn copy_with(root: *mut i64, count: i64) {
    let mut rest = vec![root];
    while let Some(place) = rest.pop() {
        let old = unsafe { *place };
        if !is_object(old) || lasts(old) { continue }
        let h = head(old);
        let t = h.ty as usize;
        let new = match h.kind {
            Kind::Bytes => {
                unsafe { *place = bytes::copy(old, count) }
                continue;
            }
            Kind::List => {
                let new = list::copy_view(old);
                head(new).count = count;
                unsafe { *place = new }
                let items = word(new, list::ITEMS);
                if items != 0 {
                    head(items).count = count;
                    each_part(items, |p| rest.push(p));
                }
                continue;
            }
            kind => {
                let bytes = match kind {
                    Kind::Parts => shapes(t)[h.tag as usize].fields.len() * 8,
                    Kind::Text => text::SPACE + text::str(old).len(),
                    Kind::Map => map::bytes(old),
                    Kind::Decimal => Decimal::bytes(old),
                    Kind::Address => 24,
                    Kind::Door => table::LINK,
                    Kind::List | Kind::Items | Kind::Bytes => unreachable!(),
                };
                let new = new(kind, t, h.tag as usize, bytes);
                unsafe { std::ptr::copy_nonoverlapping(slot(old, 0) as *const u8, slot(new, 0) as *mut u8, bytes) }
                if kind == Kind::Text { set(new, 1, text::str(old).len() as i64) }
                if kind == Kind::Door { table::copied(new) }
                new
            }
        };
        head(new).count = count;
        unsafe { *place = new }
        each_part(new, |p| rest.push(p));
    }
}

/// Holds everything in an object once more, after its words were copied.
pub fn keep_parts(w: i64) {
    each_part(w, |p| { keep(unsafe { *p }); });
}

/// The same object if nobody else has it, or a new one with the same parts.
pub extern "C" fn unique(w: i64) -> i64 {
    let h = head(w);
    if h.count == 1 { return w }
    let n = shapes(h.ty as usize)[h.tag as usize].fields.len();
    let new = new(Kind::Parts, h.ty as usize, h.tag as usize, n * 8);
    unsafe { std::ptr::copy_nonoverlapping(slot(w, 0), slot(new, 0), n) }
    keep_parts(new);
    release(w);
    new
}

// ---- comparing

pub fn equal(a: i64, b: i64, t: usize) -> bool {
    match &ty(t).form {
        Form::Unit => true,
        Form::Float => f64::from_bits(a as u64) == f64::from_bits(b as u64),
        Form::Int | Form::Infinity | Form::Bool | Form::Sized { .. } | Form::Pointer(_) => a == b,
        Form::New(_, inner, _) => equal(a, b, *inner),
        _ if a == b && !may_be_nan(t, 0) => true,
        Form::Text => text::str(a) == text::str(b),
        Form::Bytes => bytes::data(a) == bytes::data(b),
        Form::Decimal => Decimal::read(a).cmp(&Decimal::read(b)) == Ordering::Equal,
        Form::List(item) => {
            let (a, b) = (list::items(a), list::items(b));
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(*x, *y, *item))
        }
        Form::Map(_, value) => {
            map::len(a) == map::len(b) && map::entries(a).all(|(key, v)| map::find(b, key).is_some_and(|w| equal(v, w, *value)))
        }
        Form::Shapes { shapes, .. } => {
            let which = tag(a);
            which == tag(b) && with_room(|| shapes[which].fields.iter().enumerate().all(|(i, (_, t))| equal(word(a, i), word(b, i), *t)))
        }
        // Not everybody knows what kind of actor a number leads to, but there is only one.
        Form::Address => if word(a, 0) < 0 { word(b, 0) < 0 && word(a, 1) == word(b, 1) } else { word(a, 0) == word(b, 0) && text::str(word(a, 2)) == text::str(word(b, 2)) },
        Form::Table(_) | Form::Caller(_) => table::place(a) == table::place(b),
        Form::Function => a == b,
    }
}

/// nan differs from itself, so a value with a Float in it is always looked at.
fn may_be_nan(t: usize, depth: usize) -> bool {
    depth > 4 || match &ty(t).form {
        Form::Float => true,
        Form::New(_, t, _) | Form::List(t) => may_be_nan(*t, depth + 1),
        Form::Map(_, v) => may_be_nan(*v, depth + 1),
        Form::Shapes { shapes, .. } => shapes.iter().any(|s| s.fields.iter().any(|f| may_be_nan(f.1, depth + 1))),
        _ => false,
    }
}

/// Only numbers and texts have an order. nan is not in it.
pub fn compare(a: i64, b: i64, t: usize) -> Option<Ordering> {
    match &ty(t).form {
        Form::Float => f64::from_bits(a as u64).partial_cmp(&f64::from_bits(b as u64)),
        Form::Text => Some(text::str(a).cmp(text::str(b))),
        Form::Decimal => Some(Decimal::read(a).cmp(&Decimal::read(b))),
        Form::Sized { signed: false, .. } => Some((a as u64).cmp(&(b as u64))),
        Form::New(_, inner, _) => compare(a, b, *inner),
        // Only a tuple gets here. The first parts that differ decide.
        Form::Shapes { shapes, .. } => with_room(|| {
            for (i, (_, t)) in shapes[0].fields.iter().enumerate() {
                let order = compare(word(a, i), word(b, i), *t);
                if order != Some(Ordering::Equal) { return order }
            }
            Some(Ordering::Equal)
        }),
        _ => Some(a.cmp(&b)),
    }
}

/// The same for sorting, where everything needs a place: a NaN, which is neither less nor more, comes last.
pub fn order(a: i64, b: i64, t: usize) -> Ordering {
    match &ty(t).form {
        Form::Float => {
            let (a, b) = (f64::from_bits(a as u64), f64::from_bits(b as u64));
            a.partial_cmp(&b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
        }
        Form::New(_, inner, _) => order(a, b, *inner),
        Form::Shapes { shapes, .. } => with_room(|| shapes[0].fields.iter().enumerate().map(|(i, (_, t))| order(word(a, i), word(b, i), *t)).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)),
        _ => compare(a, b, t).unwrap_or(Ordering::Equal),
    }
}

/// The same everywhere, so nodes agree about it.
pub fn mix(a: u64, b: u64) -> u64 { mix_with((0x9e37_79b9_7f4a_7c15, 0xe703_7ed1_a0b4_28db), a, b) }

fn mix_with(keys: (u64, u64), a: u64, b: u64) -> u64 {
    let m = (a ^ keys.0) as u128 * (b ^ keys.1) as u128;
    (m >> 64) as u64 ^ m as u64
}

/// For the reason that stands at `text::hash`.
fn mix_own(a: u64, b: u64) -> u64 {
    static KEYS: LazyLock<(u64, u64)> = LazyLock::new(|| (text::hash(b"one"), text::hash(b"another")));
    mix_with(*KEYS, a, b)
}

pub fn hash(w: i64, t: usize) -> u64 {
    match &ty(t).form {
        Form::Unit => 1,
        Form::Float => mix_own((f64::from_bits(w as u64) + 0.0).to_bits(), 3), // -0.0 equals 0.0
        Form::Int | Form::Infinity | Form::Bool | Form::Sized { .. } | Form::Pointer(_) => mix_own(w as u64, 7),
        Form::New(_, inner, _) => hash(w, *inner),
        Form::Text => text::hash(text::raw(w)),
        Form::Bytes => text::hash(bytes::data(w)),
        Form::Decimal => text::hash(Decimal::read(w).trimmed().show().as_bytes()),
        Form::List(item) => list::items(w).iter().fold(11, |h, x| mix_own(h, hash(*x, *item))),
        // The order does not count.
        Form::Map(key, value) => map::entries(w).fold(13, |h, (k, v)| h.wrapping_add(mix_own(hash(k, *key), hash(v, *value)))),
        Form::Shapes { shapes, .. } => {
            let which = tag(w);
            with_room(|| shapes[which].fields.iter().enumerate().fold(which as u64 + 17, |h, (i, (_, t))| mix_own(h, hash(word(w, i), *t))))
        }
        Form::Address => if word(w, 0) < 0 { mix_own(word(w, 1) as u64, 19) } else { mix_own(word(w, 0) as u64, text::hash(text::raw(word(w, 2)))) },
        Form::Table(_) | Form::Caller(_) => mix_own(table::place(w) as u64, 23),
        Form::Function => w as u64,
    }
}

// ---- showing

/// A Float the way programs print it: 2.0, 0.1, 1e+21.
pub fn show_float(x: f64, out: &mut String) {
    if x.is_nan() { return out.push_str("nan") }
    if x.is_infinite() { return out.push_str(if x > 0.0 { "inf" } else { "-inf" }) }
    if x == 0.0 { return out.push_str("0.0") }
    if x == x.trunc() && x.abs() < 1e18 {
        crate::rt::json::write_int(x as i64, out);
        return out.push_str(".0");
    }
    if x == x.trunc() && x.abs() < 1e21 { return write!(out, "{x:.1}").unwrap() }
    if (1e-6..1e21).contains(&x.abs()) { return write!(out, "{x}").unwrap() }
    let s = format!("{x:e}");
    out.push_str(&if s.contains("e-") { s } else { s.replace('e', "e+") });
}

/// How many bytes at the start of a text mean only themselves in quotes. The others are quotes,
/// backslashes and control characters.
pub fn plain(s: &[u8]) -> usize {
    const ONES: u64 = u64::from_ne_bytes([1; 8]);
    const TOPS: u64 = u64::from_ne_bytes([0x80; 8]);
    // Marks at least the first byte of eight that is below n, if they are read from the lowest.
    let below = |x: u64, n: u8| x.wrapping_sub(ONES * n as u64) & !x & TOPS;
    let mut chunks = s.chunks_exact(8);
    let mut at = 0;
    for c in &mut chunks {
        let x = u64::from_le_bytes(c.try_into().unwrap());
        let found = below(x, 32) | below(x ^ ONES * b'"' as u64, 1) | below(x ^ ONES * b'\\' as u64, 1);
        if found != 0 { return at + found.trailing_zeros() as usize / 8 }
        at += 8;
    }
    at + chunks.remainder().iter().take_while(|c| !matches!(c, b'"' | b'\\' | 0..32)).count()
}

pub fn quote(s: &str, out: &mut String) {
    out.reserve(s.len() + 2);
    out.push('"');
    let mut rest = s;
    loop {
        let n = plain(rest.as_bytes());
        out.push_str(&rest[..n]);
        let Some(c) = rest.as_bytes().get(n) else { break };
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            8 => out.push_str("\\b"),
            12 => out.push_str("\\f"),
            c => write!(out, "\\u{c:04x}").unwrap(),
        }
        rest = &rest[n + 1..];
    }
    out.push('"');
}

/// Whether this is an `Ok()`, which has a part only for us.
fn is_nothing(shape: &Shape) -> bool {
    shape.name == "Ok" && matches!(&shape.fields[..], [(name, t)] if name.is_empty() && matches!(ty(*t).form, Form::Unit))
}

/// Writes a value. Text stands in quotes if it is inside of something else.
pub fn show(w: i64, t: usize, inside: bool, out: &mut String) {
    match &ty(t).form {
        Form::Unit => out.push_str("()"),
        Form::Int => write!(out, "{w}").unwrap(),
        Form::Infinity => out.push_str("infinity"),
        Form::Float => show_float(f64::from_bits(w as u64), out),
        Form::Bool => out.push_str(if w != 0 { "true" } else { "false" }),
        Form::Text if inside => quote(text::str(w), out),
        Form::Text => out.push_str(text::str(w)),
        Form::Bytes => bytes::show(bytes::data(w), out),
        Form::Decimal => out.push_str(&Decimal::read(w).show()),
        Form::Sized { signed: false, .. } => write!(out, "{}", w as u64).unwrap(),
        Form::Sized { .. } => write!(out, "{w}").unwrap(),
        Form::New(name, inner, _) => {
            write!(out, "{name}(").unwrap();
            show(w, *inner, true, out);
            out.push(')');
        }
        Form::List(item) => {
            out.push('[');
            for (i, x) in list::items(w).iter().enumerate() {
                if i > 0 { out.push_str(", ") }
                show(*x, *item, true, out);
            }
            out.push(']');
        }
        Form::Map(key, value) => {
            out.push('{');
            for (i, (k, v)) in map::entries(w).enumerate() {
                if i > 0 { out.push_str(", ") }
                show(k, *key, true, out);
                out.push_str(": ");
                show(v, *value, true, out);
            }
            out.push('}');
        }
        Form::Shapes { name, is_struct, shapes } => with_room(|| {
            let shape = &shapes[tag(w)];
            out.push_str(if *is_struct { name } else { &shape.name });
            if shape.fields.is_empty() {
                if *is_struct { out.push_str(" {  }") }
                return;
            }
            out.push_str(if *is_struct { " { " } else { "(" });
            for (i, (field, t)) in shape.fields.iter().enumerate() {
                if is_nothing(shape) { break }
                if i > 0 { out.push_str(", ") }
                if *is_struct { write!(out, "{field}: ").unwrap() }
                show(word(w, i), *t, true, out);
            }
            out.push_str(if *is_struct { " }" } else { ")" });
        }),
        Form::Address => crate::rt::actors::show_address(w, out),
        Form::Table(_) => out.push_str("<Table>"),
        Form::Caller(_) => out.push_str("<Caller>"),
        Form::Pointer(name) => write!(out, "<{name}>").unwrap(),
        Form::Function => out.push_str("<Function>"),
    }
}

const WIDEST: usize = 80;

/// What a value is made of: what stands before and after its parts, and each of them
/// with its name and type. Nothing if it has none.
type Parts = (String, Vec<(String, i64, usize)>, &'static str);

fn parts_of(w: i64, t: usize) -> Option<Parts> {
    Some(match &ty(t).form {
        Form::New(name, inner, _) => (format!("{name}("), vec![(String::new(), w, *inner)], ")"),
        Form::List(item) => ("[".into(), list::items(w).iter().map(|x| (String::new(), *x, *item)).collect(), "]"),
        Form::Map(key, value) => ("{".into(), map::entries(w).map(|(k, v)| (shown(k, *key, true) + ": ", v, *value)).collect(), "}"),
        Form::Shapes { name, is_struct, shapes } => {
            let shape = &shapes[tag(w)];
            let name = if *is_struct { name } else { &shape.name };
            if shape.fields.is_empty() { return Some((name.clone(), vec![], "")) }
            if is_nothing(shape) { return Some((format!("{name}()"), vec![], "")) }
            let field = |f: &str| if f.is_empty() { String::new() } else { format!("{f}: ") };
            (format!("{name}("), shape.fields.iter().enumerate().map(|(i, (f, t))| (field(f), word(w, i), *t)).collect(), ")")
        }
        _ => return None,
    })
}

/// Writes a value as it is made in a program, on one line.
fn inspect_flat(w: i64, t: usize, out: &mut String) {
    let Some((open, parts, close)) = parts_of(w, t) else { return show(w, t, true, out) };
    out.push_str(&open);
    for (i, (name, w, t)) in parts.iter().enumerate() {
        if i > 0 { out.push_str(", ") }
        out.push_str(name);
        with_room(|| inspect_flat(*w, *t, out));
    }
    out.push_str(close);
}

/// The same, but what is too wide for a line gets one for each part. Numbers and texts
/// in a list share lines. before is how much stands on the line already.
pub fn inspect(w: i64, t: usize, before: usize, indent: usize, out: &mut String) {
    let width = |s: &str| s.chars().count();
    let start = out.len();
    inspect_flat(w, t, out);
    let Some((open, parts, close)) = parts_of(w, t).filter(|p| !p.1.is_empty()) else { return };
    if before + width(&out[start..]) <= WIDEST { return }
    out.truncate(start);
    let new_line = |out: &mut String, indent: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', indent));
    };
    let inner = indent + 2;
    out.push_str(&open);
    new_line(out, inner);
    let is_plain = parts.iter().all(|(name, w, t)| name.is_empty() && parts_of(*w, *t).is_none());
    let mut used = inner;
    for (i, (name, w, t)) in parts.iter().enumerate() {
        if is_plain {
            let item = shown(*w, *t, true) + if i + 1 < parts.len() { "," } else { "" };
            if i > 0 && used + 1 + width(&item) > WIDEST {
                new_line(out, inner);
                used = inner;
            } else if i > 0 {
                out.push(' ');
                used += 1;
            }
            used += width(&item);
            out.push_str(&item);
            continue;
        }
        if i > 0 {
            out.push(',');
            new_line(out, inner);
        }
        out.push_str(name);
        with_room(|| inspect(*w, *t, inner + width(name), inner, out));
    }
    new_line(out, indent);
    out.push_str(close);
}

pub fn shown(w: i64, t: usize, inside: bool) -> String {
    let mut out = String::new();
    show(w, t, inside, &mut out);
    out
}
