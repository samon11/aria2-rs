//! Integration tests for Segment module (migrated from SegmentTest.cc)

use aria2_rs::piece::Piece;
use aria2_rs::segment::PiecedSegment;
use std::rc::Rc;
use std::cell::RefCell;

#[test]
fn test_update_written_length() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 160 * 1024)));
    let mut segment = PiecedSegment::new(160 * 1024, Rc::clone(&piece));
    
    assert_eq!(segment.get_written_length(), 0);
    
    segment.update_written_length(16 * 1024);
    assert!(piece.borrow().has_block(0));
    assert!(!piece.borrow().has_block(1));
    
    segment.update_written_length(16 * 1024 * 9);
    assert!(piece.borrow().piece_complete());
}

#[test]
fn test_update_written_length_last_piece() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 16 * 1024 * 9 + 1)));
    let mut segment = PiecedSegment::new(160 * 1024, Rc::clone(&piece));

    // C++ evaluates piece->getLength() before the call; hoist the borrow
    // so the immutable Ref is released before update_written_length
    // mutably borrows the piece.
    let piece_length = piece.borrow().get_length();
    segment.update_written_length(piece_length);
    assert!(piece.borrow().piece_complete());
}

#[test]
fn test_update_written_length_incomplete_last_piece() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 16 * 1024 * 9 + 2)));
    let mut segment = PiecedSegment::new(160 * 1024, Rc::clone(&piece));
    
    segment.update_written_length(16 * 1024 * 9 + 1);
    assert!(!piece.borrow().piece_complete());
    
    segment.update_written_length(1);
    assert!(piece.borrow().piece_complete());
}

#[test]
fn test_clear() {
    let piece = Rc::new(RefCell::new(Piece::new(0, 160 * 1024)));
    let mut segment = PiecedSegment::new(160 * 1024, Rc::clone(&piece));
    
    segment.update_written_length(160 * 1024);
    assert_eq!(segment.get_written_length(), 160 * 1024);
    
    segment.clear(None);
    assert_eq!(segment.get_written_length(), 0);
}