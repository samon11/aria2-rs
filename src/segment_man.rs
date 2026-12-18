//! SegmentMan module - manages segments for a download.

use std::cell::Cell;
use std::rc::Rc;
use std::cell::RefCell;
use std::collections::HashMap;
use crate::piece::Piece;
use crate::segment::Segment;
use crate::download_context::DownloadContext;
use crate::download_context::FileEntry;
use crate::option::Options;
use crate::bitfield_man::BitfieldMan;

/// Trait for piece storage.
pub trait PieceStorage {
    fn get_piece(&self, index: i64) -> Option<Rc<RefCell<Piece>>>;
    fn mark_all_pieces_done(&self);
    fn get_missing_piece(&self, min_split_size: usize, ignore_bitfield: &[u8], cuid: i64) -> Option<Rc<RefCell<Piece>>>;
    fn get_missing_piece_by_index(&self, index: i64, _cuid: i64) -> Option<Rc<RefCell<Piece>>>;
    fn complete_piece(&self, _piece: &Rc<RefCell<Piece>>);
    fn cancel_piece(&self, _piece: &Rc<RefCell<Piece>>, _cuid: i64);
    /// Returns true if the whole download (all requested pieces) is done.
    fn download_finished(&self) -> bool {
        false
    }
}

/// Default piece storage implementation.
pub struct DefaultPieceStorage {
    piece_length: usize,
    total_length: u64,
    pieces: RefCell<Vec<Rc<RefCell<Piece>>>>,
    bitfield: RefCell<BitfieldMan>,
}

impl DefaultPieceStorage {
    pub fn new(dctx: &DownloadContext, _option: &Options) -> Self {
        let piece_length = dctx.get_piece_length() as usize;
        let total_length = dctx.get_total_length();
        let num_pieces = if piece_length > 0 {
            ((total_length + piece_length as u64 - 1) / piece_length as u64) as usize
        } else {
            0
        };
        let mut pieces = Vec::with_capacity(num_pieces);
        for i in 0..num_pieces {
            let offset = (i as u64) * piece_length as u64;
            let remaining = total_length.saturating_sub(offset);
            let length = std::cmp::min(remaining, piece_length as u64) as i64;
            pieces.push(Rc::new(RefCell::new(Piece::new(i as i64, length))));
        }
        Self {
            piece_length,
            total_length,
            pieces: RefCell::new(pieces),
            bitfield: RefCell::new(BitfieldMan::new(piece_length as i64, total_length as i64)),
        }
    }
}

impl PieceStorage for DefaultPieceStorage {
    fn get_piece(&self, index: i64) -> Option<Rc<RefCell<Piece>>> {
        self.pieces.borrow().get(index as usize).cloned()
    }

    fn mark_all_pieces_done(&self) {
        for piece in self.pieces.borrow().iter() {
            piece.borrow_mut().set_all_block();
        }
        self.bitfield.borrow_mut().set_all_bit();
    }

    fn get_missing_piece(&self, _min_split_size: usize, _ignore_bitfield: &[u8], _cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        // Find first piece that is not complete and not in use
        for piece in self.pieces.borrow().iter() {
            let p = piece.borrow();
            if !p.piece_complete() && !p.get_used_by_segment() {
                return Some(Rc::clone(piece));
            }
        }
        None
    }

    fn get_missing_piece_by_index(&self, index: i64, _cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        if index < 0 {
            return None;
        }
        let piece = match self.pieces.borrow().get(index as usize) {
            Some(p) => Rc::clone(p),
            None => return None,
        };
        {
            let p = piece.borrow();
            if p.piece_complete() || p.get_used_by_segment() {
                return None;
            }
        }
        Some(piece)
    }

    fn complete_piece(&self, piece: &Rc<RefCell<Piece>>) {
        piece.borrow_mut().set_all_block();
        let index = piece.borrow().get_index() as usize;
        self.bitfield.borrow_mut().set_bit(index);
    }

    fn cancel_piece(&self, piece: &Rc<RefCell<Piece>>, _cuid: i64) {
        piece.borrow_mut().set_used_by_segment(false);
    }

