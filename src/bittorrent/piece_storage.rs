//! Piece storage for BitTorrent downloads.
//!
//! Mirrors the C++ test `MockPieceStorage` (test/MockPieceStorage.h): a
//! minimal piece storage used by the message tests, tracking whether the
//! download has finished.

use std::collections::HashSet;

pub use crate::default_piece_storage::DefaultPieceStorage;

/// Mock piece storage for testing.
///
/// Mirrors the C++ `MockPieceStorage` (test/MockPieceStorage.h). Only the
/// state required by the migrated message tests is kept.
#[derive(Debug, Default)]
pub struct MockPieceStorage {
    download_finished: bool,
    /// Piece indices reported as available by [`MockPieceStorage::has_piece`].
    ///
    /// Stands in for the C++ test subclass `MockPieceStorage2`, whose
    /// `hasPiece` override returns `index == 1`.
    available_pieces: HashSet<u32>,
}

impl MockPieceStorage {
    /// Creates a new mock piece storage.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true when the download has finished.
    ///
    /// Mirrors the C++ `MockPieceStorage::downloadFinished`.
    pub fn download_finished(&self) -> bool {
        self.download_finished
    }

    /// Sets whether the download has finished.
    ///
    /// Mirrors the C++ `MockPieceStorage::setDownloadFinished`.
    pub fn set_download_finished(&mut self, finished: bool) {
        self.download_finished = finished;
    }

    /// Records statistics for the piece at `index`.
    ///
    /// Mirrors the C++ `MockPieceStorage::addPieceStats`; the mock does
    /// not track statistics, so this is a no-op.
    pub fn add_piece_stats(&mut self, _index: u32) {}

    /// Marks the piece at `index` as available.
    ///
    /// Test support for the C++ `MockPieceStorage2::hasPiece` override.
    pub fn add_available_piece(&mut self, index: u32) {
        self.available_pieces.insert(index);
    }

    /// Returns true when the piece at `index` is available.
    ///
    /// Mirrors the C++ `MockPieceStorage::hasPiece` (false unless a test
    /// marks the piece available via [`MockPieceStorage::add_available_piece`]).
    pub fn has_piece(&self, index: u32) -> bool {
        self.available_pieces.contains(&index)
    }

    /// Records statistics for the bits in `new_bitfield` against the old
    /// bitfield.
    ///
    /// Mirrors the C++ `MockPieceStorage::updatePieceStats`; the mock does
    /// not track statistics, so this is a no-op.
    pub fn update_piece_stats(&mut self, _new_bitfield: &[u8], _old_bitfield: &[u8]) {}
}
