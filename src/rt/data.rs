//! What JSON and YAML have in common: a tree of data, and the way from and to values.

use crate::rt::actors::with_room;
use crate::rt::decimal::Decimal;
use crate::rt::heap::{set, word};
use crate::rt::values::{base, shapes, shown, tag, ty, Form};
use crate::rt::{library::make, list, map, text};
use std::borrow::Cow;

/// How many lists and objects may stand in each other.
pub const DEEPEST: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub enum Data<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A number that is only written, with all its digits.
    Digits(String),
    Text(Cow<'a, str>),
    List(Vec<Data<'a>>),
    Map(Vec<(Cow<'a, str>, Data<'a>)>),
}

/// A mistake in a text, at a position in bytes.
#[derive(Debug, PartialEq)]
pub struct Bad {
    pub at: usize,
    pub message: String,
}

impl Bad {
    pub fn shown(&self, source: &str) -> String {
        let before = &source.as_bytes()[..self.at.min(source.len())];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let start = before.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
        let column = String::from_utf8_lossy(&before[start..]).chars().count() + 1;
        format!("line {line}, column {column}: {}", self.message)
    }
}

pub fn too_deep() -> String {
    format!("this goes deeper than {DEEPEST} levels")
}

pub fn too_big(digits: &str) -> String {
    format!("{digits} does not fit in an Int, which has 64 bits")
}

// The order of the shapes of `Json` in library/json.swr.
const NULL: usize = 0;
const FLAG: usize = 1;
const WHOLE: usize = 2;
const NUMBER: usize = 3;
const TEXT: usize = 4;
const ARRAY: usize = 5;
const OBJECT: usize = 6;

/// Whether values of a type are of the type `Json`.
fn is_json(t: usize) -> bool {
    matches!(&ty(t).form, Form::Shapes { name, shapes, .. } if name == "Json" && shapes.len() == 7 && shapes[OBJECT].name == "Object")
}

/// Makes a value of the type `Json`.
pub fn build(data: &Data, t: usize) -> Result<i64, String> {
    let shape = |tag: usize, v: i64| {
        let w = make(1, t as i64, tag as i64);
        set(w, 0, v);
        w
    };
    let part = |tag: usize| shapes(t)[tag].fields[0].1;
    Ok(match data {
        Data::Null => NULL as i64 + 1,
        Data::Bool(b) => shape(FLAG, *b as i64),
        Data::Int(n) => shape(WHOLE, *n),
        Data::Float(x) => shape(NUMBER, x.to_bits() as i64),
        Data::Digits(s) if s.contains('.') => shape(NUMBER, s.parse::<f64>().unwrap().to_bits() as i64),
        Data::Digits(s) => shape(WHOLE, s.parse().map_err(|_| too_big(s))?),
        Data::Text(s) => shape(TEXT, text::make(s)),
        Data::List(all) => {
            let items = all.iter().map(|x| with_room(|| build(x, t))).collect::<Result<Vec<i64>, _>>()?;
            shape(ARRAY, list::make(part(ARRAY), &items))
        }
        Data::Map(all) => {
            let mut m = map::empty(part(OBJECT), all.len());
            for (key, value) in all { m = map::put(m, text::make(key), with_room(|| build(value, t))?) }
            shape(OBJECT, m)
        }
    })
}

/// Turns any value into data.
pub fn read(w: i64, t: usize) -> Result<Data<'static>, String> {
    read_at(w, base(t), 0)
}

fn read_at(w: i64, t: usize, depth: usize) -> Result<Data<'static>, String> {
    if depth > DEEPEST { return Err(too_deep()) }
    let inner = |w: i64, t: usize| with_room(|| read_at(w, base(t), depth + 1));
    Ok(match &ty(t).form {
        Form::Unit => Data::Null,
        Form::Int => Data::Int(w),
        Form::Sized { .. } => Data::Digits(shown(w, t, false)),
        Form::Float => Data::Float(f64::from_bits(w as u64)),
        Form::Bool => Data::Bool(w != 0),
        Form::Text => Data::Text(text::str(w).into()),
        Form::Decimal => Data::Digits(Decimal::read(w).show()),
        Form::List(item) => Data::List(list::items(w).iter().map(|x| inner(*x, *item)).collect::<Result<_, _>>()?),
        Form::Map(key, value) => {
            let key = base(*key);
            Data::Map(map::entries(w).map(|(k, v)| {
                let name = if let Form::Text = ty(key).form { text::str(k).into() } else { shown(k, key, false).into() };
                Ok((name, inner(v, *value)?))
            }).collect::<Result<_, String>>()?)
        }
        Form::Shapes { name, is_struct, shapes } => {
            let i = tag(w);
            let shape = &shapes[i];
            let mut parts = shape.fields.iter().enumerate().map(|(i, (name, t))| (name, word(w, i), *t));
            // What stands in a Json is no level of its own.
            if is_json(t) {
                return match i {
                    NULL => Ok(Data::Null),
                    _ => read_at(word(w, 0), base(shape.fields[0].1), depth),
                };
            }
            match name.as_str() {
                "Option" => return parts.next().map_or(Ok(Data::Null), |(_, w, t)| inner(w, t)),
                "" => // a tuple
                    return Ok(Data::List(parts.map(|(_, w, t)| inner(w, t)).collect::<Result<_, _>>()?)),
                "Function" | "Result" => return Err(no_form(name)),
                _ if !is_struct && shape.fields.is_empty() => return Ok(Data::Text(shape.name.as_str().into())),
                _ => {}
            }
            let kind = (!is_struct).then(|| Ok(("type".into(), Data::Text(shape.name.as_str().into()))));
            let fields = parts.map(|(name, w, t)| Ok((name.as_str().into(), inner(w, t)?)));
            Data::Map(kind.into_iter().chain(fields).collect::<Result<_, String>>()?)
        }
        Form::New(..) => unreachable!("a type behind newtypes"),
        Form::Infinity => return Err(no_form("infinity")),
        Form::Function => return Err(no_form("a function")),
        Form::Address => return Err(no_form("an address")),
        Form::File => return Err(no_form("a file")),
        Form::Bytes => return Err(no_form("bytes")),
    })
}

fn no_form(what: &str) -> String {
    format!("{what} is no data, so it cannot be written")
}