    fn download_finished(&self) -> bool {
        self.bitfield.borrow().is_filtered_all_bit_set()
    }
}

/// Unknown length piece storage implementation.
pub struct UnknownLengthPieceStorage {
    piece_length: usize,
    piece: RefCell<Option<Rc<RefCell<Piece>>>>,
    download_finished: Cell<bool>,
}

impl UnknownLengthPieceStorage {
    pub fn new(dctx: &DownloadContext) -> Self {
        Self {
            piece_length: dctx.get_piece_length() as usize,
            piece: RefCell::new(None),
            download_finished: Cell::new(false),
        }
    }
}

impl PieceStorage for UnknownLengthPieceStorage {
    fn get_piece(&self, index: i64) -> Option<Rc<RefCell<Piece>>> {
        // For unknown length, only index 0 is valid.
        if index != 0 {
            return None;
        }
        let piece = self.piece.borrow();
        match piece.as_ref() {
            Some(p) => Some(Rc::clone(p)),
            None => Some(Rc::new(RefCell::new(Piece::new(0, 0)))),
        }
    }

    fn mark_all_pieces_done(&self) {
        if let Some(p) = self.piece.borrow().as_ref() {
            p.borrow_mut().set_all_block();
        }
        self.download_finished.set(true);
    }

    fn get_missing_piece(&self, _min_split_size: usize, _ignore_bitfield: &[u8], _cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        if self.download_finished.get() {
            return None;
        }
        let mut piece = self.piece.borrow_mut();
        if piece.is_none() {
            *piece = Some(Rc::new(RefCell::new(Piece::new(0, 0))));
            piece.as_ref().map(Rc::clone)
        } else {
            // The single piece is already checked out; only one download
            // can proceed at a time when the total length is unknown.
            None
        }
    }

    fn get_missing_piece_by_index(&self, index: i64, _cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        if index != 0 {
            return None;
        }
        self.get_missing_piece(0, &[], _cuid)
    }

    fn complete_piece(&self, piece: &Rc<RefCell<Piece>>) {
        let equal = {
            let current = self.piece.borrow();
            match current.as_ref() {
                Some(cur) => *cur.borrow() == *piece.borrow(),
                None => false,
            }
        };
        if equal {
            self.download_finished.set(true);
            *self.piece.borrow_mut() = None;
        }
    }

    fn cancel_piece(&self, piece: &Rc<RefCell<Piece>>, _cuid: i64) {
        let equal = {
            let current = self.piece.borrow();
            match current.as_ref() {
                Some(cur) => *cur.borrow() == *piece.borrow(),
                None => false,
            }
        };
        if equal {
            *self.piece.borrow_mut() = None;
        }
    }

    fn download_finished(&self) -> bool {
        self.download_finished.get()
    }
}

/// Peer statistics.
pub struct PeerStat {
    cuid: i64,
    hostname: Option<String>,
    protocol: Option<String>,
    download_started: bool,
}

impl PeerStat {
    pub fn new(cuid: i64) -> Self {
        Self {
            cuid,
            hostname: None,
            protocol: None,
            download_started: false,
        }
    }

    pub fn with_host(cuid: i64, hostname: &str, protocol: &str) -> Self {
        Self {
            cuid,
            hostname: Some(hostname.to_string()),
            protocol: Some(protocol.to_string()),
            download_started: false,
        }
    }

    pub fn get_cuid(&self) -> i64 {
        self.cuid
    }

    pub fn get_hostname(&self) -> Option<&str> {
        self.hostname.as_deref()
    }

    pub fn get_protocol(&self) -> Option<&str> {
        self.protocol.as_deref()
    }

    pub fn download_start(&mut self) {
        self.download_started = true;
    }

    pub fn is_idle(&self) -> bool {
        !self.download_started
    }
}

/// Entry tracking a segment assigned to a cuid.
struct SegmentEntry {
    cuid: i64,
    segment: Rc<RefCell<Segment>>,
}

/// Manages segments for a download.
pub struct SegmentMan<'a> {
    segments: Vec<SegmentEntry>,
    peer_stats: Vec<Rc<RefCell<PeerStat>>>,
    piece_length: usize,
    num_pieces: usize,
    piece_storage: &'a dyn PieceStorage,
    segment_written_length_memo: HashMap<usize, i64>,
    ignore_bitfield: BitfieldMan,
}

