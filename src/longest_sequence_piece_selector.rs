//! Migrated from aria2 `LongestSequencePieceSelector.h` /
//! `LongestSequencePieceSelector.cc`.
//!
//! Picks the last index of the longest continuous run of set bits in the
//! candidate bitfield.

use crate::bitfield::bitfield as bf;
use crate::piece_selector::PieceSelector;

/// Returns the first set bit index at or after `from`, or `nbits` when no bit
/// is set in `[from, nbits)`.
///
/// Port of the anonymous-namespace `getStartIndex` in C++
/// `LongestSequencePieceSelector.cc`.
fn get_start_index(from: usize, bitfield: &[u8], nbits: usize) -> usize {
    let mut from = from;
    while from < nbits && !bf::test(bitfield, nbits, from) {
        from += 1;
    }
    from
}

/// Returns the first index at or after `from` whose bit is *not* set, i.e. the
/// end (exclusive) of the run of set bits starting at `from`.
///
/// Port of the anonymous-namespace `getEndIndex` in C++
/// `LongestSequencePieceSelector.cc`.
fn get_end_index(from: usize, bitfield: &[u8], nbits: usize) -> usize {
    let mut from = from;
    while from < nbits && bf::test(bitfield, nbits, from) {
        from += 1;
    }
    from
}

/// Selects the last piece of the longest continuous available sequence.
///
/// For example, if the set bits are `{1, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15,
/// 100, 112, 113, 114}`, the longest sequence is `{10..=15}` and this selector
/// returns `15`.
pub struct LongestSequencePieceSelector;

impl LongestSequencePieceSelector {
    /// Creates a selector. Mirrors the C++ default constructor.
    pub fn new() -> Self {
        Self
    }
}

impl Default for LongestSequencePieceSelector {
    fn default() -> Self {
        Self::new()
    }
}

impl PieceSelector for LongestSequencePieceSelector {
    fn select(&self, bitfield: &[u8], nbits: usize) -> Option<usize> {
        let mut mstart_index = 0usize;
        let mut mend_index = 0usize;
        let mut next_index = 0usize;
        while next_index < nbits {
            let start_index = get_start_index(next_index, bitfield, nbits);
            if start_index == nbits {
                break;
            }
            let end_index = get_end_index(start_index, bitfield, nbits);
            if mend_index - mstart_index < end_index - start_index {
                mstart_index = start_index;
                mend_index = end_index;
            }
            next_index = end_index;
        }
        if mend_index - mstart_index > 0 {
            Some(mend_index - 1)
        } else {
            None
        }
    }
}
