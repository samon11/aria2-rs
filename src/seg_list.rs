//! SegList module - manages a list of integer segments.
//!
//! Direct port of aria2 `SegList.h`.

/// A list of integer segments, supporting iteration, peek, and normalization.
///
/// Mirrors the C++ `SegList<T>`: segments are `[a, b)` half-open intervals.
/// The iteration position (`index` / `val`) advances via `next`, and
/// `normalize` sorts and merges overlapping or touching segments.
#[derive(Clone, Debug)]
pub struct SegList<T> {
    segments: Vec<(T, T)>,
    index: usize,
    val: T,
}

impl SegList<i32> {
    pub fn new_i32() -> Self {
        Self {
            segments: Vec::new(),
            index: 0,
            val: i32::MIN,
        }
    }

    /// Add segment `[a, b)`. If `a >= b`, do nothing.
    pub fn add_i32(&mut self, a: i32, b: i32) {
        if a < b {
            if self.segments.is_empty() {
                self.val = self.val.max(a);
            }
            self.segments.push((a, b));
        }
    }

    /// Returns true if next value is available. Otherwise returns false.
    pub fn has_next(&self) -> bool {
        self.index < self.segments.len() && self.val < self.segments[self.index].1
    }

    /// Returns next value and advances the current position. If this
    /// function is called when `has_next` returns false, returns 0.
    pub fn next_i32(&mut self) -> i32 {
        let len = self.segments.len();
        if self.index < len {
            let res = self.val;
            self.val += 1;
            if self.val == self.segments[self.index].1 {
                self.index += 1;
                if self.index < len {
                    self.val = self.segments[self.index].0;
                }
            }
            res
        } else {
            0
        }
    }

    /// Returns the next value without advancing the current position. If
    /// this function is called when `has_next` returns false, returns 0.
    pub fn peek(&self) -> i32 {
        if self.index < self.segments.len() {
            self.val
        } else {
            0
        }
    }

    pub fn clear(&mut self) {
        self.segments.clear();
        self.index = 0;
        self.val = i32::MIN;
    }

    /// Transforms the list of segments so that they are sorted in ascending
    /// order of starting value, and intersecting and touching segments are
    /// all merged into one. This function resets the current position.
    pub fn normalize_i32(&mut self) {
        if !self.segments.is_empty() {
            self.segments.sort();
            let mut s: Vec<(i32, i32)> = Vec::new();
            s.push(self.segments[0]);
            for i in 1..self.segments.len() {
                let x = self.segments[i];
                if x.0 <= s.last().unwrap().1 {
                    if s.last().unwrap().1 < x.1 {
                        s.last_mut().unwrap().1 = x.1;
                    }
                } else {
                    s.push(x);
                }
            }
            self.segments = s;
            self.index = 0;
            self.val = self.segments[0].0;
        }
    }

    pub fn len(&self) -> usize {
        self.segments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }
}