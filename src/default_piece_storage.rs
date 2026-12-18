//! Migrated from aria2 `DefaultPieceStorage.h` / `DefaultPieceStorage.cc`.
//!
//! The default [`PieceStorage`](crate::piece_storage) implementation for
//! BitTorrent downloads: it owns the piece bitfield, the set of in-flight
//! ("used") pieces, the advertised-piece (have) queue and the piece
//! selector.
//!
//! Pieces are keyed by their index in [`used_pieces`], mirroring the C++
//! `UsedPieceSet` (a `std::set` ordered by piece index via `DerefLess`).
//! Completing a piece marks the bit in the [`BitfieldMan`] and records the
//! piece statistics; the completed length therefore accounts for both the
//! bitfield and the partially downloaded in-flight pieces.
//!
//! The disk adaptor wiring ([`init_storage`](Self::init_storage) /
//! [`get_disk_adaptor`](Self::get_disk_adaptor)) is available for the
//! consumers that read back downloaded data (the iteratable checksum
//! validators); the file allocation method and the write-back disk cache
//! (`WrDiskCache`), the stream piece selectors and the peer-stat-based speed
//! hooks are not migrated in this stage.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bitfield::bitfield as bf;
use crate::bitfield_man::BitfieldMan;
use crate::bittorrent::peer::Peer;
use crate::disk_adaptor::DiskAdaptor;
use crate::disk_writer::{DefaultDiskWriter, DiskWriter};
use crate::direct_disk_adaptor::DirectDiskAdaptor;
use crate::download_context::DownloadContext;
use crate::multi_disk_adaptor::MultiDiskAdaptor;
use crate::option::Options;
use crate::piece::Piece;
use crate::piece_selector::{PieceSelector, RarestPieceSelector};
use crate::piece_stat_man::PieceStatMan;
use crate::simple_randomizer::SimpleRandomizer;
use crate::timer::Timer;

/// C++ `#define END_GAME_PIECE_NUM 20` (DefaultPieceStorage.h).
pub const END_GAME_PIECE_NUM: usize = 20;

/// C++ `Piece::BLOCK_LENGTH` (16_kiB), used when computing how many whole
/// blocks a partially marked piece contains in `markPiecesDone`.
const PIECE_BLOCK_LENGTH: i64 = 16 * 1024;

/// One advertised piece (a "have" entry), mirroring the C++ `HaveEntry`
/// struct in DefaultPieceStorage.h.
struct HaveEntry {
    have_index: u64,
    #[allow(dead_code)]
    cuid: i64,
    index: usize,
    registered_time: Timer,
}

/// The concrete disk adaptor instantiated by
/// [`DefaultPieceStorage::init_storage`].
///
/// The adaptor is kept in its concrete form so that the file-level operations
/// (open/close/read-only) can be forwarded to it;
/// [`get_disk_adaptor`](DefaultPieceStorage::get_disk_adaptor) still hands out
/// the trait object, mirroring C++ `getDiskAdaptor()`.
enum AdaptorKind {
    Direct(Rc<RefCell<DirectDiskAdaptor>>),
    Multi(Rc<RefCell<MultiDiskAdaptor>>),
}

/// The default piece storage implementation.
///
/// Mirrors the C++ `DefaultPieceStorage` class.
pub struct DefaultPieceStorage {
    download_context: DownloadContext,
    bitfield_man: BitfieldMan,
    /// In-flight pieces, keyed by piece index (C++ `usedPieces_`, a set
    /// ordered by piece index).
    used_pieces: std::collections::BTreeMap<i64, Rc<RefCell<Piece>>>,
    end_game: bool,
    end_game_piece_num: usize,
    #[allow(dead_code)]
    option: Options,
    /// The next unique index on a [`HaveEntry`]; a strictly increasing
    /// sequence starting at 1 (C++ `nextHaveIndex_`).
    next_have_index: u64,
    /// The advertised pieces (C++ `haves_`).
    haves: Vec<HaveEntry>,
    piece_stat_man: Rc<RefCell<PieceStatMan>>,
    piece_selector: Box<dyn PieceSelector>,
    /// The disk adaptor created by [`init_storage`](Self::init_storage)
    /// (C++ `diskAdaptor_`).
    disk_adaptor: Option<AdaptorKind>,
}

