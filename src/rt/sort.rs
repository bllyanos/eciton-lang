//! Sorting that others need not wait for: a long list is sorted in small parts, which are then merged, with a turn
//! for everybody else in between.

use std::cmp::Ordering;

/// So many items take well below a millisecond.
pub const PART: usize = 2048;

/// A list on its way. It can stop for a turn at any part, and never come back, so it must not stand on a stack.
pub struct Sorting<T> {
    all: Vec<T>,
    other: Vec<T>, // where the merged ones go
    ends: Vec<usize>, // of the parts that are in order
}

impl<T: Copy> Sorting<T> {
    pub fn new(all: Vec<T>) -> Sorting<T> { Sorting { all, other: vec![], ends: vec![] } }

    /// Equal items stay in their order.
    pub fn run(&mut self, order: impl Fn(&T, &T) -> Ordering, mut turn: impl FnMut()) {
        for start in (0..self.all.len()).step_by(PART) {
            let end = (start + PART).min(self.all.len());
            self.all[start..end].sort_by(&order);
            // What was in order before is only one part, however long it is.
            if start > 0 && order(&self.all[start - 1], &self.all[start]).is_le() { self.ends.pop(); }
            self.ends.push(end);
            if end < self.all.len() { turn() }
        }
        while self.ends.len() > 1 {
            self.other.clear();
            self.other.reserve_exact(self.all.len());
            for i in (0..self.ends.len()).step_by(2) {
                let start = self.other.len();
                let middle = self.ends[i];
                self.merge(start, middle, self.ends.get(i + 1).copied().unwrap_or(middle), &order, &mut turn);
            }
            std::mem::swap(&mut self.all, &mut self.other);
            self.ends = self.ends.chunks(2).map(|two| two[two.len() - 1]).collect();
        }
    }

    fn merge(&mut self, start: usize, middle: usize, end: usize, order: &impl Fn(&T, &T) -> Ordering, turn: &mut impl FnMut()) {
        let (mut a, mut b) = (start, middle);
        while a < middle && b < end {
            // So many steps cannot reach the end of either.
            for _ in 0..PART.min(middle - a).min(end - b) {
                let (x, y) = (self.all[a], self.all[b]);
                let is_second = order(&y, &x).is_lt();
                self.other.push(if is_second { y } else { x });
                a += !is_second as usize;
                b += is_second as usize;
            }
            turn();
        }
        self.other.extend(&self.all[a..middle]);
        self.other.extend(&self.all[b..end]);
    }

    pub fn done(self) -> Vec<T> { self.all }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_like_the_plain_way() {
        let mut n = 1u64;
        let mut next = move |most: u64| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n % most
        };
        for size in [0, 1, 2, PART - 1, PART, PART + 1, 3 * PART, 10 * PART + 7, 50_000] {
            for kinds in [2, 1000, u64::MAX] {
                let mixed: Vec<(u64, usize)> = (0..size).map(|i| (next(kinds), i)).collect();
                let rising = (0..size).map(|i| (i as u64, i)).collect();
                let falling = (0..size).map(|i| ((size - i) as u64, i)).collect();
                for all in [mixed, rising, falling] {
                    let mut want = all.clone();
                    want.sort_by_key(|x| x.0);
                    let (mut sorting, mut turns) = (Sorting::new(all), 0);
                    sorting.run(|a, b| a.0.cmp(&b.0), || turns += 1);
                    assert!(sorting.done() == want && turns + 1 >= size / PART, "{size} of {kinds}");
                }
            }
        }
    }
}
