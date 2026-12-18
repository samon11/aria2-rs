//! Segment module - represents a segment of a download.

use std::rc::Rc;
use std::cell::RefCell;
use crate::piece::Piece;
use crate::stream_filter::SegmentWriter;
use crate::wr_disk_cache::WrDiskCache;

/// A segment of a download, optionally backed by a Piece.
pub struct Segment {
    index: usize,
    length: i64,
    segment_length: i64,
    written_length: i64,
    owner: Option<i64>,
    piece: Option<Rc<RefCell<Piece>>>,
}

impl Segment {
    pub fn new(index: usize, length: i64, segment_length: i64) -> Self {
        Self {
            index,
            length,
            segment_length,
            written_length: 0,
            owner: None,
            piece: None,
        }
    }

    pub fn with_piece(index: usize, length: i64, segment_length: i64, piece: Rc<RefCell<Piece>>) -> Self {
        Self {
            index,
            length,
            segment_length,
            written_length: 0,
            owner: None,
            piece: Some(piece),
        }
    }

    pub fn get_index(&self) -> usize {
        self.index
    }

    pub fn get_length(&self) -> i64 {
        self.length
    }

    pub fn get_segment_length(&self) -> i64 {
        self.segment_length
    }

    pub fn get_written_length(&self) -> i64 {
        self.written_length
    }

    pub fn get_owner(&self) -> Option<i64> {
        self.owner
    }

    pub fn set_owner(&mut self, owner: i64) {
        self.owner = Some(owner);
    }

    pub fn get_piece(&self) -> Option<&Rc<RefCell<Piece>>> {
        self.piece.as_ref()
    }

    pub fn update_written_length(&mut self, length: i64) {
        let new_written = self.written_length + length;
        if let Some(ref piece) = self.piece {
            let mut p = piece.borrow_mut();
            let block_length = p.get_block_length();
            let piece_length = p.get_length();
            let mut target = new_written;
            if target > piece_length {
                target = piece_length;
            }
            // Complete every block that is now fully written.
            let mut block_index = self.written_length / block_length;
            let end_block = target / block_length;
            while block_index < end_block {
                p.complete_block(block_index as i64);
                block_index += 1;
            }
            // The last block may be shorter than block_length; complete it
            // only once the whole piece has been written.
            if target == piece_length && piece_length > 0 {
                let num_blocks = p.count_block();
                if num_blocks > 0 {
                    p.complete_block(num_blocks - 1);
                }
            }
        }
        self.written_length = new_written;
    }

    pub fn clear(&mut self, _piece: Option<&mut Piece>) {
        self.written_length = 0;
    }

    /// Reset this segment and its piece, mirroring the C++
    /// `Segment::clear(WrDiskCache*)` / `PiecedSegment::clear` behavior.
    ///
    /// This clears all blocks in the piece, resets the written length, and
    /// destroys the piece's hash context, without touching any write-back
    /// disk cache.
    pub fn clear_piece(&mut self) {
        self.written_length = 0;
        if let Some(piece) = self.piece.as_ref() {
            let mut p = piece.borrow_mut();
            p.clear_all_block();
            p.destroy_hash_context();
        }
    }
}

/// Adapter that exposes a [`Segment`] as a [`SegmentWriter`] for stream
/// filters.
///
/// This is used by the future command engine to plug a native
/// `Segment` into the existing `StreamFilter`/`SinkStreamFilter`
/// machinery without changing their public APIs.
pub struct SegmentWriterAdapter<'a> {
    segment: &'a mut Segment,
    wr_disk_cache: Option<Rc<RefCell<WrDiskCache>>>,
}

impl<'a> SegmentWriterAdapter<'a> {
    /// Create a new adapter around `segment`.
    ///
    /// The optional `wr_disk_cache` is used by the sink filter for the
    /// write-back cache integration, mirroring the C++ `SinkStreamFilter`
    /// constructor.
    pub fn new(
        segment: &'a mut Segment,
        wr_disk_cache: Option<Rc<RefCell<WrDiskCache>>>,
    ) -> Self {
        Self {
            segment,
            wr_disk_cache,
        }
    }

    /// Consume the adapter and return the underlying mutable borrow.
    pub fn into_inner(self) -> &'a mut Segment {
        self.segment
    }
}

impl<'a> SegmentWriter for SegmentWriterAdapter<'a> {
    fn get_length(&self) -> i64 {
        self.segment.get_length()
    }

    fn get_written_length(&self) -> i64 {
        self.segment.get_written_length()
    }

    fn get_position_to_write(&self) -> i64 {
        // Mirror C++ PiecedSegment::getPositionToWrite:
        //   index * segmentLength + writtenLength.
        (self.segment.get_index() as i64) * self.segment.get_segment_length()
            + self.segment.get_written_length()
    }