impl<'a> SegmentMan<'a> {
    pub fn new(dctx: &DownloadContext, piece_storage: &'a dyn PieceStorage) -> Self {
        let piece_length = dctx.get_piece_length() as usize;
        let num_pieces = dctx.get_num_pieces() as usize;
        let mut ignore_bitfield = BitfieldMan::new(piece_length as i64, dctx.get_total_length() as i64);
        ignore_bitfield.enable_filter();
        Self {
            segments: Vec::new(),
            peer_stats: Vec::new(),
            piece_length,
            num_pieces,
            piece_storage,
            segment_written_length_memo: HashMap::new(),
            ignore_bitfield,
        }
    }

    fn checkout_segment(&mut self, cuid: i64, piece: Option<Rc<RefCell<Piece>>>) -> Option<Rc<RefCell<Segment>>> {
        let piece = piece?;
        piece.borrow_mut().set_used_by_segment(true);

        let segment = if piece.borrow().get_length() == 0 {
            // GrowSegment case - create a segment with zero length
            Rc::new(RefCell::new(Segment::with_piece(0, 0, 0, Rc::clone(&piece))))
        } else {
            let index = piece.borrow().get_index() as usize;
            let length = piece.borrow().get_length();
            Rc::new(RefCell::new(Segment::with_piece(index, length, self.piece_length as i64, Rc::clone(&piece))))
        };

        self.segments.push(SegmentEntry {
            cuid,
            segment: Rc::clone(&segment),
        });

        if piece.borrow().get_length() > 0 {
            let index = segment.borrow().get_index();
            if let Some(&written_length) = self.segment_written_length_memo.get(&index) {
                // If the difference between cached writtenLength and the
                // segment's writtenLength is less than one block, we assume
                // that these missing bytes are already downloaded.
                let current = segment.borrow().get_written_length();
                let block_length = piece.borrow().get_block_length();
                if current < written_length && written_length - current < block_length {
                    segment
                        .borrow_mut()
                        .update_written_length(written_length - current);
                }
            }
        }

        Some(segment)
    }

    pub fn get_segment(&mut self, gid: i64, min_split_size: usize) -> Option<Rc<RefCell<Segment>>> {
        // Check if this gid already has a segment
        if self.segments.iter().any(|e| e.cuid == gid) {
            return None;
        }
        let piece = self.piece_storage.get_missing_piece(min_split_size, self.ignore_bitfield.get_filter_bitfield(), gid);
        self.checkout_segment(gid, piece)
    }

    /// Port of C++ `SegmentMan::getSegment(segments, cuid, minSplitSize,
    /// fileEntry, maxSegments)`: checks out segments for the given file
    /// entry. Segments whose write position falls outside the file entry's
    /// range are checked out temporarily and then canceled.
    pub fn get_segment_with_files(&mut self, segments: &mut Vec<Rc<RefCell<Segment>>>, gid: i64, min_split_size: usize, file_entry: &FileEntry, max_segments: i64) {
        let file_offset = file_entry.get_offset();
        let file_last_offset = file_offset + file_entry.get_length() as i64;
        let mut pending: Vec<Rc<RefCell<Segment>>> = Vec::new();
        while (segments.len() as i64) < max_segments {
            let piece = self.piece_storage.get_missing_piece(min_split_size, &[], gid);
            let segment = match self.checkout_segment(gid, piece) {
                Some(s) => s,
                None => break,
            };
            let pos_to_write = segment.borrow().get_index() as i64 * self.piece_length as i64
                + segment.borrow().get_written_length();
            if pos_to_write < file_offset || file_last_offset <= pos_to_write {
                pending.push(segment);
            } else {
                segments.push(segment);
            }
        }
        for seg in pending {
            self.cancel_segment_internal(gid, &seg);
        }
    }

