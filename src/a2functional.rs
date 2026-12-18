//! Migrated from aria2 `a2functional.h`.
//!
//! Generic functional utilities: string joining, comparators, and literals.

use std::cmp::Ordering;

/// Joins a slice of string-like items with the given delimiter.
///
/// Mirrors the C++ `strjoin(first, last, delim)`.
pub fn strjoin<T: AsRef<str>>(items: &[T], delim: &str) -> String {
    let mut result = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            result.push_str(delim);
        }
        result.push_str(item.as_ref());
    }
    result
}

/// Trait for objects that record a last-access timestamp.
pub trait LastAccessTime {
    /// Returns the last access time.
    fn get_last_access_time(&self) -> i64;
}

/// Comparator that orders items by ascending last-access time.
///
/// Mirrors the C++ `LeastRecentAccess<T>` functor.
pub struct LeastRecentAccess;

impl LeastRecentAccess {
    /// Compares two items by their last-access time (ascending).
    pub fn compare<T: LastAccessTime>(a: &T, b: &T) -> Ordering {
        a.get_last_access_time().cmp(&b.get_last_access_time())
    }
}