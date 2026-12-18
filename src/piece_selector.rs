//! Piece selection strategies for [`DefaultPieceStorage`](crate::default_piece_storage).
//!
//! Migrated from aria2 `PieceSelector.h` (interface) and
//! `RarestPieceSelector.h` / `RarestPieceSelector.cc`.
//!
//! The C++ test suite additionally uses a test-only
//! `InorderPieceSelector` (aria2-src/test/InorderPieceSelector.h); it is
//! defined in the migrated test files rather than in the library, matching
//! the C++ layout.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bitfield::bitfield as bf;
use crate::piece_stat_man::PieceStatMan;

/// Strategy for selecting the next piece to download.
///
/// Mirrors the C++ `PieceSelector` interface. `select` receives the
/// candidate bitfield (MSB-first, `nbits` bits) and returns the index of
/// the selected piece, or `None` when no piece could be selected.
pub trait PieceSelector {
    /// Selects a piece index from `bitfield` and returns it.
    fn select(&self, bitfield: &[u8], nbits: usize) -> Option<usize>;
}

/// Selects the rarest piece according to the piece statistics, breaking
/// ties by the order reported by the [`PieceStatMan`].
///
/// Mirrors the C++ `RarestPieceSelector`.
pub struct RarestPieceSelector {
    piece_stat_man: Rc<RefCell<PieceStatMan>>,
}

impl RarestPieceSelector {
    /// Creates a selector backed by the given piece statistics.
    ///
    /// Mirrors the C++ `RarestPieceSelector(const
    /// std::shared_ptr<PieceStatMan>&)` constructor.
    pub fn new(piece_stat_man: Rc<RefCell<PieceStatMan>>) -> Self {
        Self { piece_stat_man }
    }
}

impl PieceSelector for RarestPieceSelector {
    fn select(&self, bitfield: &[u8], nbits: usize) -> Option<usize> {
        let stat = self.piece_stat_man.borrow();
        let order = stat.get_order();
        let counts = stat.get_counts();
        let mut min = i32::MAX;
        let mut best_idx = nbits;
        for i in 0..nbits {
            let idx = order[i];
            if bf::test(bitfield, nbits, idx) && counts[idx] < min {
                min = counts[idx];
                best_idx = idx;
            }
        }
        if best_idx == nbits {
            None
        } else {
            Some(best_idx)
        }
    }
}