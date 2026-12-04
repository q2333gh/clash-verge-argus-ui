//! Fixed-capacity ring (circular) buffer: overwrite oldest on overflow.
//!
//! Memory stays `O(capacity)` after the first fill — no unbounded `Vec` growth
//! and no `drain(0..)` front-shift copies on every push when full.

use std::fmt;
use std::iter::FromIterator;

/// Fixed-capacity FIFO. When full, [`push`](Self::push) overwrites the oldest element.
#[derive(Clone)]
pub struct RingBuffer<T> {
    buf: Vec<T>,
    /// Index of the oldest element (meaningful when `len > 0`).
    start: usize,
    len: usize,
    cap: usize,
}

impl<T> RingBuffer<T> {
    /// Create an empty ring with a hard capacity. `cap == 0` rejects all pushes.
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
            start: 0,
            len: 0,
            cap,
        }
    }

    pub fn capacity(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.cap > 0 && self.len == self.cap
    }

    pub fn clear(&mut self) {
        self.buf.clear();
        self.start = 0;
        self.len = 0;
    }

    /// Logical index `0` = oldest, `len-1` = newest.
    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len || self.cap == 0 {
            return None;
        }
        Some(&self.buf[self.physical(index)])
    }

    /// Push newest. If full, overwrite oldest and advance the start cursor.
    /// Returns `true` when an older element was overwritten.
    pub fn push(&mut self, item: T) -> bool {
        if self.cap == 0 {
            return false;
        }
        if self.len < self.cap {
            // Still filling: physical layout stays contiguous from 0.
            debug_assert_eq!(self.start, 0);
            self.buf.push(item);
            self.len += 1;
            false
        } else {
            let slot = self.start;
            self.buf[slot] = item;
            self.start = (self.start + 1) % self.cap;
            true
        }
    }

    pub fn iter(&self) -> RingIter<'_, T> {
        RingIter {
            ring: self,
            index: 0,
        }
    }

    /// Collect a contiguous window `[from, to)` (logical indices) into a new `Vec`.
    pub fn window_vec(&self, from: usize, to: usize) -> Vec<T>
    where
        T: Clone,
    {
        let to = to.min(self.len);
        let from = from.min(to);
        self.iter().skip(from).take(to - from).cloned().collect()
    }

    /// Replace contents from an iterator, keeping at most `cap` newest items.
    pub fn replace_from_iter<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = T>,
    {
        self.clear();
        for item in iter {
            self.push(item);
        }
    }

    fn physical(&self, logical: usize) -> usize {
        if self.len < self.cap {
            logical
        } else {
            (self.start + logical) % self.cap
        }
    }
}

impl<T> Default for RingBuffer<T> {
    fn default() -> Self {
        Self::with_capacity(0)
    }
}

impl<T: PartialEq> PartialEq for RingBuffer<T> {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for RingBuffer<T> {}

impl<T: fmt::Debug> fmt::Debug for RingBuffer<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T> FromIterator<T> for RingBuffer<T> {
    /// Builds with capacity = iterator length (all retained). Prefer
    /// [`with_capacity`](Self::with_capacity) + [`replace_from_iter`](Self::replace_from_iter)
    /// when a hard CAP is required.
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let items: Vec<T> = iter.into_iter().collect();
        let cap = items.len();
        let mut ring = Self::with_capacity(cap);
        for item in items {
            ring.push(item);
        }
        ring
    }
}

pub struct RingIter<'a, T> {
    ring: &'a RingBuffer<T>,
    index: usize,
}

impl<'a, T> Iterator for RingIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.ring.get(self.index)?;
        self.index += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.ring.len.saturating_sub(self.index);
        (left, Some(left))
    }
}

impl<T> ExactSizeIterator for RingIter<'_, T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_then_overwrites_oldest() {
        let mut r = RingBuffer::with_capacity(3);
        assert!(!r.push(1));
        assert!(!r.push(2));
        assert!(!r.push(3));
        assert!(r.is_full());
        assert!(r.push(4));
        assert!(r.push(5));
        assert_eq!(r.len(), 3);
        assert_eq!(r.iter().copied().collect::<Vec<_>>(), vec![3, 4, 5]);
    }

    #[test]
    fn capacity_zero_drops_pushes() {
        let mut r = RingBuffer::with_capacity(0);
        assert!(!r.push(1));
        assert!(r.is_empty());
    }

    #[test]
    fn clear_keeps_capacity_slot() {
        let mut r = RingBuffer::with_capacity(4);
        for i in 0..6 {
            r.push(i);
        }
        assert_eq!(r.capacity(), 4);
        r.clear();
        assert!(r.is_empty());
        assert_eq!(r.capacity(), 4);
        r.push(9);
        assert_eq!(r.get(0), Some(&9));
    }

    #[test]
    fn window_vec_and_eq() {
        let mut a = RingBuffer::with_capacity(5);
        for i in 0..5 {
            a.push(i);
        }
        a.push(5);
        a.push(6);
        assert_eq!(a.window_vec(1, 4), vec![3, 4, 5]);
        let mut b = RingBuffer::with_capacity(5);
        b.replace_from_iter([2, 3, 4, 5, 6]);
        assert_eq!(a, b);
    }

    #[test]
    fn many_overwrites_stay_bounded() {
        const CAP: usize = 8;
        let mut r = RingBuffer::with_capacity(CAP);
        for i in 0..10_000u64 {
            r.push(i);
            assert!(r.len() <= CAP);
            assert!(r.buf.len() <= CAP);
            assert!(r.buf.capacity() <= CAP * 2); // Vec growth slack only while filling
        }
        assert_eq!(r.len(), CAP);
        let first = *r.get(0).unwrap();
        let last = *r.get(CAP - 1).unwrap();
        assert_eq!(first, 10_000 - CAP as u64);
        assert_eq!(last, 9_999);
    }
}
