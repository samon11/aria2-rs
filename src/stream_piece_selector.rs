//! Migrated from aria2 `StreamPieceSelector.h`.
//!
//! Piece selection for HTTP/FTP downloads. For BitTorrent downloads the
//! [`PieceSelector`](crate::piece_selector::PieceSelector) interface is used
//! instead; see [`DefaultPieceStorage`](crate::default_piece_storage).

/// Selects the piece to download next for a stream (HTTP/FTP) download.
///
/// Mirrors the C++ `StreamPieceSelector` interface.
pub trait StreamPieceSelector {
    /// Selects the next piece index.
    ///
    /// `ignore_bitfield` holds `length` bytes; the number of bits it describes
    /// must match the number of blocks in the underlying
    /// [`BitfieldMan`](crate::bitfield_man::BitfieldMan). Pieces whose bits are
    /// set in it are never selected.
    ///
    /// `min_split_size` is an advisory hint for derived classes: they should
    /// avoid selecting a piece whose distance to the already selected piece is
    /// smaller than `min_split_size`.
    ///
    /// The C++ out-parameter `index` is returned as `Some(index)`, or `None`
    /// when no piece could be selected.
    fn select(
        &mut self,
        min_split_size: usize,
        ignore_bitfield: &[u8],
        length: usize,
    ) -> Option<usize>;

    /// Called when the initial bitfield was fixed. Derived classes use it to
    /// optimize the selection with knowledge of the initial bitfield.
    fn on_bitfield_init(&mut self);
}
