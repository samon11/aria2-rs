// Migrated from aria2 test/PriorityPieceSelectorTest.cc
//
// Note: the migrated `BitfieldMan` does not expose its raw bitfield bytes, so
// the candidate bitfield is built here with the same MSB-first `bitfield`
// helpers that `BitfieldMan` itself uses. The bit values are identical to
// `BitfieldMan(1_k, 1_k * 256)` with bits 1 and 200 set.

use std::rc::Rc;

use aria2_rs::bitfield::bitfield as bf;
use aria2_rs::piece_selector::PieceSelector;
use aria2_rs::priority_piece_selector::PriorityPieceSelector;

/// Port of aria2 test/MockPieceSelector.h: a selector that never offers a
/// piece, so that only the prioritized pieces can be selected.
struct MockPieceSelector;

impl PieceSelector for MockPieceSelector {
    fn select(&self, _bitfield: &[u8], _nbits: usize) -> Option<usize> {
        None
    }
}

/// Mirrors PriorityPieceSelectorTest::testSelect.
///
/// Setup: pieceLength = 1_k; BitfieldMan bf(1_k, 1_k * 256) with bits set at
/// indices [1, 200]. A PriorityPieceSelector wrapping a MockPieceSelector,
/// with setPriorityPiece([1, 200]).
/// - select(index, bf.getBitfield(), bf.countBlock()) -> true with
///   index == 1 (first priority piece, available)
/// - after bf.unsetBit(1): select -> true with index == 200 (next priority
///   piece still available)
/// - after bf.unsetBit(200): select -> false (no priority pieces left to
///   offer)
#[test]
fn test_select() {
    let nbits = 256;
    let mut bitfield = vec![0u8; (nbits + 7) / 8];
    bf::set_bit(&mut bitfield, 1);
    bf::set_bit(&mut bitfield, 200);

    let mut selector = PriorityPieceSelector::new(Rc::new(MockPieceSelector));
    selector.set_priority_piece(&[1, 200]);

    assert_eq!(selector.select(&bitfield, nbits), Some(1));

    bf::clear_bit(&mut bitfield, 1);
    assert_eq!(selector.select(&bitfield, nbits), Some(200));

    bf::clear_bit(&mut bitfield, 200);
    assert_eq!(selector.select(&bitfield, nbits), None);
}
