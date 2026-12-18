// Migrated from aria2 test/GeomStreamPieceSelectorTest.cc

use std::cell::RefCell;

use aria2_rs::bitfield_man::BitfieldMan;
use aria2_rs::geom_stream_piece_selector::GeomStreamPieceSelector;
use aria2_rs::stream_piece_selector::StreamPieceSelector;

/// Mirrors GeomStreamPieceSelectorTest::testOnBitfieldInit.
///
/// Setup: BitfieldMan bf(1_k, 20_k) (20 pieces) with setBitRange(0, 10)
/// (bits 0..=10 marked), then GeomStreamPieceSelector sel(&bf, 2) followed
/// by sel.onBitfieldInit(). With a zeroed 3-byte igbf buffer, the streaming
/// select() call (select(index, 20_k, igbf, sizeof(igbf))) must return
/// pieces in a geometric-stream order, advancing as pieces are marked via
/// bf.setUseBit:
/// - initially -> index == 11
/// - after setUseBit(11) -> index == 12
/// - after setUseBit(12) -> index == 13
/// - after setUseBit(13) -> index == 15 (piece 14 is skipped)
#[test]
fn test_on_bitfield_init() {
    const MIN_SPLIT_SIZE: usize = 20 * 1024;

    let bitfield_man = RefCell::new(BitfieldMan::new(1024, 20 * 1024));
    bitfield_man.borrow_mut().set_bit_range(0, 10);

    let mut sel = GeomStreamPieceSelector::new(&bitfield_man, 2.0);
    sel.on_bitfield_init();

    // The C++ test zeroes a 3-byte "ignore bitfield"; 20 pieces need exactly
    // 3 bytes, so the buffer is entirely unused.
    let igbf = [0u8; 3];

    // 11111|11111|00000|00000
    assert_eq!(sel.select(MIN_SPLIT_SIZE, &igbf, igbf.len()), Some(11));
    let _ = bitfield_man.borrow_mut().set_use_bit(11);
    // 11111|11111|10000|00000
    assert_eq!(sel.select(MIN_SPLIT_SIZE, &igbf, igbf.len()), Some(12));
    let _ = bitfield_man.borrow_mut().set_use_bit(12);
    // 11111|11111|11000|00000
    assert_eq!(sel.select(MIN_SPLIT_SIZE, &igbf, igbf.len()), Some(13));
    let _ = bitfield_man.borrow_mut().set_use_bit(13);
    // 11111|11111|11100|00000
    assert_eq!(sel.select(MIN_SPLIT_SIZE, &igbf, igbf.len()), Some(15));
}
