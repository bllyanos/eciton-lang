//! What JSON and YAML have in common: a tree of data, and the way from and to values.

use crate::rt::actors::{global, with_room};
use crate::rt::decimal::Decimal;
use crate::rt::heap::{keep, set, word};
use crate::rt::values::{base, quote, release, shapes, show_float, shown, tag, ty, Form, Shape};
use crate::rt::{bytes, json, library::make, list, map, text};
use std::borrow::Cow;

// Where the names of a format are in `Shape::names`, as in `FORMATS` of check/notes.rs.
pub const JSON: usize = 0;
pub const YAML: usize = 1;
pub const SQLITE: usize = 2;
pub const CSV: usize = 3;
/// The names of the program itself.
pub const PLAIN: usize = 4;
/// The same, where every value was written as a text, as on the command line.
pub const TEXTS: usize = 5;

/// How many lists and objects may stand in each other.
pub const DEEPEST: usize = 128;

#[derive(Clone, Debug, PartialEq)]
pub enum Data<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A number that is only written, with all its digits.
    Digits(Cow<'a, str>),
    Text(Cow<'a, str>),
    /// Only a database has a place for them. Everywhere else they are a text in base64.
    Bytes(Vec<u8>),
    List(Vec<Data<'a>>),
    Map(Vec<(Cow<'a, str>, Data<'a>)>),
}

impl Data<'_> {
    /// The same with texts of its own. What `read` gives only lasts as long as the value it is about.
    pub fn owned(self) -> Data<'static> {
        match self {
            Data::Null => Data::Null,
            Data::Bool(b) => Data::Bool(b),
            Data::Int(n) => Data::Int(n),
            Data::Float(x) => Data::Float(x),
            Data::Digits(s) => Data::Digits(Cow::Owned(s.into_owned())),
            Data::Text(s) => Data::Text(Cow::Owned(s.into_owned())),
            Data::Bytes(b) => Data::Bytes(b),
            Data::List(all) => Data::List(all.into_iter().map(Data::owned).collect()),
            Data::Map(all) => Data::Map(all.into_iter().map(|(k, v)| (Cow::Owned(k.into_owned()), v.owned())).collect()),
        }
    }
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

// The order of the shapes of `Json` in library/json.etn.
pub const NULL: usize = 0;
pub const FLAG: usize = 1;
pub const WHOLE: usize = 2;
pub const NUMBER: usize = 3;
pub const TEXT: usize = 4;
pub const ARRAY: usize = 5;
pub const OBJECT: usize = 6;

/// Whether values of a type are of the type `Json`.
pub fn is_json(t: usize) -> bool {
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
        Data::Digits(s) if !is_whole(s) => match s.parse::<f64>() {
            Ok(x) if x.is_finite() => shape(NUMBER, x.to_bits() as i64),
            _ => return Err(format!("{s} does not fit in a Float")),
        },
        Data::Digits(s) => shape(WHOLE, s.parse().map_err(|_| too_big(s))?),
        Data::Text(s) => shape(TEXT, text::make(s)),
        Data::Bytes(_) => return Err(no_form("bytes")),
        Data::List(all) => {
            let mut parts = Parts::new(all.len());
            for x in all { parts.made.push((with_room(|| build(x, t))?, t)) }
            let items: Vec<i64> = std::mem::take(&mut parts.made).into_iter().map(|p| p.0).collect();
            shape(ARRAY, list::make(part(ARRAY), &items))
        }
        Data::Map(all) => {
            let mut m = map::empty(part(OBJECT), all.len());
            for (key, value) in all {
                let v = with_room(|| build(value, t)).inspect_err(|_| release(m))?;
                m = map::put(m, text::make(key), v);
            }
            shape(OBJECT, m)
        }
    })
}