impl DefaultPieceStorage {
    /// Creates a new piece storage for `download_context`.
    ///
    /// Mirrors the C++ constructor, which builds the bitfield manager from
    /// the context's piece/total length, the piece statistics manager and
    /// the default (rarest) piece selector.
    pub fn new(download_context: DownloadContext, option: &Options) -> Self {
        let piece_stat_man = Rc::new(RefCell::new(PieceStatMan::new(
            download_context.get_num_pieces() as usize,
            true,
        )));
        let piece_selector: Box<dyn PieceSelector> =
            Box::new(RarestPieceSelector::new(Rc::clone(&piece_stat_man)));
        let piece_length = download_context.get_piece_length() as i64;
        let total_length = download_context.get_total_length() as i64;
        Self {
            download_context,
            bitfield_man: BitfieldMan::new(piece_length, total_length),
            used_pieces: std::collections::BTreeMap::new(),
            end_game: false,
            end_game_piece_num: END_GAME_PIECE_NUM,
            option: option.clone(),
            // The default BtInteractive has a default lastHaveIndex of 0,
            // so nextHaveIndex_ must start above that.
            next_have_index: 1,
            haves: Vec::new(),
            piece_stat_man,
            piece_selector,
            disk_adaptor: None,
        }
    }

    // ------------------------------------------------------------------
    // Internal piece bookkeeping
    // ------------------------------------------------------------------

    fn check_out_piece(&mut self, index: i64, cuid: i64) -> Rc<RefCell<Piece>> {
        debug_assert!(
            !self.bitfield_man.is_filter_enabled()
                || self.bitfield_man.is_filter_bit_set(index as usize)
        );

        self.bitfield_man.set_use_bit(index as usize);

        let existing = self.used_pieces.get(&index).map(Rc::clone);
        let piece = match existing {
            Some(piece) => piece,
            None => {
                let length = self.bitfield_man.get_block_length_at(index as usize);
                let mut piece = Piece::new(index, length);
                piece.set_hash_type(&self.download_context.get_piece_hash_type());
                let rc = Rc::new(RefCell::new(piece));
                self.used_pieces.insert(index, Rc::clone(&rc));
                rc
            }
        };
        piece.borrow_mut().add_user(cuid);
        // C++: when a WrDiskCache is set and the piece has no cache entry
        // yet, `piece->initWrCache(...)` is called here. The write-back
        // disk cache is not migrated in this stage.
        piece
    }

    fn find_used_piece(&self, index: i64) -> Option<Rc<RefCell<Piece>>> {
        self.used_pieces.get(&index).map(Rc::clone)
    }

    fn delete_used_piece(&mut self, piece: &Rc<RefCell<Piece>>) {
        let index = piece.borrow().get_index();
        self.used_pieces.remove(&index);
        // C++: piece->releaseWrCache(wrDiskCache_); -- not migrated in this
        // stage.
    }

    /// Adds `piece` to the in-flight set. Mirrors the C++ `addUsedPiece`
    /// (a set insert: an existing piece with the same index is kept).
    pub fn add_used_piece(&mut self, piece: Rc<RefCell<Piece>>) {
        let index = piece.borrow().get_index();
        self.used_pieces.entry(index).or_insert(piece);
    }

    /// Returns the sum of the completed length of the in-flight pieces
    /// (C++ `getInFlightPieceCompletedLength`).
    fn get_in_flight_piece_completed_length(&self) -> i64 {
        self.used_pieces
            .values()
            .map(|piece| piece.borrow().get_completed_length())
            .sum()
    }

    /// Returns the sum of the completed length of the in-flight pieces
    /// intersecting the filter ranges (C++
    /// `getInFlightPieceFilteredCompletedLength`).
    fn get_in_flight_piece_filtered_completed_length(&self) -> i64 {
        self.used_pieces
            .values()
            .filter(|piece| {
                self.bitfield_man
                    .is_filter_bit_set(piece.borrow().get_index() as usize)
            })
            .map(|piece| piece.borrow().get_completed_length())
            .sum()
    }

    /// Builds a [`BitfieldMan`] holding the peer's piece bitfield, using
    /// the same block/total length as this storage's bitfield manager.
    ///
    /// The C++ original passes `peer->getBitfield()` (raw bytes) around;
    /// the migrated [`Peer`] only exposes per-piece membership, so the
    /// bitfield is rebuilt here.
    fn peer_bitfield_man(&self, peer: &Peer) -> BitfieldMan {
        let mut bitfield = BitfieldMan::new(
            self.bitfield_man.get_block_length(),
            self.bitfield_man.get_total_length(),
        );
        for i in 0..self.bitfield_man.num_piece() {
            if peer.has_piece(i as u32) {
                bitfield.set_bit(i);
            }
        }
        bitfield
    }

