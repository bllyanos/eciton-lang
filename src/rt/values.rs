//! What all values have in common: they are compared, shown, copied and given back.

use crate::rt::decimal::Decimal;
use crate::rt::heap::*;
use crate::rt::{list, map, text};
use std::cmp::Ordering;
use std::fmt::Write;

pub enum Form {
    Unit,
    Int,
    Infinity,
    Float,
    Bool,
    Text,
    Decimal,
    Sized { name: String, bits: u32, signed: bool },
    List(usize),
    Map(usize, usize),
    /// Everything with parts: declared types, Option, Result, tuples, and what functions take along.
    Shapes { name: String, is_struct: bool, shapes: Vec<Shape> },
    New(String, usize),
    Function,
    Address,
    File,
}

pub struct Shape {
    pub name: String,
    pub fields: Vec<(String, usize)>,
}

pub struct Type {
    pub form: Form,
    /// Whether its values are pointers.
    pub counted: bool,
}

static mut TYPES: Vec<Type> = Vec::new();

pub fn types() -> &'static [Type] {
    unsafe { &*(&raw const TYPES) }
}

pub fn ty(i: usize) -> &'static Type {
    &types()[i]
}

/// The type behind newtypes.
pub fn base(mut i: usize) -> usize {
    while let Form::New(_, inner) = ty(i).form { i = inner }
    i
}

pub fn set_types(forms: Vec<Form>) {
    let is_counted = |f: &Form| !matches!(f, Form::Unit | Form::Int | Form::Infinity | Form::Float | Form::Bool | Form::Sized { .. });
    let counted: Vec<bool> = (0..forms.len()).map(|mut at| {
        while let Form::New(_, inner) = forms[at] { at = inner }
        is_counted(&forms[at])
    }).collect();
    unsafe { TYPES = forms.into_iter().zip(counted).map(|(form, counted)| Type { form, counted }).collect() }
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
        Kind::List => f(slot(w, 0)),
        Kind::Items => {
            let Form::List(item) = ty(h.ty as usize).form else { unreachable!() };
            if ty(item).counted {
                (word(w, 0)..word(w, 1)).for_each(|i| f(slot(w, 3 + i as usize)));
            }
        }
        Kind::Map => map::each_part(w, f),
        Kind::Address => f(slot(w, 2)),
        Kind::Text | Kind::Decimal | Kind::File => {}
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
    if matches!(head(first).kind, Kind::Text | Kind::Decimal | Kind::File) { return drop_shell(first) }
    let mut rest = vec![first];
    while let Some(w) = rest.pop() {
        each_part(w, |p| {
            let part = unsafe { *p };
            if is_object(part) && !lasts(part) {
                let h = head(part);
                h.count -= 1;
                if h.count == 0 { rest.push(part) }
            }
        });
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
                    Kind::Items => (3 + word(old, 2) as usize) * 8,
                    Kind::Map => map::bytes(old),
                    Kind::Decimal => Decimal::bytes(old),
                    Kind::Address => 24,
                    Kind::File => 8,
                    Kind::List => unreachable!(),
                };
                let new = new(kind, t, h.tag as usize, bytes);
                unsafe { std::ptr::copy_nonoverlapping(slot(old, 0) as *const u8, slot(new, 0) as *mut u8, bytes) }
                if kind == Kind::Text { set(new, 1, text::str(old).len() as i64) }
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
        Form::Int | Form::Infinity | Form::Bool | Form::Sized { .. } => a == b,
        Form::New(_, inner) => equal(a, b, *inner),
        _ if a == b && !may_be_nan(t, 0) => true,
        Form::Text => text::str(a) == text::str(b),
        Form::Decimal => Decimal::read(a).cmp(&Decimal::read(b)) == Ordering::Equal,
        Form::List(item) => {
            let (a, b) = (list::items(a), list::items(b));
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| equal(*x, *y, *item))
        }
        Form::Map(_, value) => {
            map::len(a) == map::len(b) && map::entries(a).all(|(key, v)| map::find(b, key).is_some_and(|w| equal(v, w, *value)))
        }
        Form::Shapes { shapes, .. } => {
            crate::rt::actors::check_stack();
            let which = tag(a);
            which == tag(b) && shapes[which].fields.iter().enumerate().all(|(i, (_, t))| equal(word(a, i), word(b, i), *t))
        }
        Form::Address => word(a, 0) == word(b, 0) && if word(a, 0) < 0 { word(a, 1) == word(b, 1) } else { text::str(word(a, 2)) == text::str(word(b, 2)) },
        Form::File => word(a, 0) == word(b, 0),
        Form::Function => a == b,
    }
}

