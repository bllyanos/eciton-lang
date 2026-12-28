//! Exact decimal numbers: whole numbers of any length, and where the point stands.

use crate::rt::heap::*;
use std::cmp::Ordering;

/// Nine digits of a number, the last ones first. Zero has none.
type Digits = Vec<u32>;
const BASE: u64 = 1_000_000_000;
/// How many digits a division that never ends is worked out to.
const ENOUGH: usize = 28;

static mut TYPE: usize = 0;

pub fn set_type(t: usize) {
    unsafe { TYPE = t }
}

#[derive(Clone, Debug)]
pub struct Decimal {
    minus: bool,
    digits: Digits,
    scale: usize, // digits after the point
}

fn trim(mut d: Digits) -> Digits {
    while d.last() == Some(&0) { d.pop(); }
    d
}

fn compare(a: &Digits, b: &Digits) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add(a: &Digits, b: &Digits) -> Digits {
    let mut carry = 0;
    let mut out: Digits = (0..a.len().max(b.len())).map(|i| {
        let n = *a.get(i).unwrap_or(&0) as u64 + *b.get(i).unwrap_or(&0) as u64 + carry;
        carry = n / BASE;
        (n % BASE) as u32
    }).collect();
    out.push(carry as u32);
    trim(out)
}

/// a - b, where a is not the smaller one.
fn sub(a: &Digits, b: &Digits) -> Digits {
    let mut borrow = 0;
    trim(a.iter().enumerate().map(|(i, x)| {
        let n = *x as i64 - *b.get(i).unwrap_or(&0) as i64 - borrow;
        borrow = (n < 0) as i64;
        (n + borrow * BASE as i64) as u32
    }).collect())
}

fn mul(a: &Digits, b: &Digits) -> Digits {
    let mut out = vec![0u32; a.len() + b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        if *x == 0 { continue } // nearly all of `ten_to`
        let mut carry = 0;
        for j in 0..b.len() + 1 {
            let n = out[i + j] as u64 + *x as u64 * *b.get(j).unwrap_or(&0) as u64 + carry;
            out[i + j] = (n % BASE) as u32;
            carry = n / BASE;
        }
    }
    trim(out)
}

fn times(a: &Digits, n: u32) -> Digits {
    mul(a, &trim(vec![n]))
}

/// The whole result and the rest. Works on nine digits at a time.
fn divide(a: &Digits, b: &Digits) -> (Digits, Digits) {
    let mut out = vec![0; a.len()];
    let mut rest = vec![];
    for i in (0..a.len()).rev() {
        rest.insert(0, a[i]);
        rest = trim(rest);
        let (mut low, mut high) = (0u64, BASE - 1);
        while low < high {
            let mid = (low + high).div_ceil(2);
            if compare(&times(b, mid as u32), &rest) == Ordering::Greater { high = mid - 1 } else { low = mid }
        }
        out[i] = low as u32;
        rest = sub(&rest, &times(b, low as u32));
    }
    (trim(out), rest)
}

fn ten_to(n: usize) -> Digits {
    let mut out = vec![0; n / 9];
    out.push(10u32.pow(n as u32 % 9));
    out
}

fn from_text(s: &str) -> Digits {
    trim(s.as_bytes().rchunks(9).map(|c| std::str::from_utf8(c).unwrap().parse().unwrap()).collect())
}

fn to_text(d: &Digits) -> String {
    let Some((last, rest)) = d.split_last() else { return "0".into() };
    let mut out = last.to_string();
    rest.iter().rev().for_each(|n| out.push_str(&format!("{n:09}")));
    out
}

impl Decimal {
    pub fn parse(s: &str) -> Option<Decimal> {
        let s = s.trim();
        let (minus, s) = match s.as_bytes().first()? { b'-' => (true, &s[1..]), b'+' => (false, &s[1..]), _ => (false, s) };
        let (whole, part) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
        let good = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !good(whole) || !part.is_none_or(good) { return None }
        let part = part.unwrap_or("");
        Some(Decimal { minus, digits: from_text(&format!("{whole}{part}")), scale: part.len() }.tidy())
    }

