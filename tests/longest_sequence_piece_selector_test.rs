// Migrated from aria2 test/LongestSequencePieceSelectorTest.cc
//
// Note: the migrated `BitfieldMan` does not expose its raw bitfield bytes, so
// the candidate bitfield is built here with the same MSB-first `bitfield`
// helpers that `BitfieldMan` itself uses. The bit values are identical to
// `BitfieldMan(1_k, 256_k)` with the bits listed below set.

use aria2_rs::bitfield::bitfield as bf;
use aria2_rs::longest_sequence_piece_selector::LongestSequencePieceSelector;
use aria2_rs::piece_selector::PieceSelector;

/// Mirrors LongestSequencePieceSelectorTest::testSelect.
///
/// Setup: BitfieldMan bf(1_k, 256_k) with bits set at indices
/// [1, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15, 100, 112, 113, 114].
/// - select(index, bf.getBitfield(), bf.countBlock()) -> true with
///   index == 15: the end of the longest consecutive available sequence
///   (10..=15, six pieces)
/// - after bf.clearAllBit(): select returns false (no available pieces)
/// - after bf.setBitRange(1, 4) (bits 1..=4): select -> true with index == 4
///   (works when there is just one range)
#[test]
fn test_select() {
    let indexes = [
        1usize, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15, 100, 112, 113, 114,
    ];
    let nbits = 256;
    let mut bitfield = vec![0u8; (nbits + 7) / 8];
    for &index in &indexes {
        bf::set_bit(&mut bitfield, index);
    }

    let selector = LongestSequencePieceSelector::new();

    assert_eq!(selector.select(&bitfield, nbits), Some(15));

    // bf.clearAllBit()
    for byte in bitfield.iter_mut() {
        *byte = 0;
    }
    assert_eq!(selector.select(&bitfield, nbits), None);

    // bf.setBitRange(1, 4): see it works in just one range.
    for index in 1..=4 {
        bf::set_bit(&mut bitfield, index);
    }
    assert_eq!(selector.select(&bitfield, nbits), Some(4));
}