/// Whether a type is an Option of an Option. As a field in JSON and YAML it tells what is missing from what
/// is null: `None` is not there at all, and `Some(None)` is null.
pub fn is_double(t: usize) -> bool {
    let within = |t: usize| match &ty(base(t)).form { Form::Shapes { name, shapes, .. } if name == "Option" => Some(shapes[0].fields[0].1), _ => None };
    within(t).and_then(within).is_some()
}

/// Whether a field is left out where fields have names.
pub fn is_left_out(w: i64, t: usize) -> bool {
    w == NOTHING && is_double(t)
}

/// `None`.
const NOTHING: i64 = 2;

/// `Some(None)`, for a type that `is_double`.
pub fn just_null(t: usize) -> i64 {
    filled(base(t), 0, &[NOTHING])
}

/// Turns any value into data.
pub fn read(w: i64, t: usize, format: usize) -> Result<Data<'static>, String> {
    read_at(w, base(t), format, 0)
}

fn read_at(w: i64, t: usize, format: usize, depth: usize) -> Result<Data<'static>, String> {
    if depth > DEEPEST { return Err(too_deep()) }
    let inner = |w: i64, t: usize| with_room(|| read_at(w, base(t), format, depth + 1));
    Ok(match &ty(t).form {
        Form::Unit => Data::Null,
        Form::Int => Data::Int(w),
        Form::Sized { .. } => Data::Digits(shown(w, t, false).into()),
        Form::Float => Data::Float(f64::from_bits(w as u64)),
        Form::Bool => Data::Bool(w != 0),
        Form::Text => Data::Text(text::str(w).into()),
        Form::Decimal => Data::Digits(Decimal::read(w).show().into()),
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
            let mut parts = shape.fields.iter().enumerate().map(|(i, (_, t))| (shape.field_in(format, i), word(w, i), *t));
            // What stands in a Json is no level of its own.
            if is_json(t) {
                return match i {
                    NULL => Ok(Data::Null),
                    _ => read_at(word(w, 0), base(shape.fields[0].1), format, depth),
                };
            }
            match name.as_str() {
                "Option" => return parts.next().map_or(Ok(Data::Null), |(_, w, t)| inner(w, t)),
                "" => // a tuple
                    return Ok(Data::List(parts.map(|(_, w, t)| inner(w, t)).collect::<Result<_, _>>()?)),
                "Function" | "Result" => return Err(no_form(name)),
                _ if !is_struct && shape.fields.is_empty() => return Ok(Data::Text(shape.name_in(format).into())),
                _ => {}
            }
            let kind = (!is_struct).then(|| Ok(("type".into(), Data::Text(shape.name_in(format).into()))));
            let fields = parts.filter(|(_, w, t)| !(matches!(format, JSON | YAML) && is_left_out(*w, *t))).map(|(name, w, t)| Ok((name.into(), inner(w, t)?)));
            Data::Map(kind.into_iter().chain(fields).collect::<Result<_, String>>()?)
        }
        Form::New(..) => unreachable!("a type behind newtypes"),
        Form::Infinity => return Err(no_form("infinity")),
        Form::Function => return Err(no_form("a function")),
        Form::Address => return Err(no_form("an address")),
        Form::Table(_) => return Err(no_form("a table")),
        Form::Caller(_) => return Err(no_form("somebody who waits")),
        Form::Pointer(_) => return Err(no_form("something of C")),
        Form::Bytes if format == SQLITE => Data::Bytes(bytes::data(w).to_vec()),
        Form::Bytes => Data::Text(bytes::base64(bytes::data(w)).into()),
    })
}

fn no_form(what: &str) -> String {
    format!("{what} is no data, so it cannot be written")
}

/// More than anybody counts with.
const MOST_DIGITS: usize = 1000;

/// So many places where data does not fit are enough to know. Each of them takes more memory than what is wrong there.
const MOST_MISSES: usize = 100;

/// Where data does not fit a type. There is at least one.
struct Unfit(Vec<Miss>);

