//! Migrated from aria2 `PeerSessionResource.h` / `PeerSessionResource.cc`.
//!
//! Holds the per-peer session state: the bitfield of pieces the peer has,
//! the fast-extension allowed index sets, the extension message registry
//! and the connection flags (choking / interested states).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageDispatcher;

/// Keys of the BitTorrent extensions aria2 supports (BEP 10).
///
/// Mirrors the C++ `ExtensionMessageRegistry::InterestingExtension` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtensionMessageRegistry {
    /// The `ut_metadata` extension.
    UtMetadata = 0,
    /// The `ut_pex` extension.
    UtPex = 1,
    /// The number of supported extensions.
    MaxExtension = 2,
}

/// Names of the supported extensions, indexed by
/// [`ExtensionMessageRegistry`].
///
/// Mirrors the C++ `EXTENSION_NAMES` table.
const EXTENSION_NAMES: [&str; 2] = ["ut_metadata", "ut_pex"];

/// Per-peer session resource.
///
/// Mirrors the C++ `PeerSessionResource` class. The piece bitfield is kept
/// as a simple `Vec<bool>` (one entry per piece) instead of the C++
/// `BitfieldMan`, which is sufficient for the state accessors migrated so
/// far.
pub struct PeerSessionResource {
    chunk_length: usize,
    total_length: usize,
    /// One entry per piece; `true` when the peer has the piece.
    pieces: Vec<bool>,
    /// Fast index set which a peer has sent to localhost.
    peer_allowed_index_set: HashSet<i64>,
    /// Fast index set which localhost has sent to a peer.
    am_allowed_index_set: HashSet<i64>,
    /// Mapping from extension key to message id (0 means unset).
    extensions: [u8; 2],
    upload_length: i64,
    download_length: i64,
    /// localhost is choking this peer.
    am_choking: bool,
    /// localhost is interested in this peer.
    am_interested: bool,
    /// this peer is choking localhost.
    peer_choking: bool,
    /// this peer is interested in localhost.
    peer_interested: bool,
    /// choking this peer is requested.
    choking_required: bool,
    /// this peer is eligible for *optional* unchoking.
    opt_unchoking: bool,
    /// this peer is snubbing.
    snubbing: bool,
    fast_extension_enabled: bool,
    extended_messaging_enabled: bool,
    /// The message dispatcher for this peer (C++
    /// `PeerSessionResource::btMessageDispatcher_`).
    bt_message_dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
}

// Manual Debug impl: the dispatcher field holds a `dyn` trait object which
// is not Debug (C++ keeps a raw pointer there and prints nothing).
impl std::fmt::Debug for PeerSessionResource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeerSessionResource")
            .field("chunk_length", &self.chunk_length)
            .field("total_length", &self.total_length)
            .field("upload_length", &self.upload_length)
            .field("download_length", &self.download_length)
            .field("am_choking", &self.am_choking)
            .field("am_interested", &self.am_interested)
            .field("peer_choking", &self.peer_choking)
            .field("peer_interested", &self.peer_interested)
            .field("choking_required", &self.choking_required)
            .field("opt_unchoking", &self.opt_unchoking)
            .field("snubbing", &self.snubbing)
            .field("fast_extension_enabled", &self.fast_extension_enabled)
            .field(
                "extended_messaging_enabled",
                &self.extended_messaging_enabled,
            )
            .field(
                "has_bt_message_dispatcher",
                &self.bt_message_dispatcher.is_some(),
            )
            .finish()
    }
}

impl PeerSessionResource {
    /// Creates a new session resource for a torrent with the given piece
    /// (chunk) length and total length.
    ///
    /// Mirrors the C++ `PeerSessionResource(int32_t pieceLength, int64_t
    /// totalLength)` constructor.
    pub fn new(chunk_length: usize, total_length: usize) -> Self {
        let num_pieces = if chunk_length > 0 {
            (total_length + chunk_length - 1) / chunk_length
        } else {
            0
        };
        Self {
            chunk_length,
            total_length,
            pieces: vec![false; num_pieces],
            peer_allowed_index_set: HashSet::new(),
            am_allowed_index_set: HashSet::new(),
            extensions: [0; 2],
            upload_length: 0,
            download_length: 0,
            am_choking: true,
            am_interested: false,
            peer_choking: true,
            peer_interested: false,
            choking_required: true,
            opt_unchoking: false,
            snubbing: false,
            fast_extension_enabled: false,
            extended_messaging_enabled: false,
            bt_message_dispatcher: None,
        }
    }