    fn update_written_length(&mut self, bytes: i64) {
        self.segment.update_written_length(bytes);
    }

    fn get_piece(&self) -> Option<Rc<RefCell<Piece>>> {
        self.segment.get_piece().cloned()
    }

    fn update_hash(&mut self, begin: i64, data: &[u8]) -> bool {
        if let Some(piece) = self.segment.get_piece() {
            piece.borrow_mut().update_hash(begin, data)
        } else {
            // No piece: treat as a no-op success, matching the C++ behaviour
            // where `SinkStreamFilter` only updates hash when a piece exists.
            true
        }
    }

    fn is_hash_calculated(&self) -> bool {
        if let Some(piece) = self.segment.get_piece() {
            piece.borrow().is_hash_calculated()
        } else {
            false
        }
    }

    fn get_digest(&mut self) -> Vec<u8> {
        if let Some(piece) = self.segment.get_piece() {
            piece.borrow_mut().get_digest()
        } else {
            Vec::new()
        }
    }

    fn complete(&self) -> bool {
        if let Some(piece) = self.segment.get_piece() {
            piece.borrow().piece_complete()
        } else {
            false
        }
    }

    fn clear(&mut self) {
        self.segment.clear_piece();
    }

    fn wr_disk_cache(&self) -> Option<Rc<RefCell<WrDiskCache>>> {
        self.wr_disk_cache.clone()
    }
}

/// A segment backed by a Piece (kept for backward compatibility).
pub struct PiecedSegment {
    segment_length: i64,
    piece: Rc<RefCell<Piece>>,
    written_length: i64,
}

impl PiecedSegment {
    pub fn new(segment_length: i64, piece: Rc<RefCell<Piece>>) -> Self {
        Self {
            segment_length,
            piece,
            written_length: 0,
        }
    }

    pub fn get_written_length(&self) -> i64 {
        self.written_length
    }

    pub fn update_written_length(&mut self, length: i64) {
        let mut piece = self.piece.borrow_mut();
        let block_length = piece.get_block_length();
        let piece_length = piece.get_length();

        let mut new_written = self.written_length + length;
        if new_written > piece_length {
            new_written = piece_length;
        }

        // Complete every block that is now fully written.
        let mut block_index = self.written_length / block_length;
        let end_block = new_written / block_length;
        while block_index < end_block {
            piece.complete_block(block_index as i64);
            block_index += 1;
        }
        // The last block may be shorter than block_length; complete it
        // only once the whole piece has been written.
        if new_written == piece_length && piece_length > 0 {
            let num_blocks = piece.count_block();
            if num_blocks > 0 {
                piece.complete_block(num_blocks - 1);
            }
        }

        self.written_length = new_written;
    }

    pub fn clear(&mut self, _piece: Option<&mut Piece>) {
        self.written_length = 0;
    }

    /// Reset this segment and its piece, mirroring the C++
    /// `PiecedSegment::clear` behavior.
    ///
    /// Clears all blocks in the piece, resets the written length, and
    /// destroys the piece's hash context.
    pub fn clear_piece(&mut self) {
        self.written_length = 0;
        let mut piece = self.piece.borrow_mut();
        piece.clear_all_block();
        piece.destroy_hash_context();
    }
}

impl SegmentWriter for PiecedSegment {
    fn get_length(&self) -> i64 {
        self.piece.borrow().get_length()
    }

    fn get_written_length(&self) -> i64 {
        self.written_length
    }

    fn get_position_to_write(&self) -> i64 {
        // Mirror C++ PiecedSegment::getPositionToWrite:
        //   getPosition() + writtenLength_, where getPosition() is
        //   pieceIndex * pieceLength. The piece length used here is the
        //   global piece length (segment_length), because the last piece
        //   may be shorter than the global piece length.
        let piece_index = self.piece.borrow().get_index();
        piece_index * self.segment_length + self.written_length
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
        self.piece.borrow().piece_complete()
    }