/// Why something does not fit, and where.
struct Miss {
    /// From the inside out: `.name` or `[2]`.
    path: Vec<String>,
    why: String,
    /// The field that is not there, if it is about that.
    missing: Option<String>,
}

impl Miss {
    fn place(&self) -> String {
        let path: String = self.path.iter().rev().map(String::as_str).collect();
        path.trim_start_matches('.').into()
    }
}

impl Unfit {
    /// All of it is in this part of something larger.
    fn within(mut self, part: impl Fn() -> String) -> Unfit {
        for m in &mut self.0 { m.path.push(part()) }
        self
    }
}

/// Reads data right into a value of a type. An error is about the first thing that does not fit.
pub fn fit(d: &Data, t: usize, format: usize) -> Result<i64, String> {
    fit_in(d, base(t), format).map_err(|e| {
        let first = e.0.into_iter().next().unwrap();
        match first.place().as_str() { "" => first.why, path => format!("{path}: {}", first.why) }
    })
}

/// The same, with everything that does not fit: where, and why.
pub fn fit_or_all(d: &Data, t: usize, format: usize) -> Result<i64, Vec<(String, String)>> {
    fit_in(d, base(t), format).map_err(|e| e.0.into_iter().take(MOST_MISSES).map(|mut m| match m.missing.take() {
        Some(name) => {
            m.path.insert(0, format!(".{name}"));
            (m.place(), "is missing".into())
        }
        None => (m.place(), m.why),
    }).collect())
}

/// The same, for whoever does not need to know why.
pub fn fit_one(d: &Data, t: usize, format: usize) -> Option<i64> {
    fit_in(d, base(t), format).ok()
}

/// A key of a map whose keys have this type.
pub fn fit_key_of(name: &str, t: usize) -> Option<i64> {
    fit_key(name, t).ok()
}

/// Reads a row of a table into a value. Its columns are the fields of a struct, the parts of a
/// tuple, or if there is only one, the value itself.
pub fn fit_row(names: &[String], mut row: Vec<Data<'static>>, t: usize) -> Result<i64, String> {
    let t = base(t);
    let has_names = match &ty(t).form {
        Form::Map(..) => true,
        Form::Shapes { name, .. } if name == "Option" => false,
        Form::Shapes { is_struct, .. } => *is_struct || is_json(t) || row.len() > 1,
        _ => false,
    };
    let d = match &ty(t).form {
        Form::Shapes { name, .. } if name.is_empty() => Data::List(match parts_of_row(names) {
            Some(parts) => together(names, &parts, row),
            None => row,
        }),
        _ if has_names => Data::Map(names.iter().map(|n| n.clone().into()).zip(row).collect()),
        _ if row.len() == 1 => row.pop().unwrap(),
        _ => return Err(format!("this has {} columns, which do not fit in one value. Read them into a struct or a tuple", row.len())),
    };
    fit(&d, t, SQLITE)
}

/// Where columns say with their names to which part of a tuple they belong, as `0.id`, `0.name` and
/// `1?.id` do: how many columns each part has, and whether it is missing if all of them are NULL.
fn parts_of_row(names: &[String]) -> Option<Vec<(usize, bool)>> {
    let mut parts: Vec<(usize, bool)> = vec![];
    if !names.iter().any(|n| n.contains('.')) { return None }
    for name in names {
        let part = name.split_once('.').map_or(name.as_str(), |n| n.0);
        let number = part.strip_suffix('?').unwrap_or(part);
        let i = if number.bytes().all(|b| b.is_ascii_digit()) { number.parse::<usize>().ok()? } else { return None };
        if i == parts.len() { parts.push((0, part.len() > number.len())) }
        if i + 1 != parts.len() { return None }
        parts[i].0 += 1;
    }
    Some(parts)
}