    fn tidy(mut self) -> Decimal {
        self.minus &= !self.digits.is_empty(); // there is no -0
        self
    }

    pub fn read(w: i64) -> Decimal {
        let n = word(w, 1);
        let digits = unsafe { std::slice::from_raw_parts(slot(w, 2) as *const u32, (n >> 1) as usize) }.to_vec();
        Decimal { minus: n & 1 == 1, digits, scale: word(w, 0) as usize }
    }

    pub fn bytes(w: i64) -> usize {
        16 + (word(w, 1) >> 1) as usize * 4
    }

    pub fn write(&self) -> i64 {
        let w = new(Kind::Decimal, unsafe { TYPE }, 0, 16 + self.digits.len() * 4);
        set(w, 0, self.scale as i64);
        set(w, 1, (self.digits.len() as i64) << 1 | self.minus as i64);
        unsafe { std::ptr::copy_nonoverlapping(self.digits.as_ptr(), slot(w, 2) as *mut u32, self.digits.len()) }
        w
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    fn scaled(&self, scale: usize) -> Digits {
        mul(&ten_to(scale - self.scale), &self.digits)
    }

    pub fn neg(&self) -> Decimal {
        Decimal { minus: !self.minus, ..self.clone() }.tidy()
    }

    pub fn abs(&self) -> Decimal {
        Decimal { minus: false, ..self.clone() }
    }

    pub fn add(&self, other: &Decimal) -> Decimal {
        let scale = self.scale.max(other.scale);
        let (a, b) = (self.scaled(scale), other.scaled(scale));
        let (minus, digits) = if self.minus == other.minus {
            (self.minus, add(&a, &b))
        } else if compare(&a, &b) == Ordering::Less {
            (other.minus, sub(&b, &a))
        } else {
            (self.minus, sub(&a, &b))
        };
        Decimal { minus, digits, scale }.tidy()
    }

    pub fn mul(&self, other: &Decimal) -> Decimal {
        Decimal { minus: self.minus != other.minus, digits: mul(&self.digits, &other.digits), scale: self.scale + other.scale }.tidy()
    }

    /// The other one is not zero.
    pub fn div(&self, other: &Decimal) -> Decimal {
        let scale = self.scale.max(other.scale);
        let (a, b) = (self.scaled(scale), other.scaled(scale));
        let digits = divide(&mul(&a, &ten_to(ENOUGH)), &b).0;
        Decimal { minus: self.minus != other.minus, digits, scale: ENOUGH }.trimmed().tidy()
    }

    /// With the sign of the left side.
    pub fn rem(&self, other: &Decimal) -> Decimal {
        let scale = self.scale.max(other.scale);
        Decimal { minus: self.minus, digits: divide(&self.scaled(scale), &other.scaled(scale)).1, scale }.tidy()
    }

    /// Without zeros at the end.
    pub fn trimmed(&self) -> Decimal {
        let mut s = to_text(&self.digits);
        let mut scale = self.scale;
        while scale > 0 && s.ends_with('0') && s.len() > 1 {
            s.pop();
            scale -= 1;
        }
        if self.is_zero() { scale = 0 }
        Decimal { minus: self.minus, digits: from_text(&s), scale }
    }

    /// The digits before the point. A division would look at all of them for every nine.
    fn above(&self) -> Digits {
        let mut out = self.digits.get(self.scale / 9..).unwrap_or_default().to_vec();
        let (by, mut rest) = (10u64.pow(self.scale as u32 % 9), 0);
        for d in out.iter_mut().rev() {
            let n = rest * BASE + *d as u64;
            (*d, rest) = ((n / by) as u32, n % by);
        }
        trim(out)
    }

    /// Drops everything after the point.
    pub fn whole(&self) -> Decimal {
        Decimal { minus: self.minus, digits: self.above(), scale: 0 }.tidy()
    }

    /// The nearest whole number. Halves go up.
    pub fn round(&self) -> Decimal {
        let up = self.add(&Decimal { minus: false, digits: vec![5], scale: 1 });
        let whole = up.whole();
        if up.minus && up.cmp(&whole) != Ordering::Equal {
            return whole.add(&Decimal { minus: true, digits: vec![1], scale: 0 });
        }
        whole
    }

    /// With so many digits after the point. Halves go up.
    pub fn round_to(&self, digits: usize) -> Decimal {
        if self.scale <= digits { return Decimal { minus: self.minus, digits: self.scaled(digits), scale: digits } }
        let moved = Decimal { scale: self.scale - digits, ..self.clone() };
        Decimal { scale: digits, ..moved.round() }
    }

    /// To a whole power that is not below zero. None if the result had more than `most` digits.
    pub fn pow(&self, mut times: u64, most: usize) -> Option<Decimal> {
        let fits = |d: &Decimal| d.digits.len() * 9 <= most + 9 && d.scale <= most;
        let mut out = Decimal { minus: false, digits: vec![1], scale: 0 };
        let mut square = self.clone();
        while times > 0 {
            if times & 1 == 1 {
                out = out.mul(&square);
                if !fits(&out) { return None }
            }
            times >>= 1;
            if times > 0 {
                // What is 0 or 1 never grows.
                if !fits(&square) { return None }
                square = square.mul(&square);
            }
        }
        Some(out)
    }

    pub fn show(&self) -> String {
        let mut s = to_text(&self.digits);
        if self.scale > 0 {
            if s.len() <= self.scale { s = "0".repeat(self.scale + 1 - s.len()) + &s }
            s.insert(s.len() - self.scale, '.');
        }
        if self.minus { s.insert(0, '-') }
        s
    }
}

impl Decimal {
    pub fn cmp(&self, other: &Decimal) -> Ordering {
        let scale = self.scale.max(other.scale);
        let order = compare(&self.scaled(scale), &other.scaled(scale));
        match (self.minus, other.minus) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (true, true) => order.reverse(),
            (false, false) => order,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn very_long_ones_take_no_longer_than_they_have_to() {
        let long = Decimal::parse(&format!("12.{}", "8000000".repeat(100_000))).unwrap();
        let begun = std::time::Instant::now();
        assert_eq!(long.round().show(), "13");
        assert_eq!(long.whole().show(), "12");
        assert_eq!(long.cmp(&Decimal::parse("12.9").unwrap()), Ordering::Less);
        assert!(begun.elapsed().as_secs() < 10);
    }

    #[test]
    fn rounds_and_raises() {
        let d = |s: &str| Decimal::parse(s).unwrap();
        for (n, digits, want) in [("1.005", 2, "1.01"), ("-1.005", 2, "-1.00"), ("-1.0051", 2, "-1.01"), ("7", 2, "7.00"), ("0.999", 0, "1"), ("-0.001", 2, "0.00"), ("123456789012.99999999999", 3, "123456789013.000")] {
            assert_eq!(d(n).round_to(digits).show(), want, "{n}");
        }
        assert_eq!(d("1.05").pow(3, 100).unwrap().show(), "1.157625");
        assert_eq!(d("-2").pow(0, 100).unwrap().show(), "1");
        assert_eq!(d("0").pow(u64::MAX, 100).unwrap().show(), "0");
        assert!(d("10").pow(u64::MAX, 100).is_none());
        assert!(d("0.1").pow(1 << 40, 100).is_none());
    }

    #[test]
    fn drops_what_is_after_the_point() {
        for (n, whole) in [("0", "0"), ("0.5", "0"), ("-0.5", "0"), ("7", "7"), ("123456789.123456789", "123456789"), ("9999999999.9999999999", "9999999999"), ("-1234567890123456789012.00000000001", "-1234567890123456789012"), ("1000000000.000000001", "1000000000"), ("0.0000000000000000001", "0")] {
            assert_eq!(Decimal::parse(n).unwrap().whole().show(), whole, "{n}");
        }
    }
}