    /// Sets the message dispatcher for this peer.
    ///
    /// Mirrors the C++ `PeerSessionResource::setBtMessageDispatcher`.
    pub fn set_bt_message_dispatcher(
        &mut self,
        dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>,
    ) {
        self.bt_message_dispatcher = Some(dispatcher);
    }

    /// Returns the number of outstanding upload requests via the dispatcher.
    ///
    /// Mirrors the C++ `PeerSessionResource::countOutstandingUpload`.
    /// Returns 0 when no dispatcher is set (Rust never null-dereferences).
    pub fn count_outstanding_upload(&self) -> usize {
        match &self.bt_message_dispatcher {
            Some(d) => d.borrow().count_outstanding_upload(),
            None => 0,
        }
    }

    /// Returns the piece (chunk) length.
    pub fn chunk_length(&self) -> usize {
        self.chunk_length
    }

    /// Returns the total length.
    pub fn total_length(&self) -> usize {
        self.total_length
    }

    /// localhost is choking this peer.
    pub fn am_choking(&self) -> bool {
        self.am_choking
    }

    /// Sets whether localhost is choking this peer.
    pub fn set_am_choking(&mut self, b: bool) {
        self.am_choking = b;
    }

    /// localhost is interested in this peer.
    pub fn am_interested(&self) -> bool {
        self.am_interested
    }

    /// Sets whether localhost is interested in this peer.
    pub fn set_am_interested(&mut self, b: bool) {
        self.am_interested = b;
    }

    /// this peer is choking localhost.
    pub fn peer_choking(&self) -> bool {
        self.peer_choking
    }

    /// Sets whether this peer is choking localhost.
    pub fn set_peer_choking(&mut self, b: bool) {
        self.peer_choking = b;
    }

    /// this peer is interested in localhost.
    pub fn peer_interested(&self) -> bool {
        self.peer_interested
    }

    /// Sets whether this peer is interested in localhost.
    pub fn set_peer_interested(&mut self, b: bool) {
        self.peer_interested = b;
    }

    /// this peer should be choked.
    pub fn choking_required(&self) -> bool {
        self.choking_required
    }

    /// Sets whether choking this peer is requested.
    pub fn set_choking_required(&mut self, b: bool) {
        self.choking_required = b;
    }

    /// this peer is eligible for unchoking optionally.
    pub fn opt_unchoking(&self) -> bool {
        self.opt_unchoking
    }

    /// Sets whether this peer is eligible for optional unchoking.
    pub fn set_opt_unchoking(&mut self, b: bool) {
        self.opt_unchoking = b;
    }

    /// Returns true when this peer should be choked.
    ///
    /// Mirrors the C++ `shouldBeChoking`: choking is required unless the
    /// peer is eligible for optional unchoking.
    pub fn should_be_choking(&self) -> bool {
        self.choking_required && !self.opt_unchoking
    }

    /// this peer is snubbing.
    pub fn snubbing(&self) -> bool {
        self.snubbing
    }

    /// Sets the snubbing state.
    ///
    /// Mirrors the C++ `snubbing(bool)`: marking a peer as snubbing also
    /// marks choking as required and disables optional unchoking.
    pub fn set_snubbing(&mut self, b: bool) {
        self.snubbing = b;
        if self.snubbing {
            self.choking_required = true;
            self.opt_unchoking = false;
        }
    }

    /// Returns true when the peer has all pieces.
    pub fn has_all_pieces(&self) -> bool {
        self.pieces.iter().all(|&b| b)
    }

    /// Sets the per-piece flags from `bitfield`.
    ///
    /// Mirrors the C++ `PeerSessionResource::setBitfield`, which delegates to
    /// `BitfieldMan::setBitfield`: the bitfield is only applied when its
    /// length exactly matches the expected length `(numPieces + 7) / 8`.
    /// Bits beyond the last piece are ignored.
    pub fn set_bitfield(&mut self, bitfield: &[u8]) {
        let expected_len = (self.pieces.len() + 7) / 8;
        if expected_len == 0 || bitfield.len() != expected_len {
            return;
        }
        for piece in self.pieces.iter_mut() {
            *piece = false;
        }
        for (i, &byte) in bitfield.iter().enumerate() {
            for j in 0..8 {
                let index = i * 8 + j;
                if index >= self.pieces.len() {
                    break;
                }
                if byte & (0x80 >> j) != 0 {
                    self.pieces[index] = true;
                }
            }
        }
    }