    /// Builds the fast-extension index bitfield from the peer's allowed
    /// index set (C++ `createFastIndexBitfield`).
    ///
    /// The C++ original iterates `peer->getPeerAllowedIndexSet()`
    /// directly; the migrated [`Peer`] only exposes membership queries, so
    /// the valid index range is iterated instead. Allowed indexes outside
    /// `[0, num_piece)` cannot contribute a set bit anyway, which makes the
    /// two approaches equivalent.
    fn create_fast_index_bitfield(&self, peer: &Peer) -> BitfieldMan {
        let mut bitfield = BitfieldMan::new(
            self.bitfield_man.get_block_length(),
            self.bitfield_man.get_total_length(),
        );
        for i in 0..self.bitfield_man.num_piece() {
            if peer.is_in_peer_allowed_index_set(i as i64)
                && !self.bitfield_man.is_bit_set(i)
                && peer.has_piece(i as u32)
            {
                bitfield.set_bit(i);
            }
        }
        bitfield
    }

    /// Shuffles `indexes` in place using the process-wide
    /// [`SimpleRandomizer`] (C++ `std::shuffle` with
    /// `SimpleRandomizer::getInstance()`).
    fn shuffle_indexes(indexes: &mut [usize]) {
        let randomizer = SimpleRandomizer::get_instance();
        for i in (1..indexes.len()).rev() {
            let j = randomizer.get_random_number(i as i64 + 1) as usize;
            indexes.swap(i, j);
        }
    }

    /// Core missing-piece selection (the C++ private
    /// `getMissingPiece(pieces, minMissingBlocks, bitfield, length, cuid)`
    /// overload).
    ///
    /// `peer_bitfield` is the peer's bitfield as a [`BitfieldMan`]. In
    /// end-game mode every piece the peer has that we are missing is a
    /// candidate (shuffled); otherwise only pieces that are missing *and*
    /// unused are candidates, selected through the piece selector.
    fn get_missing_piece_internal(
        &mut self,
        pieces: &mut Vec<Rc<RefCell<Piece>>>,
        min_missing_blocks: usize,
        peer_bitfield: Option<&BitfieldMan>,
        cuid: i64,
    ) {
        let blocks = self.bitfield_man.count_block();
        if self.end_game {
            let misbitfield = self.bitfield_man.get_all_missing_indexes(peer_bitfield);
            let mut indexes: Vec<usize> =
                (0..blocks).filter(|&i| bf::test(&misbitfield, blocks, i)).collect();
            Self::shuffle_indexes(&mut indexes);
            let mut mis_block = 0usize;
            for &index in &indexes {
                if mis_block >= min_missing_blocks {
                    break;
                }
                let piece = self.check_out_piece(index as i64, cuid);
                if piece.borrow().get_used_by_segment() {
                    // Pieces downloaded via HTTP/FTP are not shared.
                    piece.borrow_mut().remove_user(cuid);
                } else {
                    mis_block += piece.borrow().count_missing_block() as usize;
                    pieces.push(piece);
                }
            }
        } else {
            let mut misbitfield =
                self.bitfield_man.get_all_missing_unused_indexes(peer_bitfield);
            let mut mis_block = 0usize;
            while mis_block < min_missing_blocks {
                match self.piece_selector.select(&misbitfield, blocks) {
                    Some(index) => {
                        let piece = self.check_out_piece(index as i64, cuid);
                        bf::flip_bit(&mut misbitfield, blocks, index);
                        mis_block += piece.borrow().count_missing_block() as usize;
                        pieces.push(piece);
                    }
                    None => break,
                }
            }
        }
    }

    fn get_missing_pieces_excluded_internal(
        &mut self,
        pieces: &mut Vec<Rc<RefCell<Piece>>>,
        min_missing_blocks: usize,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) {
        let mut temp_bitfield = self.peer_bitfield_man(peer);
        for &index in excluded_indexes {
            temp_bitfield.unset_bit(index);
        }
        self.get_missing_piece_internal(pieces, min_missing_blocks, Some(&temp_bitfield), cuid);
    }

    fn get_missing_fast_piece_internal(
        &mut self,
        pieces: &mut Vec<Rc<RefCell<Piece>>>,
        min_missing_blocks: usize,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) {
        // C++ additionally requires `peer->countPeerAllowedIndexSet() > 0`;
        // with an empty (or entirely out-of-range) allowed set the temp
        // bitfield below is empty and nothing is selected either way, so
        // the count check is unnecessary here.
        if peer.fast_extension_enabled() {
            let mut temp_bitfield = self.create_fast_index_bitfield(peer);
            for &index in excluded_indexes {
                temp_bitfield.unset_bit(index);
            }
            self.get_missing_piece_internal(
                pieces,
                min_missing_blocks,
                Some(&temp_bitfield),
                cuid,
            );
        }
    }

    // ------------------------------------------------------------------
    // Public API (BitTorrent piece selection)
    // ------------------------------------------------------------------

    /// Returns true if the peer has at least one piece we are missing.
    ///
    /// Mirrors the C++ `hasMissingPiece`.
    pub fn has_missing_piece(&self, peer: &Peer) -> bool {
        let num_piece = self.bitfield_man.num_piece();
        let mut peer_bitfield = vec![0u8; (num_piece + 7) / 8];
        for i in 0..num_piece {
            if peer.has_piece(i as u32) {
                bf::set_bit(&mut peer_bitfield, i);
            }
        }
        self.bitfield_man.has_missing_piece(&peer_bitfield)
    }

