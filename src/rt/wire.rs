//! Values on their way to another node. Both sides know the type of each value, so only what is in it goes
//! over. That the types are the same is made sure before: `describe` says all of a type that counts for this.

use crate::rt::actors::with_room;
use crate::rt::decimal::Decimal;
use crate::rt::heap::*;
use crate::rt::values::{shapes, tag, ty, Form};
use crate::rt::{bytes, list, map, text};

/// What came is not what it should be. Among nodes that agree about their types this never happens, so whoever
/// finds it ends the connection.
#[derive(Debug)]
pub struct Bad(pub &'static str);

pub type Res<T> = Result<T, Bad>;

/// Nobody sends something deeper on purpose, and it has to fit on the stack of whoever reads.
const DEEPEST: usize = 100_000;

pub fn put_number(n: u64, out: &mut Vec<u8>) {
    let mut n = n;
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub fn put_bytes(data: &[u8], out: &mut Vec<u8>) {
    put_number(data.len() as u64, out);
    out.extend_from_slice(data);
}

/// What came and was not read yet.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        if n > self.0.len() { return Err(Bad("it ends too soon")) }
        let (first, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(first)
    }

    pub fn byte(&mut self) -> Res<u8> { Ok(self.take(1)?[0]) }

    pub fn number(&mut self) -> Res<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            n |= ((b & 0x7f) as u64) << shift;
            if b < 0x80 { return Ok(n) }
        }
        Err(Bad("a number is too long"))
    }

    /// How many things follow, each of which takes at least a byte.
    pub fn count(&mut self) -> Res<usize> {
        let n = self.number()? as usize;
        if n > self.0.len() { return Err(Bad("it ends too soon")) }
        Ok(n)
    }

    pub fn bytes(&mut self) -> Res<&'a [u8]> {
        let n = self.count()?;
        self.take(n)
    }

    pub fn text(&mut self) -> Res<&'a str> { std::str::from_utf8(self.bytes()?).map_err(|_| Bad("a string is no UTF-8")) }

    pub fn id(&mut self) -> Res<u128> { Ok(u128::from_le_bytes(self.take(16)?.try_into().unwrap())) }
}

/// Small numbers take little room, also below zero.
fn folded(n: i64) -> u64 { ((n << 1) ^ (n >> 63)) as u64 }
fn unfolded(n: u64) -> i64 { (n >> 1) as i64 ^ -((n & 1) as i64) }

/// Writes a value. Only whoever knows the nodes can write an address.
pub fn write(w: i64, t: usize, out: &mut Vec<u8>, address: &dyn Fn(i64, &mut Vec<u8>)) {
    match &ty(t).form {
        // So that everything takes some room, and nobody can say that there are a billion of nothing.
        Form::Unit | Form::Infinity => out.push(0),
        Form::Int | Form::Sized { .. } => put_number(folded(w), out),
        Form::Float => out.extend_from_slice(&w.to_le_bytes()),
        Form::Bool => out.push(w as u8),
        Form::Text => put_bytes(text::raw(w), out),
        Form::Bytes => put_bytes(bytes::data(w), out),
        Form::Decimal => put_bytes(Decimal::read(w).show().as_bytes(), out),
        Form::New(_, inner, _) => write(w, *inner, out, address),
        Form::List(item) => {
            let items = list::items(w);
            put_number(items.len() as u64, out);
            with_room(|| items.iter().for_each(|x| write(*x, *item, out, address)));
        }
        Form::Map(key, value) => {
            put_number(map::len(w) as u64, out);
            with_room(|| for (k, v) in map::entries(w) {
                write(k, *key, out, address);
                write(v, *value, out, address);
            });
        }
        Form::Shapes { shapes, .. } => {
            let which = tag(w);
            put_number(which as u64, out);
            with_room(|| shapes[which].fields.iter().enumerate().for_each(|(i, (_, t))| write(word(w, i), *t, out, address)));
        }
        Form::Address => address(w, out),
        Form::Function | Form::Table(_) | Form::Caller(_) | Form::Pointer(_) => unreachable!("`describe` says that these stay here"),
    }
}

/// Makes a value in the heap in use. After a mistake what is there already goes with that heap.
pub fn read(t: usize, from: &mut Reader, depth: usize, address: &dyn Fn(&mut Reader) -> Res<i64>) -> Res<i64> {
    if depth > DEEPEST { return Err(Bad("it is too deep")) }
    Ok(match &ty(t).form {
        Form::Unit | Form::Infinity => { from.byte()?; 0 }
        Form::Int => unfolded(from.number()?),
        Form::Sized { bits, signed, .. } => {
            let n = unfolded(from.number()?);
            let fits = match (*bits, *signed) {
                (64, _) => true,
                (bits, false) => n >= 0 && n < 1 << bits,
                (bits, true) => n >= -(1 << (bits - 1)) && n < 1 << (bits - 1),
            };
            if !fits { return Err(Bad("a number is too large")) }
            n
        }
        Form::Float => i64::from_le_bytes(from.take(8)?.try_into().unwrap()),
        Form::Bool => match from.byte()? { n @ 0..=1 => n as i64, _ => return Err(Bad("neither true nor false")) },
        Form::Text => text::make(from.text()?),
        Form::Bytes => bytes::make(from.bytes()?),
        Form::Decimal => Decimal::parse(from.text()?).ok_or(Bad("no Decimal"))?.write(),
        Form::New(_, inner, _) => read(*inner, from, depth + 1, address)?,
        Form::List(item) => {
            let n = from.count()?;
            let items = (0..n).map(|_| read(*item, from, depth + 1, address)).collect::<Res<Vec<i64>>>()?;
            list::make(t, &items)
        }
        Form::Map(key, value) => {
            let n = from.count()?;
            let mut w = map::empty(t, n);
            for _ in 0..n {
                let k = read(*key, from, depth + 1, address)?;
                w = map::put(w, k, read(*value, from, depth + 1, address)?);
            }
            w
        }
        Form::Shapes { .. } => {
            let which = from.number()? as usize;
            let Some(shape) = shapes(t).get(which) else { return Err(Bad("a type has no such variant")) };
            if shape.fields.is_empty() { return Ok(which as i64 + 1) }
            let parts = shape.fields.iter().map(|(_, t)| read(*t, from, depth + 1, address)).collect::<Res<Vec<i64>>>()?;
            let w = new(Kind::Parts, t, which, parts.len() * 8);
            parts.iter().enumerate().for_each(|(i, v)| set(w, i, *v));
            w
        }
        Form::Address => address(from)?,
        Form::Function | Form::Table(_) | Form::Caller(_) | Form::Pointer(_) => return Err(Bad("this never leaves its node")),
    })
}