    /// Returns the bitfield of pieces the peer has, as bytes.
    ///
    /// Mirrors the C++ `PeerSessionResource::getBitfield` (which delegates to
    /// `BitfieldMan::getBitfield`). The bytes are rebuilt from the per-piece
    /// flags; unused trailing bits are zero.
    pub fn get_bitfield(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; (self.pieces.len() + 7) / 8];
        for (i, &piece) in self.pieces.iter().enumerate() {
            if piece {
                bytes[i / 8] |= 0x80 >> (i % 8);
            }
        }
        bytes
    }

    /// Returns the bitfield length in bytes.
    ///
    /// Mirrors the C++ `PeerSessionResource::getBitfieldLength`.
    pub fn get_bitfield_length(&self) -> usize {
        (self.pieces.len() + 7) / 8
    }

    /// Sets or clears the bit at `index`.
    ///
    /// `operation` == 1 sets the bit, `operation` == 0 clears it. Mirrors
    /// the C++ `updateBitfield(size_t index, int operation)`.
    pub fn update_bitfield(&mut self, index: usize, operation: i32) {
        if index >= self.pieces.len() {
            return;
        }
        match operation {
            1 => self.pieces[index] = true,
            0 => self.pieces[index] = false,
            _ => {}
        }
    }

    /// Returns true when the peer has the piece at `index`.
    pub fn has_piece(&self, index: usize) -> bool {
        self.pieces.get(index).copied().unwrap_or(false)
    }

    /// Marks the peer as a seeder by setting every bit.
    pub fn mark_seeder(&mut self) {
        for piece in self.pieces.iter_mut() {
            *piece = true;
        }
    }

    /// Returns true when the fast extension is enabled.
    pub fn fast_extension_enabled(&self) -> bool {
        self.fast_extension_enabled
    }

    /// Enables or disables the fast extension.
    pub fn set_fast_extension_enabled(&mut self, b: bool) {
        self.fast_extension_enabled = b;
    }

    /// Adds an index to the fast set a peer has sent to localhost.
    pub fn add_peer_allowed_index(&mut self, index: i64) {
        self.peer_allowed_index_set.insert(index);
    }

    /// Returns true when `index` is in the peer allowed index set.
    pub fn peer_allowed_index_set_contains(&self, index: i64) -> bool {
        self.peer_allowed_index_set.contains(&index)
    }

    /// Adds an index to the fast set localhost has sent to a peer.
    pub fn add_am_allowed_index(&mut self, index: i64) {
        self.am_allowed_index_set.insert(index);
    }

    /// Returns true when `index` is in the am allowed index set.
    pub fn am_allowed_index_set_contains(&self, index: i64) -> bool {
        self.am_allowed_index_set.contains(&index)
    }

    /// Returns true when extended messaging is enabled.
    pub fn extended_messaging_enabled(&self) -> bool {
        self.extended_messaging_enabled
    }

    /// Enables or disables extended messaging.
    pub fn set_extended_messaging_enabled(&mut self, b: bool) {
        self.extended_messaging_enabled = b;
    }

    /// Registers the message id used for the given extension.
    ///
    /// Mirrors the C++ `addExtension(int key, uint8_t id)`.
    pub fn add_extension(&mut self, key: ExtensionMessageRegistry, id: u8) {
        self.extensions[key as usize] = id;
    }

    /// Returns the message id associated with the given extension key.
    ///
    /// Mirrors the C++ `getExtensionMessageID(int key)`. Returns 0 when
    /// no id has been registered.
    pub fn get_extension_message_id(&self, key: ExtensionMessageRegistry) -> u8 {
        self.extensions[key as usize]
    }

    /// Returns the extension name associated with the given message id.
    ///
    /// Mirrors the C++ `getExtensionName(uint8_t id)`. Returns `None` for
    /// id 0 and for unknown ids.
    pub fn get_extension_name(&self, id: u8) -> Option<&'static str> {
        if id == 0 {
            return None;
        }
        for (i, &ext_id) in self.extensions.iter().enumerate() {
            if ext_id == id {
                return Some(EXTENSION_NAMES[i]);
            }
        }
        None
    }

    /// Returns the number of bytes uploaded to the remote host.
    pub fn upload_length(&self) -> i64 {
        self.upload_length
    }

    /// Adds `bytes` to the uploaded length counter.
    pub fn update_upload_length(&mut self, bytes: i64) {
        self.upload_length += bytes;
    }

    /// Returns the number of bytes downloaded from the remote host.
    pub fn download_length(&self) -> i64 {
        self.download_length
    }

    /// Adds `bytes` to the downloaded length counter.
    pub fn update_download(&mut self, bytes: i64) {
        self.download_length += bytes;
    }
}