    /// Returns up to `min_missing_blocks` blocks worth of missing pieces
    /// the peer can provide.
    ///
    /// Mirrors the C++ multi-piece `getMissingPiece(pieces,
    /// minMissingBlocks, peer, cuid)` overload; the C++ out-parameter is
    /// returned as a `Vec` here.
    pub fn get_missing_pieces(
        &mut self,
        min_missing_blocks: usize,
        peer: &Peer,
        cuid: i64,
    ) -> Vec<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        let peer_bitfield = self.peer_bitfield_man(peer);
        self.get_missing_piece_internal(&mut pieces, min_missing_blocks, Some(&peer_bitfield), cuid);
        pieces
    }

    /// Multi-piece variant with excluded indexes.
    ///
    /// Mirrors the C++ `getMissingPiece(pieces, minMissingBlocks, peer,
    /// excludedIndexes, cuid)` overload.
    pub fn get_missing_pieces_with_excluded_indexes(
        &mut self,
        min_missing_blocks: usize,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) -> Vec<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_pieces_excluded_internal(
            &mut pieces,
            min_missing_blocks,
            peer,
            excluded_indexes,
            cuid,
        );
        pieces
    }

    /// Single-piece variant: returns the first piece from
    /// [`Self::get_missing_pieces`] or `None`.
    ///
    /// Mirrors the C++ `getMissingPiece(peer, cuid)` overload.
    pub fn get_missing_piece(&mut self, peer: &Peer, cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        let peer_bitfield = self.peer_bitfield_man(peer);
        self.get_missing_piece_internal(&mut pieces, 1, Some(&peer_bitfield), cuid);
        pieces.into_iter().next()
    }

    /// Single-piece variant with excluded indexes.
    ///
    /// Mirrors the C++ `getMissingPiece(peer, excludedIndexes, cuid)`
    /// overload.
    pub fn get_missing_piece_with_excluded_indexes(
        &mut self,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) -> Option<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_pieces_excluded_internal(&mut pieces, 1, peer, excluded_indexes, cuid);
        pieces.into_iter().next()
    }

    /// Fast-extension variant of [`Self::get_missing_pieces`].
    ///
    /// Mirrors the C++ `getMissingFastPiece(pieces, minMissingBlocks,
    /// peer, cuid)` overload.
    pub fn get_missing_fast_pieces(
        &mut self,
        min_missing_blocks: usize,
        peer: &Peer,
        cuid: i64,
    ) -> Vec<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_fast_piece_internal(&mut pieces, min_missing_blocks, peer, &[], cuid);
        pieces
    }

    /// Fast-extension multi-piece variant with excluded indexes.
    ///
    /// Mirrors the C++ `getMissingFastPiece(pieces, minMissingBlocks,
    /// peer, excludedIndexes, cuid)` overload.
    pub fn get_missing_fast_pieces_with_excluded_indexes(
        &mut self,
        min_missing_blocks: usize,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) -> Vec<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_fast_piece_internal(
            &mut pieces,
            min_missing_blocks,
            peer,
            excluded_indexes,
            cuid,
        );
        pieces
    }

    /// Fast-extension single-piece variant.
    ///
    /// Mirrors the C++ `getMissingFastPiece(peer, cuid)` overload.
    pub fn get_missing_fast_piece(&mut self, peer: &Peer, cuid: i64) -> Option<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_fast_piece_internal(&mut pieces, 1, peer, &[], cuid);
        pieces.into_iter().next()
    }

    /// Fast-extension single-piece variant with excluded indexes.
    ///
    /// Mirrors the C++ `getMissingFastPiece(peer, excludedIndexes, cuid)`
    /// overload.
    pub fn get_missing_fast_piece_with_excluded_indexes(
        &mut self,
        peer: &Peer,
        excluded_indexes: &[usize],
        cuid: i64,
    ) -> Option<Rc<RefCell<Piece>>> {
        let mut pieces = Vec::new();
        self.get_missing_fast_piece_internal(&mut pieces, 1, peer, excluded_indexes, cuid);
        pieces.into_iter().next()
    }

    // ------------------------------------------------------------------
    // Public API (general piece storage)
    // ------------------------------------------------------------------

    /// Returns true if there is at least one missing and unused piece.
    ///
    /// Mirrors the C++ `hasMissingUnusedPiece`.
    pub fn has_missing_unused_piece(&self) -> bool {
        self.bitfield_man.get_first_missing_unused_index().is_some()
    }

    /// Returns the piece at `index` that is not complete, not in use and
    /// (in selective mode) requested, checked out for `cuid`.
    ///
    /// Mirrors the C++ `getMissingPiece(index, cuid)` overload.
    pub fn get_missing_piece_by_index(
        &mut self,
        index: i64,
        cuid: i64,
    ) -> Option<Rc<RefCell<Piece>>> {
        if self.has_piece(index) || self.is_piece_used(index) {
            return None;
        }
        if self.bitfield_man.is_filter_enabled() && !self.bitfield_man.is_filter_bit_set(index as usize)
        {
            return None;
        }
        Some(self.check_out_piece(index, cuid))
    }

    /// Returns the piece at `index`, checking out a used piece if one
    /// exists, otherwise creating a fresh (untracked) piece with all blocks
    /// set when the piece is already complete.
    ///
    /// Mirrors the C++ `getPiece`. A newly instantiated piece is not added
    /// to the in-flight set (C++ comment: "it is waste of memory and there
    /// is no chance to use them later").
    pub fn get_piece(&self, index: i64) -> Option<Rc<RefCell<Piece>>> {
        // C++: if (index <= bitfieldMan_->getMaxIndex()), where
        // getMaxIndex() == blocks_ - 1 (wrapping for zero pieces).
        let max_index = self.bitfield_man.num_piece().wrapping_sub(1);
        if index < 0 || (index as usize) > max_index {
            return None;
        }
        if let Some(piece) = self.find_used_piece(index) {
            return Some(piece);
        }
        let length = self.bitfield_man.get_block_length_at(index as usize);
        let mut piece = Piece::new(index, length);
        if self.has_piece(index) {
            piece.set_all_block();
        }
        Some(Rc::new(RefCell::new(piece)))
    }

    /// Marks `piece` as complete: removes it from the in-flight set and
    /// sets its bit in the bitfield manager.
    ///
    /// Mirrors the C++ `completePiece`.
    pub fn complete_piece(&mut self, piece: &Rc<RefCell<Piece>>) {
        self.delete_used_piece(piece);
        if self.all_download_finished() {
            return;
        }
        let index = piece.borrow().get_index();
        self.bitfield_man.set_bit(index as usize);
        self.bitfield_man.unset_use_bit(index as usize);
        self.add_piece_stats(index as usize);
        if self.download_finished() {
            // C++ resets the download stop time on the DownloadContext and
            // fires the BitTorrent download-complete hook (re-open files
            // read-only, enable seed-only, notify listeners). None of those
            // are migrated in this stage, so this is intentionally empty.
        }
    }

    /// Cancels a piece request from `cuid`: removes the user, clears the
    /// use bit when no user is left, and drops the piece from the in-flight
    /// set when nothing has been downloaded for it (outside end-game mode).
    ///
    /// Mirrors the C++ `cancelPiece`.
    pub fn cancel_piece(&mut self, piece: &Rc<RefCell<Piece>>, cuid: i64) {
        piece.borrow_mut().remove_user(cuid);
        let used = piece.borrow().get_used();
        let index = piece.borrow().get_index();
        let completed_length = piece.borrow().get_completed_length();
        if !used {
            self.bitfield_man.unset_use_bit(index as usize);
        }
        if !self.end_game && completed_length == 0 {
            self.delete_used_piece(piece);
        }
    }

    /// Returns true if the piece at `index` has been downloaded.
    ///
    /// Mirrors the C++ `hasPiece`.
    pub fn has_piece(&self, index: i64) -> bool {
        self.bitfield_man.is_bit_set(index as usize)
    }

    /// Returns true if the piece at `index` is currently in use.
    ///
    /// Mirrors the C++ `isPieceUsed`.
    pub fn is_piece_used(&self, index: i64) -> bool {
        self.bitfield_man.is_use_bit_set(index as usize)
    }

    /// Returns the total download length.
    ///
    /// Mirrors the C++ `getTotalLength`.
    pub fn get_total_length(&self) -> i64 {
        self.bitfield_man.get_total_length()
    }

    /// Returns the total length covered by the file filter.
    ///
    /// Mirrors the C++ `getFilteredTotalLength`.
    pub fn get_filtered_total_length(&self) -> i64 {
        self.bitfield_man.get_filtered_total_length()
    }

    /// Returns the number of bytes downloaded so far, including partially
    /// downloaded in-flight pieces, capped at the total length.
    ///
    /// Mirrors the C++ `getCompletedLength`.
    pub fn get_completed_length(&self) -> i64 {
        let mut completed_length =
            self.bitfield_man.get_completed_length() + self.get_in_flight_piece_completed_length();
        let total_length = self.get_total_length();
        if completed_length > total_length {
            completed_length = total_length;
        }
        completed_length
    }

    /// Returns the completed length restricted to the file filter ranges.
    ///
    /// Mirrors the C++ `getFilteredCompletedLength`.
    pub fn get_filtered_completed_length(&self) -> i64 {
        self.bitfield_man.get_filtered_completed_length()
            + self.get_in_flight_piece_filtered_completed_length()
    }

    /// Enables the file filter based on which file entries are requested.
    ///
    /// Mirrors the C++ `setupFileFilter`.
    pub fn setup_file_filter(&mut self) {
        let file_entries = self.download_context.get_file_entries();
        let all_selected = file_entries.iter().all(|e| e.is_requested());
        if all_selected {
            return;
        }
        for e in file_entries {
            if e.is_requested() {
                self.bitfield_man
                    .add_filter(e.get_offset().max(0) as usize, e.get_length() as usize);
            }
        }
        self.bitfield_man.enable_filter();
    }

    /// Disables and clears the file filter.
    ///
    /// Mirrors the C++ `clearFileFilter`.
    pub fn clear_file_filter(&mut self) {
        self.bitfield_man.clear_filter();
    }

    /// Returns true if the (filtered) download is complete.
    ///
    /// Mirrors the C++ `downloadFinished`.
    pub fn download_finished(&self) -> bool {
        self.bitfield_man.is_filtered_all_bit_set()
    }

    /// Returns true if every piece has been downloaded.
    ///
    /// Mirrors the C++ `allDownloadFinished`.
    pub fn all_download_finished(&self) -> bool {
        self.bitfield_man.is_all_bit_set()
    }

    /// Returns true in selective downloading mode (file filter enabled).
    ///
    /// Mirrors the C++ `isSelectiveDownloadingMode`.
    pub fn is_selective_downloading_mode(&self) -> bool {
        self.bitfield_man.is_filter_enabled()
    }

    /// Sets the number of pieces considered "small" in end-game mode.
    ///
    /// Mirrors the C++ `setEndGamePieceNum`.
    pub fn set_end_game_piece_num(&mut self, num: usize) {
        self.end_game_piece_num = num;
    }

    /// Returns the end-game piece number.
    ///
    /// Mirrors the C++ `getEndGamePieceNum`.
    pub fn get_end_game_piece_num(&self) -> usize {
        self.end_game_piece_num
    }

    /// Returns true in end-game mode.
    ///
    /// Mirrors the C++ `isEndGame`.
    pub fn is_end_game(&self) -> bool {
        self.end_game
    }

    /// Enters end-game mode.
    ///
    /// Mirrors the C++ `enterEndGame`.
    pub fn enter_end_game(&mut self) {
        self.end_game = true;
    }

    /// Returns the block (piece) length of the piece at `index`.
    ///
    /// Mirrors the C++ `getPieceLength`.
    pub fn get_piece_length(&self, index: i64) -> i64 {
        self.bitfield_man.get_block_length_at(index as usize)
    }

    /// Marks every piece as done.
    ///
    /// Mirrors the C++ `markAllPiecesDone`.
    pub fn mark_all_pieces_done(&mut self) {
        self.bitfield_man.set_all_bit();
    }

    /// Marks pieces as done up to `length` bytes.
    ///
    /// Mirrors the C++ `markPiecesDone`: a full-length mark sets every
    /// bit; a zero mark clears everything (including the in-flight set);
    /// otherwise whole pieces are marked and the partial piece becomes an
    /// in-flight piece with the corresponding blocks completed.
    pub fn mark_pieces_done(&mut self, length: i64) {
        if length == self.bitfield_man.get_total_length() {
            self.bitfield_man.set_all_bit();
        } else if length == 0 {
            // TODO: this would go to markAllPiecesUndone() in C++.
            self.bitfield_man.clear_all_bit();
            self.used_pieces.clear();
        } else {
            let block_length = self.bitfield_man.get_block_length();
            let num_piece = length / block_length;
            if num_piece > 0 {
                self.bitfield_man.set_bit_range(0, (num_piece - 1) as usize);
            }
            let r = (length % block_length) / PIECE_BLOCK_LENGTH;
            if r > 0 {
                let mut piece = Piece::new(
                    num_piece,
                    self.bitfield_man.get_block_length_at(num_piece as usize),
                );
                for i in 0..r {
                    piece.complete_block(i);
                }
                piece.set_hash_type(&self.download_context.get_piece_hash_type());
                let rc = Rc::new(RefCell::new(piece));
                self.used_pieces.entry(num_piece).or_insert(rc);
            }
        }
    }

    /// Marks the piece at `index` as missing.
    ///
    /// Mirrors the C++ `markPieceMissing`.
    pub fn mark_piece_missing(&mut self, index: usize) {
        self.bitfield_man.unset_bit(index);
    }

    /// Adds the given pieces to the in-flight set.
    ///
    /// Mirrors the C++ `addInFlightPiece`.
    pub fn add_in_flight_piece(&mut self, pieces: Vec<Rc<RefCell<Piece>>>) {
        for piece in pieces {
            let index = piece.borrow().get_index();
            self.used_pieces.entry(index).or_insert(piece);
        }
    }

    /// Returns the number of in-flight pieces.
    ///
    /// Mirrors the C++ `countInFlightPiece`.
    pub fn count_in_flight_piece(&self) -> usize {
        self.used_pieces.len()
    }

    /// Collects the in-flight pieces.
    ///
    /// Mirrors the C++ `getInFlightPieces`.
    pub fn get_in_flight_pieces(&self) -> Vec<Rc<RefCell<Piece>>> {
        self.used_pieces.values().cloned().collect()
    }

    /// Records that the piece at `index` was downloaded.
    ///
    /// Mirrors the C++ `addPieceStats(size_t index)`.
    pub fn add_piece_stats(&mut self, index: usize) {
        self.piece_stat_man.borrow_mut().add_piece_stats_index(index);
    }

    /// Returns the first index greater than `index` whose piece is used or
    /// complete, or the piece count when there is none.
    ///
    /// Mirrors the C++ `getNextUsedIndex`.
    pub fn get_next_used_index(&self, index: usize) -> usize {
        for i in (index + 1)..self.bitfield_man.count_block() {
            if self.bitfield_man.is_use_bit_set(i) || self.bitfield_man.is_bit_set(i) {
                return i;
            }
        }
        self.bitfield_man.count_block()
    }

    /// Advertises a piece (registers a "have" entry).
    ///
    /// Mirrors the C++ `advertisePiece`.
    pub fn advertise_piece(&mut self, cuid: i64, index: usize, registered_time: Timer) {
        self.haves.push(HaveEntry {
            have_index: self.next_have_index,
            cuid,
            index,
            registered_time,
        });
        self.next_have_index += 1;
    }

    /// Collects the advertised piece indexes with a have index greater
    /// than `last_have_index`, plus the highest have index seen.
    ///
    /// Mirrors the C++ `getAdvertisedPieceIndexes`; the C++ out-parameter
    /// is returned as the first element of the tuple here.
    pub fn get_advertised_piece_indexes(&self, last_have_index: u64) -> (Vec<usize>, u64) {
        // C++: std::upper_bound over haves_ w.r.t. lastHaveIndex.
        let pos = self.haves.partition_point(|h| h.have_index <= last_have_index);
        if pos == self.haves.len() {
            return (Vec::new(), last_have_index);
        }
        let indexes: Vec<usize> = self.haves.iter().skip(pos).map(|h| h.index).collect();
        let last = self.haves.last().map_or(last_have_index, |h| h.have_index);
        (indexes, last)
    }

    /// Removes advertised pieces registered at or before `expiry`.
    ///
    /// Mirrors the C++ `removeAdvertisedPiece`.
    pub fn remove_advertised_piece(&mut self, expiry: &Timer) {
        let pos = self.haves.partition_point(|h| h.registered_time <= *expiry);
        self.haves.drain(..pos);
    }

    /// Replaces the piece selector.
    ///
    /// Mirrors the C++ `setPieceSelector`.
    pub fn set_piece_selector(&mut self, piece_selector: Box<dyn PieceSelector>) {
        self.piece_selector = piece_selector;
    }

    // ------------------------------------------------------------------
    // Disk adaptor wiring (C++ initStorage / getDiskAdaptor / setBitfield)
    // ------------------------------------------------------------------

    /// Instantiates the disk adaptor for this storage (C++ `initStorage`).
    ///
    /// A single file entry produces a [`DirectDiskAdaptor`]; anything else
    /// produces a [`MultiDiskAdaptor`]. The file is not opened here: C++
    /// callers open it afterwards with `getDiskAdaptor()->openFile()`.
    ///
    /// The C++ original also applies the `PREF_FILE_ALLOCATION` option; the
    /// migrated [`Options`] does not expose that preference yet, so the
    /// adaptor keeps its default allocation method.
    pub fn init_storage(&mut self) {
        let file_entries = self.download_context.get_file_entries().to_vec();
        if file_entries.len() == 1 {
            let mut adaptor = DirectDiskAdaptor::new();
            adaptor.set_total_length(self.download_context.get_total_length() as i64);
            adaptor.set_file_entries(file_entries);
            let path = adaptor.get_file_path().to_string();
            adaptor.set_disk_writer(Box::new(DefaultDiskWriter::new(&path)) as Box<dyn DiskWriter>);
            self.disk_adaptor = Some(AdaptorKind::Direct(Rc::new(RefCell::new(adaptor))));
        } else {
            let mut adaptor = MultiDiskAdaptor::new();
            adaptor.set_file_entries(file_entries);
            adaptor.set_piece_length(self.download_context.get_piece_length() as i64);
            self.disk_adaptor = Some(AdaptorKind::Multi(Rc::new(RefCell::new(adaptor))));
        }
    }

    /// Returns the disk adaptor created by
    /// [`init_storage`](Self::init_storage), if any (C++ `getDiskAdaptor`).
    pub fn get_disk_adaptor(&self) -> Option<Rc<RefCell<dyn DiskAdaptor>>> {
        match self.disk_adaptor.as_ref() {
            Some(AdaptorKind::Direct(adaptor)) => {
                let adaptor: Rc<RefCell<DirectDiskAdaptor>> = Rc::clone(adaptor);
                Some(adaptor)
            }
            Some(AdaptorKind::Multi(adaptor)) => {
                let adaptor: Rc<RefCell<MultiDiskAdaptor>> = Rc::clone(adaptor);
                Some(adaptor)
            }
            None => None,
        }
    }

    /// Enables read-only mode on the disk adaptor (C++
    /// `getDiskAdaptor()->enableReadOnly()`).
    pub fn enable_read_only(&mut self) {
        match self.disk_adaptor.as_mut() {
            Some(AdaptorKind::Direct(adaptor)) => adaptor.borrow_mut().enable_read_only(),
            Some(AdaptorKind::Multi(adaptor)) => adaptor.borrow_mut().enable_read_only(),
            None => {}
        }
    }

    /// Opens the disk adaptor's file, creating it if necessary (C++
    /// `getDiskAdaptor()->openFile()`).
    pub fn open_file(&mut self) -> std::io::Result<()> {
        match self.disk_adaptor.as_mut() {
            Some(AdaptorKind::Direct(adaptor)) => adaptor.borrow_mut().open_file(),
            Some(AdaptorKind::Multi(adaptor)) => adaptor.borrow_mut().open_file(),
            None => Ok(()),
        }
    }

    /// Opens the disk adaptor's file, requiring it to exist (C++
    /// `getDiskAdaptor()->openExistingFile()`).
    pub fn open_existing_file(&mut self) -> std::io::Result<()> {
        match self.disk_adaptor.as_mut() {
            Some(AdaptorKind::Direct(adaptor)) => adaptor.borrow_mut().open_existing_file(),
            Some(AdaptorKind::Multi(adaptor)) => adaptor.borrow_mut().open_existing_file(),
            None => Ok(()),
        }
    }

    /// Closes the disk adaptor's file (C++
    /// `getDiskAdaptor()->closeFile()`).
    pub fn close_file(&mut self) -> std::io::Result<()> {
        match self.disk_adaptor.as_mut() {
            Some(AdaptorKind::Direct(adaptor)) => adaptor.borrow_mut().close_file(),
            Some(AdaptorKind::Multi(adaptor)) => adaptor.borrow_mut().close_file(),
            None => Ok(()),
        }
    }

    /// Replaces the piece bitfield and records the newly seen pieces in the
    /// piece statistics (C++ `setBitfield`).
    ///
    /// C++ copies `bitfield_length` bytes into the bitfield manager; the
    /// migrated [`BitfieldMan`] has no setter, so the bits are replayed one by
    /// one with the same MSB-first ordering.
    pub fn set_bitfield(&mut self, bitfield: &[u8], bitfield_length: usize) {
        let nbits = self.bitfield_man.num_piece();
        self.bitfield_man.clear_all_bit();
        self.bitfield_man.clear_all_use_bit();
        for i in 0..nbits {
            if i / 8 < bitfield.len() && i / 8 < bitfield_length && bf::test(bitfield, nbits, i) {
                self.bitfield_man.set_bit(i);
            }
        }
        self.piece_stat_man
            .borrow_mut()
            .add_piece_stats_bitfield(bitfield, bitfield_length);
    }
}

impl crate::iteratable_validator::IteratablePieceStorage for DefaultPieceStorage {
    fn read_data_drop_cache(
        &mut self,
        buf: &mut [u8],
        offset: i64,
    ) -> Result<usize, std::io::Error> {
        match self.disk_adaptor.as_ref() {
            Some(AdaptorKind::Direct(adaptor)) => adaptor.borrow_mut().read_data(buf, offset),
            Some(AdaptorKind::Multi(adaptor)) => adaptor.borrow_mut().read_data(buf, offset),
            // Without an adaptor there is nothing to read; report EOF.
            None => Ok(0),
        }
    }

    fn mark_all_pieces_done(&mut self) {
        DefaultPieceStorage::mark_all_pieces_done(self);
    }

    fn set_bitfield(&mut self, bitfield: &[u8], bitfield_length: usize) {
        DefaultPieceStorage::set_bitfield(self, bitfield, bitfield_length);
    }
}