/// nan differs from itself, so a value with a Float in it is always looked at.
fn may_be_nan(t: usize, depth: usize) -> bool {
    depth > 4 || match &ty(t).form {
        Form::Float => true,
        Form::New(_, t) | Form::List(t) => may_be_nan(*t, depth + 1),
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
        Form::New(_, inner) => compare(a, b, *inner),
        _ => Some(a.cmp(&b)),
    }
}

pub fn mix(a: u64, b: u64) -> u64 {
    let m = (a ^ 0x9e37_79b9_7f4a_7c15) as u128 * (b ^ 0xe703_7ed1_a0b4_28db) as u128;
    (m >> 64) as u64 ^ m as u64
}

pub fn hash(w: i64, t: usize) -> u64 {
    match &ty(t).form {
        Form::Unit => 1,
        Form::Float => mix((f64::from_bits(w as u64) + 0.0).to_bits(), 3), // -0.0 equals 0.0
        Form::Int | Form::Infinity | Form::Bool | Form::Sized { .. } => mix(w as u64, 7),
        Form::New(_, inner) => hash(w, *inner),
        Form::Text => text::hash(text::str(w)),
        Form::Decimal => text::hash(&Decimal::read(w).trimmed().show()),
        Form::List(item) => list::items(w).iter().fold(11, |h, x| mix(h, hash(*x, *item))),
        // The order does not count.
        Form::Map(key, value) => map::entries(w).fold(13, |h, (k, v)| h.wrapping_add(mix(hash(k, *key), hash(v, *value)))),
        Form::Shapes { shapes, .. } => {
            crate::rt::actors::check_stack();
            let which = tag(w);
            shapes[which].fields.iter().enumerate().fold(which as u64 + 17, |h, (i, (_, t))| mix(h, hash(word(w, i), *t)))
        }
        Form::Address => if word(w, 0) < 0 { mix(word(w, 1) as u64, 19) } else { mix(word(w, 0) as u64, text::hash(text::str(word(w, 2)))) },
        Form::File => word(w, 0) as u64,
        Form::Function => w as u64,
    }
}

// ---- showing

/// A Float the way programs print it: 2.0, 0.1, 1e+21.
pub fn show_float(x: f64, out: &mut String) {
    if x.is_nan() { return out.push_str("nan") }
    if x.is_infinite() { return out.push_str(if x > 0.0 { "inf" } else { "-inf" }) }
    if x == 0.0 { return out.push_str("0.0") }
    if x == x.trunc() && x.abs() < 1e21 { return write!(out, "{x:.1}").unwrap() }
    if (1e-6..1e21).contains(&x.abs()) { return write!(out, "{x}").unwrap() }
    let s = format!("{x:e}");
    out.push_str(&if s.contains("e-") { s } else { s.replace('e', "e+") });
}

pub fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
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
        Form::Decimal => out.push_str(&Decimal::read(w).show()),
        Form::Sized { signed: false, .. } => write!(out, "{}", w as u64).unwrap(),
        Form::Sized { .. } => write!(out, "{w}").unwrap(),
        Form::New(name, inner) => {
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
        Form::Shapes { name, is_struct, shapes } => {
            crate::rt::actors::check_stack();
            let shape = &shapes[tag(w)];
            out.push_str(if *is_struct { name } else { &shape.name });
            if shape.fields.is_empty() {
                if *is_struct { out.push_str(" {  }") }
                return;
            }
            out.push_str(if *is_struct { " { " } else { "(" });
            for (i, (field, t)) in shape.fields.iter().enumerate() {
                if i > 0 { out.push_str(", ") }
                if *is_struct { write!(out, "{field}: ").unwrap() }
                show(word(w, i), *t, true, out);
            }
            out.push_str(if *is_struct { " }" } else { ")" });
        }
        Form::Address => crate::rt::actors::show_address(w, out),
        Form::File => write!(out, "<File {}>", crate::rt::world::path_of(word(w, 0))).unwrap(),
        Form::Function => out.push_str("<Function>"),
    }
}

pub fn shown(w: i64, t: usize, inside: bool) -> String {
    let mut out = String::new();
    show(w, t, inside, &mut out);
    out
}
