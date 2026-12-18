//! Migrated from aria2 `PriorityPieceSelector.h` /
//! `PriorityPieceSelector.cc`.
//!
//! Offers a fixed list of prioritized pieces first, and delegates to a
//! wrapped [`PieceSelector`] once none of them is available any more.

use std::rc::Rc;

use crate::bitfield::bitfield as bf;
use crate::piece_selector::PieceSelector;

/// Selects prioritized pieces before falling back to `selector`.
///
/// Mirrors the C++ `PriorityPieceSelector`.
pub struct PriorityPieceSelector {
    prioritized_pieces: Vec<usize>,
    selector: Rc<dyn PieceSelector>,
}

impl PriorityPieceSelector {
    /// Creates a selector that delegates to `selector`.
    ///
    /// Mirrors the C++ `PriorityPieceSelector(const
    /// std::shared_ptr<PieceSelector>&)` constructor.
    pub fn new(selector: Rc<dyn PieceSelector>) -> Self {
        Self {
            prioritized_pieces: Vec::new(),
            selector,
        }
    }

    /// Replaces the prioritized pieces with `pieces`, in the given order.
    ///
    /// Mirrors the C++ `setPriorityPiece(InputIterator, InputIterator)`
    /// template.
    pub fn set_priority_piece(&mut self, pieces: &[usize]) {
        self.prioritized_pieces = pieces.to_vec();
    }
}

impl PieceSelector for PriorityPieceSelector {
    fn select(&self, bitfield: &[u8], nbits: usize) -> Option<usize> {
        for &piece in &self.prioritized_pieces {
            if piece < nbits && bf::test(bitfield, nbits, piece) {
                return Some(piece);
            }
        }
        self.selector.select(bitfield, nbits)
    }
}