/// The columns of a row as the parts of a tuple: those with a name after the dot are the fields of one.
fn together(names: &[String], parts: &[(usize, bool)], row: Vec<Data<'static>>) -> Vec<Data<'static>> {
    let mut all = names.iter().zip(row);
    parts.iter().map(|(count, can_miss)| {
        let mut own: Vec<_> = all.by_ref().take(*count).collect();
        if *can_miss && own.iter().all(|c| matches!(c.1, Data::Null)) { return Data::Null }
        if own.len() == 1 && !own[0].0.contains('.') { return own.remove(0).1 }
        Data::Map(own.into_iter().map(|(n, d)| (n.split_once('.').map_or(n.as_str(), |n| n.1).to_string().into(), d)).collect())
    }).collect()
}

fn unfit<T>(why: String) -> Result<T, Unfit> {
    Err(Unfit(vec![Miss { path: vec![], why, missing: None }]))
}

/// Data in a few words.
fn seen(d: &Data) -> String {
    const LONG: usize = 30;
    match d {
        Data::Null => "null".into(),
        Data::Bool(b) => b.to_string(),
        Data::Int(n) => n.to_string(),
        Data::Digits(s) => s.to_string(),
        Data::Float(x) => {
            let mut s = String::new();
            show_float(*x, &mut s);
            s
        }
        Data::Text(s) => {
            let mut out = String::new();
            let end = s.char_indices().nth(LONG).map_or(s.len(), |c| c.0);
            quote(&s[..end], &mut out);
            if end < s.len() { format!("a string that starts with {out}") } else { out }
        }
        Data::Bytes(_) => "bytes".into(),
        Data::List(_) => "a list".into(),
        Data::Map(_) => "an object".into(),
    }
}

/// Holds the parts of a value until all of them are there.
struct Parts {
    made: Vec<(i64, usize)>,
    wrong: Vec<Miss>,
}

impl Parts {
    fn new(count: usize) -> Parts {
        Parts { made: Vec::with_capacity(count), wrong: vec![] }
    }

    fn add(&mut self, part: Result<i64, Unfit>, t: usize) {
        match part {
            Ok(w) => self.made.push((w, t)),
            Err(e) => self.wrong.extend(e.0),
        }
    }

    fn is_enough(&self) -> bool { self.wrong.len() >= MOST_MISSES }

    fn take(mut self) -> Result<Vec<i64>, Unfit> {
        if !self.wrong.is_empty() { return Err(Unfit(std::mem::take(&mut self.wrong))) }
        Ok(std::mem::take(&mut self.made).into_iter().map(|p| p.0).collect())
    }
}

impl Drop for Parts {
    fn drop(&mut self) {
        for (w, t) in &self.made { if ty(*t).counted { release(*w) } }
    }
}

fn fit_in(d: &Data, t: usize, format: usize) -> Result<i64, Unfit> {
    if matches!(format, TEXTS | CSV) && let Data::Text(s) = d {
        let is_number = |s: &str| json::parse_exactly(s).is_ok_and(|d| matches!(d, Data::Int(_) | Data::Digits(_)));
        let meant = match &ty(t).form {
            Form::Int | Form::Sized { .. } | Form::Float | Form::Decimal if is_number(s) => json::parse_exactly(s).ok(),
            Form::Bool if s == "true" || s == "false" => Some(Data::Bool(s == "true")),
            _ => None,
        };
        if let Some(d) = meant { return fit_in(&d, t, PLAIN) }
    }
    let inner = |d: &Data, t: usize, at: &dyn Fn() -> String| with_room(|| fit_in(d, base(t), format)).map_err(|e| e.within(at));
    let wanted = |what: &str| unfit(format!("expected {what}, got {}", seen(d)));
    match (&ty(t).form, d) {
        (Form::Unit, Data::Null) => Ok(0),
        (Form::Unit, _) => wanted("null"),
        (Form::Int, Data::Int(n)) => Ok(*n),
        (Form::Int, Data::Digits(s)) if is_whole(s) => unfit(too_big(s)),
        (Form::Int, _) => wanted("an integer"),
        (Form::Sized { name, bits, signed }, Data::Int(_) | Data::Digits(_)) => {
            let n = match d {
                Data::Int(n) => *n as i128,
                Data::Digits(s) if is_whole(s) => s.parse().unwrap_or(i128::MAX),
                _ => return wanted("an integer"),
            };
            let (low, high) = if *signed { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
            if n < low || n > high { return unfit(format!("{} does not fit in {name}, which goes from {low} to {high}", seen(d))) }
            Ok(n as i64)
        }
        (Form::Sized { .. }, _) => wanted("an integer"),
        (Form::Float, Data::Int(n)) => Ok((*n as f64).to_bits() as i64),
        (Form::Float, Data::Float(x)) => Ok(x.to_bits() as i64),
        (Form::Float, Data::Digits(s)) => match s.parse::<f64>() {
            Ok(x) if x.is_finite() => Ok(x.to_bits() as i64),
            _ => unfit(format!("{s} does not fit in a Float")),
        },
        (Form::Float, _) => wanted("a number"),
        // To multiply or divide takes the square of that, and strangers write as many as they like.
        (Form::Decimal, Data::Digits(s)) if format != SQLITE && s.len() > MOST_DIGITS => unfit(format!("a Decimal from outside has at most {MOST_DIGITS} digits")),
        (Form::Decimal, Data::Int(_) | Data::Float(_) | Data::Digits(_)) => match Decimal::parse(&seen(d)) {
            Some(n) => Ok(n.write()),
            None => wanted("a number without an exponent"),
        },
        (Form::Decimal, Data::Text(s)) if format == SQLITE => Decimal::parse(s).map_or_else(|| wanted("a number"), |n| Ok(n.write())),
        (Form::Decimal, _) => wanted("a number"),
        (Form::Bool, Data::Bool(b)) => Ok(*b as i64),
        (Form::Bool, Data::Int(n @ (0 | 1))) if format == SQLITE => Ok(*n),
        (Form::Bool, _) => wanted("true or false"),
        (Form::Text, Data::Text(s)) => Ok(text::make(s)),
        (Form::Text, _) => wanted("a string"),
        (Form::Bytes, Data::Bytes(b)) => Ok(bytes::make(b)),
        (Form::Bytes, Data::Text(s)) if format != SQLITE => bytes::from_base64(s).map_or_else(|| wanted("bytes in base64"), |b| Ok(bytes::make(&b))),
        (Form::Bytes, _) => wanted(if format == SQLITE { "bytes" } else { "bytes in base64" }),
        (Form::List(item), Data::List(all)) => {
            let mut parts = Parts::new(all.len());
            for (i, x) in all.iter().enumerate() {
                parts.add(inner(x, *item, &|| format!("[{i}]")), *item);
                if parts.is_enough() { break }
            }
            Ok(list::make(t, &parts.take()?))
        }
        (Form::List(_), _) => wanted("a list"),
        (Form::Map(key, value), Data::Map(all)) => {
            let mut m = map::empty(t, all.len());
            let mut wrong = vec![];
            for (name, x) in all {
                let made = fit_key(name, base(*key)).and_then(|k| match inner(x, *value, &|| format!("[{}]", seen(&Data::Text(name.as_ref().into())))) {
                    Ok(v) => Ok((k, v)),
                    Err(e) => {
                        if ty(*key).counted { release(k) }
                        Err(e)
                    }
                });
                match made {
                    Ok((k, v)) => m = map::put(m, k, v),
                    Err(e) => wrong.extend(e.0),
                }
                if wrong.len() >= MOST_MISSES { break }
            }
            if wrong.is_empty() { return Ok(m) }
            release(m);
            Err(Unfit(wrong))
        }
        (Form::Map(..), _) => wanted("an object"),
        (Form::Shapes { .. }, _) if is_json(t) => build(d, t).or_else(unfit),
        (Form::Shapes { name, .. }, _) if name == "Option" => match d {
            Data::Null => Ok(NOTHING),
            _ => {
                let item = shapes(t)[0].fields[0].1;
                let v = with_room(|| fit_in(d, base(item), format))?;
                Ok(filled(t, 0, &[v]))
            }
        },
        (Form::Shapes { name, shapes, .. }, _) if name.is_empty() => {
            let fields = &shapes[0].fields;
            let all = match d { Data::List(all) if all.len() == fields.len() => all, _ => return wanted(&format!("a list of {}", fields.len())) };
            let mut parts = Parts::new(all.len());
            for (i, (x, f)) in all.iter().zip(fields).enumerate() { parts.add(inner(x, f.1, &|| format!("[{i}]")), f.1) }
            Ok(filled(t, 0, &parts.take()?))
        }
        (Form::Shapes { name, is_struct: true, shapes }, _) => match d {
            Data::Map(all) => fit_shape(all, t, 0, &shapes[0], format),
            _ => wanted(name),
        },
        (Form::Shapes { name, shapes, .. }, _) if name != "Result" && name != "Function" => {
            let (called, all): (&str, &[_]) = match d {
                Data::Text(s) => (s, &[]),
                Data::Map(all) => match all.iter().rev().find(|e| e.0 == "type") {
                    Some((_, Data::Text(s))) => (s, all),
                    Some((_, other)) => return unfit(format!("expected the name of a variant, got {}", seen(other))).map_err(|e| e.within(|| ".type".into())),
                    None => return unfit(format!("`type` is missing, which says the variant of {name}")),
                },
                _ => return wanted(name),
            };
            match shapes.iter().position(|s| s.name_in(format) == called) {
                Some(i) if matches!(d, Data::Map(_)) || shapes[i].fields.is_empty() => fit_shape(all, t, i, &shapes[i], format),
                Some(_) => wanted(&format!("an object with the fields of {called}")),
                None => {
                    let known: Vec<&str> = shapes.iter().map(|s| s.name_in(format)).collect();
                    unfit(format!("{} is no variant of {name}, which has {}", seen(&Data::Text(called.into())), known.join(", ")))
                }
            }
        }
        _ => unfit("values of this type cannot be read from data".into()),
    }
}

/// The fields of a form as data for a type. What was left empty is missing where that is
/// possible, and a box that is not checked is not sent at all.
pub fn of_form(sent: Vec<(String, String)>, t: usize) -> Data<'static> {
    let mut left = sent;
    let mut all = vec![];
    for (name, of) in shapes(base(t)).first().map_or(&[][..], |s| &s.fields) {
        let mine: Vec<String> = left.extract_if(.., |e| e.0 == *name).map(|e| e.1).collect();
        let text = |s: String| Data::Text(s.into());
        let value = match (&ty(base(*of)).form, mine.last()) {
            (Form::List(_), _) => Data::List(mine.into_iter().map(text).collect()),
            (Form::Bool, last) => Data::Bool(last.is_some_and(|s| s != "false")),
            (Form::Shapes { name, .. }, Some(s)) if name == "Option" && s.is_empty() => continue,
            (_, Some(s)) => text(s.clone()),
            (_, None) => continue,
        };
        all.push((Cow::Owned(name.clone()), value));
    }
    all.extend(left.into_iter().map(|(name, s)| (name.into(), Data::Text(s.into()))));
    Data::Map(all)
}

/// A struct made of the cells of a row, by the names of its columns.
pub fn fit_cells(header: &[i64], cells: &[i64], t: usize) -> Result<i64, String> {
    let Some(shape) = struct_of(t) else { return Err("a row only fits in a struct".into()) };
    let fields = shape.fields.iter().enumerate().filter_map(|(i, (_, of))| {
        let name = shape.field_in(CSV, i);
        let at = header.iter().position(|n| text::str(*n) == name)?;
        let cell = text::str(*cells.get(at)?);
        let (of, is_option) = match &ty(base(*of)).form {
            Form::Shapes { name, shapes, .. } if name == "Option" => (base(shapes[0].fields[0].1), true),
            _ => (base(*of), false),
        };
        Some((name.into(), match &ty(of).form {
            _ if is_option && cell.is_empty() => Data::Null,
            Form::Int | Form::Sized { .. } | Form::Float | Form::Decimal => Data::Text(cell.trim().into()),
            // Spreadsheets write TRUE.
            Form::Bool => Data::Text(cell.trim().to_ascii_lowercase().into()),
            _ => Data::Text(cell.into()),
        }))
    }).collect();
    fit(&Data::Map(fields), t, CSV)
}

fn struct_of(t: usize) -> Option<&'static Shape> {
    match &ty(base(t)).form { Form::Shapes { is_struct: true, shapes, .. } => shapes.first(), _ => None }
}

