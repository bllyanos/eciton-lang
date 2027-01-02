//! How a compiled program is written into a file, and read again. Numbers take as many bytes as they need. Text and
//! bytes stand in a pool, each only once, and whoever reads them gets the place in there and no copy.

use std::borrow::Cow;
use std::collections::HashMap;

/// Everything that is read stays as long as the program.
pub type Data = &'static [u8];

#[derive(Default)]
pub struct Pool {
    pub data: Vec<u8>,
    known: HashMap<Vec<u8>, usize>,
}

impl Pool {
    fn place(&mut self, part: &[u8]) -> usize {
        if let Some(at) = self.known.get(part) { return *at }
        let at = self.data.len();
        self.data.extend(part);
        self.known.insert(part.into(), at);
        at
    }
}

pub struct Writer<'a> {
    pub out: Vec<u8>,
    pub pool: &'a mut Pool,
}

impl Writer<'_> {
    fn number(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.out.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.out.push(n as u8);
    }
}

/// It trusts what it reads, as `eciton build` wrote it. Something else ends in a crash, and never in a wild pointer.
pub struct Reader {
    pub rest: Data,
    pub pool: Data,
}

impl Reader {
    fn number(&mut self) -> u64 {
        let (mut n, mut shift) = (0, 0);
        loop {
            let (first, rest) = self.rest.split_first().expect("more of the program");
            self.rest = rest;
            n |= ((first & 0x7f) as u64) << shift;
            if first & 0x80 == 0 { return n }
            shift += 7;
        }
    }
}

pub trait Pack: Sized {
    fn put(&self, w: &mut Writer);
    fn get(r: &mut Reader) -> Self;
}

macro_rules! numbers {
    ($($t:ty)*) => { $(impl Pack for $t {
        fn put(&self, w: &mut Writer) { w.number(*self as u64) }
        fn get(r: &mut Reader) -> Self { r.number() as $t }
    })* }
}
numbers!(u32 u64 usize);

impl Pack for i64 {
    // The sign goes to the end, so small ones stay short.
    fn put(&self, w: &mut Writer) { w.number(((self << 1) ^ (self >> 63)) as u64) }
    fn get(r: &mut Reader) -> Self { let n = r.number(); (n >> 1) as i64 ^ -((n & 1) as i64) }
}

impl Pack for bool {
    fn put(&self, w: &mut Writer) { w.number(*self as u64) }
    fn get(r: &mut Reader) -> Self { r.number() != 0 }
}

impl Pack for Data {
    fn put(&self, w: &mut Writer) { Cow::Borrowed(*self).put(w) }
    fn get(r: &mut Reader) -> Self {
        let (at, length) = (usize::get(r), usize::get(r));
        &r.pool[at..][..length]
    }
}

impl Pack for Cow<'static, [u8]> {
    fn put(&self, w: &mut Writer) {
        let at = w.pool.place(self);
        at.put(w);
        self.len().put(w);
    }
    fn get(r: &mut Reader) -> Self { Cow::Borrowed(Data::get(r)) }
}

impl Pack for &'static str {
    fn put(&self, w: &mut Writer) { self.as_bytes().put(w) }
    fn get(r: &mut Reader) -> Self { std::str::from_utf8(Data::get(r)).expect("text") }
}

impl Pack for String {
    fn put(&self, w: &mut Writer) {
        let at = w.pool.place(self.as_bytes());
        at.put(w);
        self.len().put(w);
    }
    fn get(r: &mut Reader) -> Self { <&str>::get(r).into() }
}

impl<T: Pack> Pack for Option<T> {
    fn put(&self, w: &mut Writer) {
        self.is_some().put(w);
        if let Some(x) = self { x.put(w) }
    }
    fn get(r: &mut Reader) -> Self { bool::get(r).then(|| T::get(r)) }
}

impl<T: Pack> Pack for Vec<T> {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        for x in self { x.put(w) }
    }
    fn get(r: &mut Reader) -> Self { (0..usize::get(r)).map(|_| T::get(r)).collect() }
}

impl<T: Pack> Pack for Box<[T]> {
    fn put(&self, w: &mut Writer) {
        self.len().put(w);
        for x in self { x.put(w) }
    }
    fn get(r: &mut Reader) -> Self { Vec::get(r).into() }
}

impl<T: Pack, const N: usize> Pack for [T; N] {
    fn put(&self, w: &mut Writer) { for x in self { x.put(w) } }
    fn get(r: &mut Reader) -> Self { std::array::from_fn(|_| T::get(r)) }
}

impl<A: Pack, B: Pack> Pack for (A, B) {
    fn put(&self, w: &mut Writer) { self.0.put(w); self.1.put(w) }
    fn get(r: &mut Reader) -> Self { (A::get(r), B::get(r)) }
}

impl<A: Pack, B: Pack, C: Pack> Pack for (A, B, C) {
    fn put(&self, w: &mut Writer) { self.0.put(w); self.1.put(w); self.2.put(w) }
    fn get(r: &mut Reader) -> Self { (A::get(r), B::get(r), C::get(r)) }
}

/// `packs! { struct Shape { name, fields } }`: all fields in this order. An enum gives each of its shapes a number.
#[macro_export]
macro_rules! packs {
    () => {};
    (struct $t:path { $($f:ident),* $(,)? } $($rest:tt)*) => {
        impl $crate::pack::Pack for $t {
            fn put(&self, w: &mut $crate::pack::Writer) { $(self.$f.put(w);)* }
            fn get(r: &mut $crate::pack::Reader) -> Self { $(let $f = $crate::pack::Pack::get(r);)* Self { $($f),* } }
        }
        $crate::packs! { $($rest)* }
    };
    (enum $t:path { $($n:literal $v:ident $(($($p:ident),*))? $({$($f:ident),*})?),* $(,)? } $($rest:tt)*) => {
        impl $crate::pack::Pack for $t {
            fn put(&self, w: &mut $crate::pack::Writer) {
                match self { $(Self::$v $(($($p),*))? $({$($f),*})? => { ($n as u32).put(w); $($($p.put(w);)*)? $($($f.put(w);)*)? })* }
            }
            fn get(r: &mut $crate::pack::Reader) -> Self {
                match u32::get(r) {
                    $($n => { $($(let $p = $crate::pack::Pack::get(r);)*)? $($(let $f = $crate::pack::Pack::get(r);)*)? Self::$v $(($($p),*))? $({$($f),*})? })*
                    n => panic!("a program has no {} {n}", stringify!($t)),
                }
            }
        }
        $crate::packs! { $($rest)* }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_as_it_was() {
        type All = (Vec<i64>, (Option<String>, &'static str, usize), [Data; 2]);
        let all: All = (vec![0, -1, 1, 63, -64, 64, i64::MAX, i64::MIN], (Some("größer".into()), "", usize::MAX), [b"same", b"same"]);
        let mut pool = Pool::default();
        let mut w = Writer { out: vec![], pool: &mut pool };
        all.put(&mut w);
        None::<u32>.put(&mut w);
        let rest = w.out.leak();
        assert_eq!(pool.data, "größersame".as_bytes());
        let mut r = Reader { rest, pool: pool.data.leak() };
        assert!(All::get(&mut r) == all);
        assert_eq!((Option::<u32>::get(&mut r), r.rest.len()), (None, 0));
    }
}
