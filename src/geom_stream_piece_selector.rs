//! Migrated from aria2 `GeomStreamPieceSelector.h` /
//! `GeomStreamPieceSelector.cc`.
//!
//! Selects the next piece using a geometric progression of window sizes,
//! which favors early pieces (the beginning of a stream) while still covering
//! the whole file.

use std::cell::RefCell;

use crate::bitfield_man::BitfieldMan;
use crate::stream_piece_selector::StreamPieceSelector;

/// Geometric stream piece selector.
///
/// Mirrors the C++ `GeomStreamPieceSelector`. The C++ class holds a raw
/// `BitfieldMan*` that is mutated from the outside (the download engine marks
/// pieces as used while the selector keeps running); this port models that
/// shared, externally-owned state with a `&RefCell<BitfieldMan>`.
pub struct GeomStreamPieceSelector<'a> {
    bitfield_man: &'a RefCell<BitfieldMan>,
    base: f64,
    /// Index of the first piece that was missing when the bitfield was
    /// initialized (C++ `offsetIndex_`).
    offset_index: usize,
}

impl<'a> GeomStreamPieceSelector<'a> {
    /// Creates a selector for `bitfield_man` growing its window by `base` on
    /// every step (C++ `GeomStreamPieceSelector(BitfieldMan*, double)`).
    pub fn new(bitfield_man: &'a RefCell<BitfieldMan>, base: f64) -> Self {
        Self {
            bitfield_man,
            base,
            offset_index: 0,
        }
    }

    /// The growth base handed to
    /// [`BitfieldMan::get_geom_missing_unused_index`].
    ///
    /// The migrated bitfield manager takes the base as an integer while the
    /// C++ signature uses a `double`; rounding up keeps the geometric window
    /// strictly growing, which a base of 1 (or less) would not.
    fn geom_base(&self) -> i32 {
        if self.base > 1.0 {
            self.base.ceil() as i32
        } else {
            2
        }
    }
}

impl<'a> StreamPieceSelector for GeomStreamPieceSelector<'a> {
    fn select(
        &mut self,
        min_split_size: usize,
        ignore_bitfield: &[u8],
        _length: usize,
    ) -> Option<usize> {
        let bitfield_man = self.bitfield_man.borrow();
        bitfield_man.get_geom_missing_unused_index(
            min_split_size,
            ignore_bitfield,
            self.geom_base(),
            self.offset_index,
        )
    }

    fn on_bitfield_init(&mut self) {
        if let Some(index) = self.bitfield_man.borrow().get_first_missing_index() {
            self.offset_index = index;
        }
    }
}
