//! Migrated from aria2 `array_fun.h`.
//!
//! Array utilities: expression-template-like operations, compile-time size
//! queries, and a fixed-size array wrapper.

use std::ops::{BitAnd, Index, IndexMut, Not};

/// Returns the number of elements in a fixed-size array.
///
/// Mirrors the C++ `arraySize(T (&)[N])`.
pub const fn array_size<T, const N: usize>(_data: &[T; N]) -> usize {
    N
}

/// A fixed-size array wrapper that supports indexing and copying.
///
/// Mirrors the C++ `array_wrapper<T, N>`.
pub struct ArrayWrapper<T, const N: usize> {
    data: [T; N],
}

impl<T: Clone + Default + Copy, const N: usize> ArrayWrapper<T, N> {
    /// Creates a new wrapper with default-initialized elements.
    pub fn new() -> Self {
        Self {
            data: [T::default(); N],
        }
    }

    /// Returns the number of elements.
    pub fn size(&self) -> usize {
        N
    }
}

impl<T: Clone, const N: usize> Clone for ArrayWrapper<T, N> {
    fn clone(&self) -> Self {
        Self {
            data: self.data.clone(),
        }
    }
}

impl<T, const N: usize> Index<usize> for ArrayWrapper<T, N> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        &self.data[index]
    }
}

impl<T, const N: usize> IndexMut<usize> for ArrayWrapper<T, N> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.data[index]
    }
}

// ---------------------------------------------------------------------------
// Expression-template-like array operations
// ---------------------------------------------------------------------------

/// A view over a slice of data for expression-template operations.
pub struct ArrayView<'a, T> {
    data: &'a [T],
}

/// Creates an `ArrayView` from a slice.
pub fn array_view<'a, T>(data: &'a [T]) -> ArrayView<'a, T> {
    ArrayView { data }
}

/// Result of a bitwise-negation expression over an array.
pub struct NegateExpr<T> {
    data: Vec<T>,
}

impl<T> Index<usize> for NegateExpr<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        &self.data[index]
    }
}

/// Result of a bitwise-AND expression over two arrays.
pub struct AndExpr<T> {
    data: Vec<T>,
}

impl<T> Index<usize> for AndExpr<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        &self.data[index]
    }
}

impl<T: Not<Output = T> + Copy> Not for ArrayView<'_, T> {
    type Output = NegateExpr<T>;

    fn not(self) -> Self::Output {
        let data: Vec<T> = self.data.iter().map(|&x| !x).collect();
        NegateExpr { data }
    }
}

impl<'a, T: BitAnd<Output = T> + Copy> BitAnd for ArrayView<'a, T> {
    type Output = AndExpr<T>;

    fn bitand(self, rhs: Self) -> Self::Output {
        let data: Vec<T> = self
            .data
            .iter()
            .zip(rhs.data.iter())
            .map(|(&a, &b)| a & b)
            .collect();
        AndExpr { data }
    }
}

/// Convenience function: bitwise AND of two arrays.
pub fn array_and<T: BitAnd<Output = T> + Copy>(a: &[T], b: &[T]) -> Vec<T> {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| x & y)
        .collect()
}

/// Convenience function: bitwise negation of an array.
pub fn array_negate<T: Not<Output = T> + Copy>(data: &[T]) -> Vec<T> {
    data.iter().map(|&x| !x).collect()
}