//! GrowSegment module - a segment that grows as data is written.
//!
//! Migrated from aria2 GrowSegment (aria2-src/src/GrowSegment.{h,cc}).

use std::rc::Rc;
use std::cell::RefCell;
use crate::piece::Piece;
use crate::stream_filter::SegmentWriter;

/// A segment backed by a Piece that grows as data is written.
pub struct GrowSegment {
    piece: Rc<RefCell<Piece>>,
    written_length: i64,
}

impl GrowSegment {
    pub fn new(piece: Rc<RefCell<Piece>>) -> Self {
        Self {
            piece,
            written_length: 0,
        }
    }

    pub fn get_written_length(&self) -> i64 {
        self.written_length
    }

    pub fn get_position_to_write(&self) -> i64 {
        self.written_length
    }

    pub fn complete(&self) -> bool {
        false
    }

    pub fn get_index(&self) -> usize {
        0
    }

    pub fn get_position(&self) -> i64 {
        0
    }

    pub fn get_length(&self) -> i64 {
        0
    }

    pub fn get_segment_length(&self) -> i64 {
        0
    }

    pub fn update_written_length(&mut self, bytes: i64) {
        self.written_length += bytes;
        self.piece.borrow_mut().reconfigure(self.written_length);
        self.piece.borrow_mut().set_all_block();
    }

    pub fn clear(&mut self, _disk_cache: Option<&()>) {
        self.written_length = 0;
        self.piece.borrow_mut().clear_all_block();
    }

    pub fn get_piece(&self) -> Rc<RefCell<Piece>> {
        Rc::clone(&self.piece)
    }
}

impl SegmentWriter for GrowSegment {
    fn get_length(&self) -> i64 {
        // GrowSegment has unknown length; treat as unlimited (0).
        0
    }

    fn get_written_length(&self) -> i64 {
        self.written_length
    }

    fn get_position_to_write(&self) -> i64 {
        // For a growing segment, the position to write is the current
        // written length, matching C++ GrowSegment::getPositionToWrite.
        self.written_length
    }

    fn update_written_length(&mut self, bytes: i64) {
        self.update_written_length(bytes);
    }

    fn get_piece(&self) -> Option<Rc<RefCell<Piece>>> {
        Some(Rc::clone(&self.piece))
    }

    fn update_hash(&mut self, begin: i64, data: &[u8]) -> bool {
        self.piece.borrow_mut().update_hash(begin, data)
    }

    fn is_hash_calculated(&self) -> bool {
        self.piece.borrow().is_hash_calculated()
    }

    fn get_digest(&mut self) -> Vec<u8> {
        self.piece.borrow_mut().get_digest()
    }

    fn complete(&self) -> bool {
        // GrowSegment::complete always returns false in C++.
        false
    }

    fn clear(&mut self) {
        self.clear(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grow_segment_update_written_length_and_position() {
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 0, 16 * 1024)));
        let mut seg = GrowSegment::new(Rc::clone(&piece));

        assert_eq!(seg.get_written_length(), 0);
        assert_eq!(seg.get_position_to_write(), 0);
        assert_eq!(seg.get_length(), 0);
        assert!(!seg.complete());

        let writer: &mut dyn SegmentWriter = &mut seg;
        writer.update_written_length(1024);
        assert_eq!(writer.get_written_length(), 1024);
        assert_eq!(writer.get_position_to_write(), 1024);
        assert_eq!(writer.get_length(), 0);
        assert!(!writer.complete());

        // Hash updates are supported via the piece.
        {
            let mut p = piece.borrow_mut();
            p.set_hash_type("sha-1");
        }
        let data = b"hello";
        let ok = writer.update_hash(0, data);
        assert!(ok);
        assert!(!writer.is_hash_calculated());
    }

    #[test]
    fn test_grow_segment_clear_resets_state() {
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 0, 16 * 1024)));
        let mut seg = GrowSegment::new(Rc::clone(&piece));
        seg.update_written_length(2048);
        assert_eq!(seg.get_written_length(), 2048);

        seg.clear(None);
        assert_eq!(seg.get_written_length(), 0);
    }
}
