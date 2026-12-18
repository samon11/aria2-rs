//! Migrated from aria2 `IndexedList.h`.
//!
//! An ordered list keyed by `K` with O(1) lookup by key. It keeps a `Vec` of
//! `(key, value)` pairs in insertion order plus a `HashMap` from key to value
//! for duplicate detection and fast lookup. The C++ original stores raw
//! pointers (`ValuePtrType`); the Rust port stores owned, `Clone` values.

use std::collections::HashMap;
use std::hash::Hash;

/// How [`IndexedList::move_elem`] interprets its offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetMode {
    /// Move to absolute position `offset`.
    Set,
    /// Move `offset` positions relative to the current position.
    Cur,
    /// Move `offset` positions relative to the end of the list.
    End,
}

/// An index-maintained list.
#[derive(Debug, Clone)]
pub struct IndexedList<K, V>
where
    K: Hash + Eq + Clone,
    V: Clone,
{
    seq: Vec<(K, V)>,
    index: HashMap<K, V>,
}

impl<K, V> Default for IndexedList<K, V>
where
    K: Hash + Eq + Clone,
    V: Clone,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> IndexedList<K, V>
where
    K: Hash + Eq + Clone,
    V: Clone,
{
    /// Creates an empty list.
    pub fn new() -> Self {
        IndexedList {
            seq: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Appends `(key, value)` to the end. Fails (returns `false`) if `key`
    /// already exists.
    pub fn push_back(&mut self, key: K, value: V) -> bool {
        if self.index.contains_key(&key) {
            return false;
        }
        self.index.insert(key.clone(), value.clone());
        self.seq.push((key, value));
        true
    }

    /// Prepends `(key, value)` to the front. Fails if `key` already exists.
    pub fn push_front(&mut self, key: K, value: V) -> bool {
        if self.index.contains_key(&key) {
            return false;
        }
        self.index.insert(key.clone(), value.clone());
        self.seq.insert(0, (key, value));
        true
    }

    /// Inserts `(key, value)` at position `dest`. Returns `Some(position)` on
    /// success, or `None` if `dest` is out of range or `key` already exists.
    pub fn insert(&mut self, dest: usize, key: K, value: V) -> Option<usize> {
        if dest > self.seq.len() {
            return None;
        }
        if self.index.contains_key(&key) {
            return None;
        }
        self.index.insert(key.clone(), value.clone());
        self.seq.insert(dest, (key, value));
        Some(dest)
    }

    /// Inserts a run of values at position `dest`, deriving each key from
    /// `key_func`. Duplicate keys (including duplicates within the run) are
    /// skipped. Mirrors the C++ `insert(dest, keyFunc, first, last)`.
    pub fn insert_range<F>(&mut self, dest: usize, mut key_func: F, values: &[V])
    where
        F: FnMut(&V) -> K,
    {
        if dest > self.seq.len() {
            return;
        }
        let mut v: Vec<(K, V)> = Vec::new();
        for val in values {
            let key = key_func(val);
            if !self.index.contains_key(&key) {
                self.index.insert(key.clone(), val.clone());
                v.push((key, val.clone()));
            }
        }
        for (i, item) in v.into_iter().enumerate() {
            self.seq.insert(dest + i, item);
        }
    }

    /// Inserts `(key, value)` immediately before the element currently at
    /// position `dest`. Returns `Some(position)` on success.
    pub fn insert_before(&mut self, dest: usize, key: K, value: V) -> Option<usize> {
        self.insert(dest, key, value)
    }

    /// Removes `key`. Returns `true` if it was present.
    pub fn remove(&mut self, key: &K) -> bool {
        if !self.index.contains_key(key) {
            return false;
        }
        if let Some(pos) = self.seq.iter().position(|(k, _)| k == key) {
            self.seq.remove(pos);
        }
        self.index.remove(key);
        true
    }

    /// Erases the element at sequence position `pos`, returning the value that
    /// now occupies that position (or `None` if the list became empty).
    pub fn erase(&mut self, pos: usize) -> Option<V> {
        if pos >= self.seq.len() {
            return None;
        }
        let (key, _) = self.seq.remove(pos);
        self.index.remove(&key);
        self.seq.get(pos).map(|(_, v)| v.clone())
    }

    /// Removes the front element. Returns `false` if the list is empty.
    pub fn pop_front(&mut self) -> bool {
        if self.seq.is_empty() {
            return false;
        }
        let (key, _) = self.seq.remove(0);
        self.index.remove(&key);
        true
    }

    /// Moves the element with `key` to a new position per `how`/`offset`.
    /// Returns the new position, or `-1` if the key is not found.
    pub fn move_elem(&mut self, key: &K, offset: isize, how: OffsetMode) -> isize {
        if !self.index.contains_key(key) {
            return -1;
        }
        let xp = match self.seq.iter().position(|(k, _)| k == key) {
            Some(p) => p as isize,
            None => return -1,
        };
        let size = self.seq.len() as isize;
        let mut dest: isize;
        match how {
            OffsetMode::Cur => {
                if offset > 0 {
                    dest = std::cmp::min(xp + offset, size - 1);
                } else {
                    dest = std::cmp::max(xp + offset, 0);
                }
            }
            OffsetMode::End => {
                dest = std::cmp::min(size - 1 + offset, size - 1);
                dest = std::cmp::max(dest, 0);
            }
            OffsetMode::Set => {
                dest = std::cmp::min(offset, size - 1);
                dest = std::cmp::max(dest, 0);
            }
        }
        let dest = dest as usize;
        let xp = xp as usize;
        if xp < dest {
            self.seq[xp..dest + 1].rotate_left(1);
        } else if dest < xp {
            self.seq[dest..xp + 1].rotate_right(1);
        }
        dest as isize
    }

    /// Removes every element for which `pred` returns `true`.
    pub fn remove_if<F>(&mut self, mut pred: F)
    where
        F: FnMut(&V) -> bool,
    {
        let mut store = 0usize;
        let mut i = 0usize;
        while i < self.seq.len() {
            if pred(&self.seq[i].1) {
                let (key, _) = self.seq[i].clone();
                self.index.remove(&key);
            } else {
                if store != i {
                    let item = self.seq[i].clone();
                    self.seq[store] = item;
                }
                store += 1;
            }
            i += 1;
        }
        self.seq.truncate(store);
    }

    /// Returns the value associated with `key`, if present.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.index.get(key)
    }

    /// Returns the value at sequence position `n` (C++ `operator[]`).
    pub fn get_at(&self, n: usize) -> Option<&V> {
        self.seq.get(n).map(|(_, v)| v)
    }

    /// Number of elements.
    pub fn size(&self) -> usize {
        self.index.len()
    }

    /// True if empty.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Iterates over the values in sequence order.
    pub fn iter(&self) -> impl Iterator<Item = &V> {
        self.seq.iter().map(|(_, v)| v)
    }

    /// Iterates over the `(key, value)` pairs in sequence order.
    pub fn iter_pairs(&self) -> impl Iterator<Item = &(K, V)> {
        self.seq.iter()
    }

    /// Removes all elements.
    pub fn clear(&mut self) {
        self.seq.clear();
        self.index.clear();
    }
}