    fn clear(&mut self) {
        self.clear_piece();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_update_written_length_and_position() {
        // Piece with length 32 KiB, two 16 KiB blocks.
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 32 * 1024, 16 * 1024)));
        let mut segment = Segment::with_piece(1, 32 * 1024, 32 * 1024, Rc::clone(&piece));

        // Position before any writes: index * segment_length.
        let mut writer = SegmentWriterAdapter::new(&mut segment, None);
        assert_eq!(writer.get_written_length(), 0);
        assert_eq!(writer.get_position_to_write(), 32 * 1024);

        // Write one block.
        writer.update_written_length(16 * 1024);
        assert_eq!(writer.get_written_length(), 16 * 1024);
        assert_eq!(writer.get_position_to_write(), 48 * 1024);
        assert!(piece.borrow().has_block(0));
        assert!(!piece.borrow().has_block(1));
        assert!(!writer.complete());

        // Write the second block to complete the piece.
        writer.update_written_length(16 * 1024);
        assert_eq!(writer.get_written_length(), 32 * 1024);
        assert_eq!(writer.get_position_to_write(), 64 * 1024);
        assert!(piece.borrow().has_block(0));
        assert!(piece.borrow().has_block(1));
        assert!(writer.complete());
    }

    #[test]
    fn test_segment_clear_resets_piece_and_hash() {
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 16 * 1024, 16 * 1024)));
        {
            let mut p = piece.borrow_mut();
            p.set_hash_type("sha-1");
            p.complete_block(0);
        }

        let mut segment = Segment::with_piece(0, 16 * 1024, 16 * 1024, Rc::clone(&piece));
        segment.update_written_length(16 * 1024);
        assert_eq!(segment.get_written_length(), 16 * 1024);

        // Hash the piece so that the hash context is alive.
        {
            let mut writer = SegmentWriterAdapter::new(&mut segment, None);
            assert!(writer.update_hash(0, b"zero-bytes-are-still-bytes"));
        }

        segment.clear_piece();
        assert_eq!(segment.get_written_length(), 0);
        assert!(!piece.borrow().has_block(0));

        // The hash context was destroyed: hashing from offset 0 must
        // succeed again (next_begin reset to 0).
        {
            let mut writer = SegmentWriterAdapter::new(&mut segment, None);
            assert!(writer.update_hash(0, b"abcdefgh"));
            assert!(!writer.is_hash_calculated());
        }
    }

    #[test]
    fn test_segment_adapter_hash_update_and_digest() {
        use crate::message_digest::MessageDigest;

        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 10, 5)));
        piece.borrow_mut().set_hash_type("sha-1");
        let mut segment = Segment::with_piece(0, 10, 5, Rc::clone(&piece));
        let mut writer = SegmentWriterAdapter::new(&mut segment, None);

        // In-order update at offset 0 succeeds.
        assert!(writer.update_hash(0, b"hello"));
        // An out-of-order update fails because next_begin has advanced.
        assert!(!writer.update_hash(0, b"world"));
        // The second half completes the piece hash.
        assert!(writer.update_hash(5, b"world"));
        assert!(writer.is_hash_calculated());

        // The digest must match a freshly computed SHA-1 over the same data.
        let digest = writer.get_digest();
        let mut md = MessageDigest::create("sha-1").unwrap();
        md.update(b"helloworld");
        assert_eq!(digest, md.digest());
    }

    #[test]
    fn test_pieced_segment_writer_position_and_complete() {
        // The position must be computed as
        // pieceIndex * globalPieceLength + writtenLength, even when the
        // piece itself is shorter than the global piece length.
        let piece = Rc::new(RefCell::new(Piece::with_block_length(2, 10, 5)));
        let mut seg = PiecedSegment::new(64, Rc::clone(&piece));
        {
            let writer: &dyn SegmentWriter = &seg;
            assert_eq!(writer.get_length(), 10);
            assert_eq!(writer.get_written_length(), 0);
            assert_eq!(writer.get_position_to_write(), 2 * 64);
            assert!(!writer.complete());
        }

        // First block (5 bytes).
        seg.update_written_length(5);
        assert_eq!(seg.get_written_length(), 5);
        assert!(piece.borrow().has_block(0));
        assert!(!piece.borrow().has_block(1));

        // Second block completes the piece.
        seg.update_written_length(5);
        assert_eq!(seg.get_written_length(), 10);
        assert!(piece.borrow().has_block(0));
        assert!(piece.borrow().has_block(1));
        {
            let writer: &dyn SegmentWriter = &seg;
            assert_eq!(writer.get_position_to_write(), 2 * 64 + 10);
            assert!(writer.complete());
        }
    }

    #[test]
    fn test_pieced_segment_clear_resets_hash() {
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 10, 5)));
        piece.borrow_mut().set_hash_type("sha-1");
        let mut seg = PiecedSegment::new(64, Rc::clone(&piece));
        seg.update_written_length(10);
        {
            let writer: &mut dyn SegmentWriter = &mut seg;
            assert!(writer.update_hash(0, b"0123456789"));
            assert!(writer.is_hash_calculated());
        }

        seg.clear_piece();
        assert_eq!(seg.get_written_length(), 0);
        assert!(!piece.borrow().has_block(0));
        assert!(!piece.borrow().has_block(1));

        // The hash context was destroyed: hashing from offset 0 works again.
        {
            let writer: &mut dyn SegmentWriter = &mut seg;
            assert!(writer.update_hash(0, b"abcdefghij"));
        }
    }
}