/// The names of the columns for a struct.
pub fn columns(t: usize) -> Vec<String> {
    let shape = struct_of(t);
    shape.iter().flat_map(|s| (0..s.fields.len()).map(|i| s.field_in(CSV, i).into())).collect()
}

/// What stands in the cells for a struct.
pub fn cells(w: i64, t: usize) -> Result<Vec<String>, String> {
    let Some(shape) = struct_of(t) else { return Err("only a struct can be a row".into()) };
    shape.fields.iter().enumerate().map(|(i, (_, of))| Ok(match read(word(w, i), *of, CSV)? {
        Data::Null => String::new(),
        Data::Text(s) => s.into_owned(),
        Data::List(_) | Data::Map(_) => return Err(format!("`{}` has parts, and a cell holds a single value", shape.field_in(CSV, i))),
        other => seen(&other),
    })).collect()
}

pub fn is_whole(digits: &str) -> bool {
    !digits.contains(['.', 'e', 'E'])
}

fn fit_key(name: &str, t: usize) -> Result<i64, Unfit> {
    match ty(t).form {
        Form::Text => Ok(text::make(name)),
        _ => match name.parse() {
            Ok(n) => fit_in(&Data::Int(n), t, JSON),
            Err(_) => unfit(format!("expected an integer as a key, got {}", seen(&Data::Text(name.into())))),
        },
    }
}

