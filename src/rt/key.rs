//! Keys as bytes that have the order of the keys: numbers by their size, texts letter by
//! letter, and tuples part by part. The bytes of a tuple begin with those of its first parts,
//! so everything below a prefix stands together.

use crate::rt::library::make;
use crate::rt::values::{base, shapes, ty, Form};
use crate::rt::{bytes, heap, text};
use heap::word;

const BYTES: u8 = 1;
const TEXT: u8 = 2;
const NUMBER: u8 = 3;
const BOOL: u8 = 4;

/// What ends a text cannot be in it, so a 0 inside is written as two bytes.
fn put(data: &[u8], out: &mut Vec<u8>) {
    for b in data { if *b == 0 { out.extend([0, 255]) } else { out.push(*b) } }
    out.push(0);
}

pub fn write(w: i64, t: usize, out: &mut Vec<u8>) {
    match &ty(base(t)).form {
        Form::Text => { out.push(TEXT); put(text::str(w).as_bytes(), out) }
        Form::Bytes => { out.push(BYTES); put(bytes::data(w), out) }
        Form::Bool => out.extend([BOOL, w as u8]),
        Form::Int | Form::Sized { signed: true, .. } => { out.push(NUMBER); out.extend((w ^ i64::MIN).to_be_bytes()) }
        Form::Sized { .. } => { out.push(NUMBER); out.extend(w.to_be_bytes()) }
        Form::Shapes { shapes, .. } => for (i, (_, t)) in shapes[0].fields.iter().enumerate() { write(word(w, i), *t, out) },
        _ => unreachable!("the checker knows what can be a key"),
    }
}

fn take<'a>(from: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (first, rest) = from.split_at_checked(n)?;
    *from = rest;
    Some(first)
}

/// The key that `write` made these bytes of, unless it had another type. `from` moves on.
fn read_at(from: &mut &[u8], t: usize) -> Option<i64> {
    let t = base(t);
    Some(match &ty(t).form {
        form @ (Form::Text | Form::Bytes) => {
            if take(from, 1)? != [if let Form::Text = form { TEXT } else { BYTES }] { return None }
            let mut data = vec![];
            loop {
                match take(from, 1)?[0] {
                    0 if from.first() == Some(&255) => { data.push(0); *from = &from[1..] }
                    0 => break,
                    b => data.push(b),
                }
            }
            if let Form::Text = form { text::make(std::str::from_utf8(&data).ok()?) } else { bytes::make(&data) }
        }
        Form::Bool => match take(from, 2)? { [BOOL, b @ (0 | 1)] => *b as i64, _ => return None },
        form @ (Form::Int | Form::Sized { .. }) => {
            let (kind, n) = take(from, 9)?.split_first()?;
            let n = i64::from_be_bytes(n.try_into().ok()?);
            if *kind != NUMBER { return None }
            match form {
                Form::Sized { signed: false, bits, .. } => { if *bits < 64 && n >> bits != 0 { return None } n }
                Form::Sized { bits, .. } => { let n = n ^ i64::MIN; if *bits < 64 && (n << (64 - bits)) >> (64 - bits) != n { return None } n }
                _ => n ^ i64::MIN,
            }
        }
        Form::Shapes { .. } => {
            let fields = &shapes(t)[0].fields;
            let mut parts = vec![];
            for (_, part) in fields {
                match read_at(from, *part) {
                    Some(w) => parts.push(w),
                    None => {
                        for (w, (_, t)) in parts.iter().zip(fields) { if ty(*t).counted { crate::rt::values::release(*w) } }
                        return None;
                    }
                }
            }
            let w = make(parts.len() as i64, t as i64, 0);
            for (i, part) in parts.into_iter().enumerate() { heap::set(w, i, part) }
            w
        }
        _ => return None,
    })
}

pub fn read(mut from: &[u8], t: usize) -> Option<i64> {
    let w = read_at(&mut from, t)?;
    if from.is_empty() { return Some(w) }
    if ty(t).counted { crate::rt::values::release(w) }
    None
}