/// How a type is written in a program, for people.
pub fn named(t: usize) -> String {
    let all = |types: &[usize]| types.iter().map(|t| named(*t)).collect::<Vec<_>>().join(", ");
    match &ty(t).form {
        Form::Unit => "Void".into(),
        Form::Int => "Int".into(),
        Form::Infinity => "infinity".into(),
        Form::Float => "Float".into(),
        Form::Bool => "Bool".into(),
        Form::Text => "String".into(),
        Form::Bytes => "Bytes".into(),
        Form::Decimal => "Decimal".into(),
        Form::Sized { name, .. } | Form::New(name, ..) | Form::Pointer(name) => name.clone(),
        Form::List(item) => format!("List[{}]", named(*item)),
        Form::Map(key, value) => format!("Map[{}]", all(&[*key, *value])),
        Form::Shapes { name, shapes, .. } if name.is_empty() => format!("({})", all(&shapes[0].fields.iter().map(|f| f.1).collect::<Vec<_>>())),
        Form::Shapes { name, shapes, .. } if name == "Option" => format!("Option[{}]", named(shapes[0].fields[0].1)),
        Form::Shapes { name, shapes, .. } if name == "Result" => format!("Result[{}, {}]", named(shapes[0].fields[0].1), named(shapes[1].fields[0].1)),
        Form::Shapes { name, .. } => name.clone(),
        Form::Function => "a function".into(),
        Form::Address => "Address".into(),
        Form::Table(_) => "a table".into(),
        Form::Caller(_) => "a caller".into(),
    }
}

/// Everything about a type that `write` and `read` go by, with the names of all parts. Two programs can exchange
/// values of a type if this is the same in both. A type that was there already is only a number, so this has an
/// end. Gives what cannot leave its node, if there is something in it.
pub fn describe(t: usize, seen: &mut Vec<usize>, out: &mut String) -> Option<String> {
    use std::fmt::Write;
    if matches!(ty(t).form, Form::Shapes { .. } | Form::New(..)) {
        if let Some(at) = seen.iter().position(|s| *s == t) {
            write!(out, "^{at}").unwrap();
            return None;
        }
        seen.push(t);
    }
    let mut stays = None;
    let mut part = |t: usize, out: &mut String| { let s = with_room(|| describe(t, seen, out)); if stays.is_none() { stays = s } };
    match &ty(t).form {
        Form::Function | Form::Table(_) | Form::Caller(_) | Form::Pointer(_) => {
            out.push_str(&named(t));
            return Some(named(t));
        }
        Form::List(item) => {
            out.push_str("List[");
            part(*item, out);
            out.push(']');
        }
        Form::Map(key, value) => {
            out.push_str("Map[");
            part(*key, out);
            out.push_str(", ");
            part(*value, out);
            out.push(']');
        }
        Form::New(name, inner, _) => {
            write!(out, "{name}(").unwrap();
            part(*inner, out);
            out.push(')');
        }
        Form::Shapes { name, is_struct, shapes } => {
            out.push_str(name);
            out.push('{');
            for (i, s) in shapes.iter().enumerate() {
                if i > 0 { out.push_str(" | ") }
                if !is_struct { out.push_str(&s.name) }
                for (i, (field, t)) in s.fields.iter().enumerate() {
                    out.push_str(if i > 0 { ", " } else if *is_struct { "" } else { " " });
                    if !field.is_empty() { write!(out, "{field}: ").unwrap() }
                    part(*t, out);
                }
            }
            out.push('}');
        }
        _ => out.push_str(&named(t)),
    }
    stays
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_come_back() {
        for n in [0, 1, -1, 63, 64, -64, -65, 300, i64::MAX, i64::MIN] {
            let mut out = vec![];
            put_number(folded(n), &mut out);
            let mut from = Reader(&out);
            assert_eq!((unfolded(from.number().unwrap()), from.0.len()), (n, 0));
        }
        assert!(Reader(&[0x80; 12]).number().is_err() && Reader(&[0x80]).number().is_err());
        assert!(Reader(&[200, 1, 0]).count().is_err(), "more than there is");
        assert!(Reader(&[2, 0xff, 0xff]).text().is_err());
    }
}