    pub fn get_segment_with_index(&mut self, gid: i64, index: i64) -> Option<Rc<RefCell<Segment>>> {
        if index > 0 && (index as usize) >= self.num_pieces {
            return None;
        }
        // Check if this index is already in use by another gid
        let existing = self.segments.iter().find(|e| e.segment.borrow().get_index() == index as usize);
        if let Some(entry) = existing {
            if entry.cuid != gid {
                return None;
            }
            return Some(Rc::clone(&entry.segment));
        }
        let piece = self.piece_storage.get_missing_piece_by_index(index, gid);
        self.checkout_segment(gid, piece)
    }

    pub fn complete_segment(&mut self, _gid: i64, seg: &Rc<RefCell<Segment>>) {
        let index = seg.borrow().get_index();
        if let Some(piece) = seg.borrow().get_piece() {
            piece.borrow_mut().set_used_by_segment(false);
            self.piece_storage.complete_piece(piece);
        }
        // Remove from used segments
        self.segments.retain(|e| {
            !Rc::ptr_eq(&e.segment, seg)
        });
        let _ = index;
    }

    fn cancel_segment_internal(&mut self, gid: i64, segment: &Rc<RefCell<Segment>>) {
        let piece = segment.borrow().get_piece().cloned();
        if let Some(piece) = piece {
            piece.borrow_mut().set_used_by_segment(false);
            self.piece_storage.cancel_piece(&piece, gid);
        }
        let index = segment.borrow().get_index();
        let written_length = segment.borrow().get_written_length();
        self.segment_written_length_memo.insert(index, written_length);
        self.segments.retain(|e| !Rc::ptr_eq(&e.segment, segment));
    }

    pub fn cancel_segment(&mut self, gid: i64) {
        let to_remove: Vec<Rc<RefCell<Segment>>> = self.segments
            .iter()
            .filter(|e| e.cuid == gid)
            .map(|e| Rc::clone(&e.segment))
            .collect();
        for seg in to_remove {
            self.cancel_segment_internal(gid, &seg);
        }
    }

    pub fn cancel_all_segments(&mut self) {
        let entries: Vec<_> = self.segments.iter().map(|e| (e.cuid, Rc::clone(&e.segment))).collect();
        for (cuid, seg) in entries {
            self.cancel_segment_internal(cuid, &seg);
        }
    }

    pub fn get_in_flight_segments(&self, segments: &mut Vec<Rc<RefCell<Segment>>>, gid: i64) {
        for entry in &self.segments {
            if entry.cuid == gid {
                segments.push(Rc::clone(&entry.segment));
            }
        }
    }

    pub fn register_peer_stat(&mut self, peer_stat: Rc<RefCell<PeerStat>>) {
        self.peer_stats.push(peer_stat);
    }

    pub fn get_peer_stats(&self) -> &[Rc<RefCell<PeerStat>>] {
        &self.peer_stats
    }

    pub fn get_peer_stat(&self, cuid: i64) -> Option<Rc<RefCell<PeerStat>>> {
        self.peer_stats.iter()
            .find(|ps| ps.borrow().get_cuid() == cuid)
            .cloned()
    }

    pub fn get_clean_segment_if_owner_is_idle(&mut self, cuid: i64, index: i64) -> Option<Rc<RefCell<Segment>>> {
        if index > 0 && (index as usize) >= self.num_pieces {
            return None;
        }
        // Find segment with this index
        let entry = self.segments.iter().find(|e| e.segment.borrow().get_index() == index as usize)?;

        // If written length > 0, not clean
        if entry.segment.borrow().get_written_length() > 0 {
            return None;
        }

        // If owned by this cuid, return it
        if entry.cuid == cuid {
            return Some(Rc::clone(&entry.segment));
        }

        // Check if owner is idle
        let owner_cuid = entry.cuid;
        let peer_stat = self.get_peer_stat(owner_cuid);
        match peer_stat {
            None => {
                // No peer stat, owner is idle
                self.cancel_segment(owner_cuid);
                self.get_segment_with_index(cuid, index)
            }
            Some(ps) => {
                if ps.borrow().is_idle() {
                    self.cancel_segment(owner_cuid);
                    self.get_segment_with_index(cuid, index)
                } else {
                    None
                }
            }
        }
    }
}