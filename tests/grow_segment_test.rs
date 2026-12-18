// Migrated from aria2 test/GrowSegmentTest.cc

use aria2_rs::grow_segment::GrowSegment;
use aria2_rs::piece::Piece;
use std::rc::Rc;
use std::cell::RefCell;

const THIRTY_TWO_K: i64 = 32 * 1024;

/// C++ `testUpdateWrittenLength`.
///
/// A `GrowSegment` wrapping a default (zero-length) Piece, after
/// `updateWrittenLength(32_k)`, reports a write position of 32 KiB, is not yet
/// complete, and its underlying Piece is reported as complete.
#[test]
fn test_update_written_length() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 0)));
    let mut segment = GrowSegment::new(Rc::clone(&piece));

    segment.update_written_length(THIRTY_TWO_K);

    assert_eq!(segment.get_position_to_write(), THIRTY_TWO_K);
    assert!(!segment.complete());
    assert!(piece.borrow().piece_complete());
}

/// C++ `testClear`.
///
/// After `updateWrittenLength(32_k)` the segment's written length is 32 KiB.
/// Calling `clear` resets the written length back to 0.
#[test]
fn test_clear() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 0)));
    let mut segment = GrowSegment::new(Rc::clone(&piece));

    segment.update_written_length(THIRTY_TWO_K);
    assert_eq!(segment.get_written_length(), THIRTY_TWO_K);

    segment.clear(None);
    assert_eq!(segment.get_written_length(), 0);
}