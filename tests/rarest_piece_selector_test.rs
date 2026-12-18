// Migrated from aria2 test/RarestPieceSelectorTest.cc
//
// The `RarestPieceSelector` already exists in aria2-rs (in
// `src/piece_selector.rs`, next to the `PieceSelector` trait), so this test
// drives that existing implementation.
//
// Note: the migrated `BitfieldMan` does not expose its raw bitfield bytes, so
// the candidate bitfield is built here with the same MSB-first `bitfield`
// helpers that `BitfieldMan` itself uses. The bit values are identical to
// `BitfieldMan(1_k, 10_k)` + `setBitRange(0, 2)`.

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bitfield::bitfield as bf;
use aria2_rs::piece_selector::{PieceSelector, RarestPieceSelector};
use aria2_rs::piece_stat_man::PieceStatMan;

/// Mirrors RarestPieceSelectorTest::testSelect.
///
/// Setup: PieceStatMan(10, false) wrapped by RarestPieceSelector; BitfieldMan
/// bf(1_k, 10_k) with setBitRange(0, 2) (bits 0..=2 available).
/// - after pieceStatMan.addPieceStats(0) (piece 0 seen once): select -> true
///   with index == 1 (piece 1 is available with count 0, the rarest, and
///   comes before piece 2 in the stat ordering)
/// - after pieceStatMan.addPieceStats(1): select -> true with index == 2
///   (piece 2 is now the only available piece with count 0)
#[test]
fn test_select() {
    let piece_stat_man = Rc::new(RefCell::new(PieceStatMan::new(10, false)));
    let selector = RarestPieceSelector::new(Rc::clone(&piece_stat_man));

    // BitfieldMan(1_k, 10_k) with setBitRange(0, 2).
    let nbits = 10;
    let mut bitfield = vec![0u8; (nbits + 7) / 8];
    for index in 0..=2 {
        bf::set_bit(&mut bitfield, index);
    }

    // Piece 0 has been seen once; pieces 1 and 2 are still at count 0.
    piece_stat_man.borrow_mut().add_piece_stats_index(0);
    assert_eq!(selector.select(&bitfield, nbits), Some(1));

    // Piece 1 has now been seen as well, so piece 2 is the only rarest one.
    piece_stat_man.borrow_mut().add_piece_stats_index(1);
    assert_eq!(selector.select(&bitfield, nbits), Some(2));
}