/// Makes a shape of its parts. One without parts is a small number.
pub fn filled(t: usize, tag: usize, parts: &[i64]) -> i64 {
    if parts.is_empty() { return tag as i64 + 1 }
    let w = make(parts.len() as i64, t as i64, tag as i64);
    for (i, p) in parts.iter().enumerate() { set(w, i, *p) }
    w
}

fn fit_shape(all: &[(Cow<str>, Data)], t: usize, tag: usize, shape: &Shape, format: usize) -> Result<i64, Unfit> {
    let mut parts = Parts::new(shape.fields.len());
    for (i, (_, of)) in shape.fields.iter().enumerate() {
        let name = shape.field_in(format, i);
        let is_option = matches!(&ty(base(*of)).form, Form::Shapes { name, .. } if name == "Option");
        // Of two with one name the last one counts.
        let found = all.iter().rev().find(|e| e.0 == name);
        let part = match found {
            Some((_, Data::Null)) if matches!(format, JSON | YAML) && is_double(*of) => Ok(just_null(*of)),
            Some((_, d)) => with_room(|| fit_in(d, base(*of), format)).map_err(|e| e.within(|| format!(".{name}"))),
            None => match shape.defaults.iter().find(|d| d.0 == i) {
                Some((_, constant)) => {
                    let w = global(*constant);
                    Ok(if ty(*of).counted { keep(w) } else { w })
                }
                None if is_option => Ok(NOTHING),
                None => Err(Unfit(vec![Miss { path: vec![], why: format!("`{name}` is missing"), missing: Some(name.into()) }])),
            },
        };
        parts.add(part, *of);
    }
    Ok(filled(t, tag, &parts.take()?))
}
