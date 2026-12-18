//! Migrated from aria2 `Peer.h` / `Peer.cc`.
//!
//! A BitTorrent peer: the remote endpoint plus its per-session resource
//! (see [`PeerSessionResource`]).

use crate::bittorrent::peer_session_resource::PeerSessionResource;

/// BitTorrent peer information.
#[derive(Debug)]
pub struct Peer {
    ip: String,
    port: u16,
    peer_id: String,
    /// True when the peer has every piece of the torrent.
    seeder: bool,
    /// The per-peer session resource, allocated by
    /// [`Peer::allocate_session_resource`].
    res: Option<PeerSessionResource>,
}

impl Peer {
    /// Creates a new peer.
    ///
    /// Mirrors the C++ `Peer(std::string ipaddr, uint16_t port)` constructor.
    pub fn new(ip: &str, port: u16) -> Self {
        Self {
            ip: ip.to_string(),
            port,
            peer_id: String::new(),
            seeder: false,
            res: None,
        }
    }

    /// Returns the IP address of the peer.
    pub fn get_ip(&self) -> &str {
        &self.ip
    }

    /// Returns the TCP port of the peer.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns the peer id.
    pub fn get_peer_id(&self) -> &str {
        &self.peer_id
    }

    /// Sets the peer id.
    pub fn set_peer_id(&mut self, peer_id: &str) {
        self.peer_id = peer_id.to_string();
    }

    /// Returns true iff the session resource has been allocated.
    ///
    /// Mirrors the C++ `isActive`.
    pub fn is_active(&self) -> bool {
        self.res.is_some()
    }

    /// Allocates the session resource.
    ///
    /// Mirrors the C++ `allocateSessionResource(int32_t pieceLength,
    /// int64_t totalLength)`.
    pub fn allocate_session_resource(&mut self, chunk_length: usize, total_length: usize) {
        self.res = Some(PeerSessionResource::new(chunk_length, total_length));
        self.update_seeder();
    }

    /// Releases the session resource.
    pub fn release_session_resource(&mut self) {
        self.res = None;
        self.seeder = false;
    }

    /// Recomputes the seeder flag from the session resource bitfield.
    ///
    /// Mirrors the C++ private `updateSeeder`.
    fn update_seeder(&mut self) {
        if let Some(res) = &self.res {
            self.seeder = res.has_all_pieces();
        }
    }

    /// Returns true when the peer has every piece (is a seeder).
    pub fn is_seeder(&self) -> bool {
        self.seeder
    }

    /// localhost is choking this peer.
    pub fn am_choking(&self) -> bool {
        self.res.as_ref().map_or(true, |r| r.am_choking())
    }

    /// Sets whether localhost is choking this peer.
    pub fn am_choking_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_am_choking(b);
        }
    }

    /// localhost is interested in this peer.
    pub fn am_interested(&self) -> bool {
        self.res.as_ref().map_or(false, |r| r.am_interested())
    }

    /// Sets whether localhost is interested in this peer.
    pub fn am_interested_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_am_interested(b);
        }
    }

    /// this peer is choking localhost.
    pub fn peer_choking(&self) -> bool {
        self.res.as_ref().map_or(true, |r| r.peer_choking())
    }

    /// Sets whether this peer is choking localhost.
    pub fn peer_choking_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_peer_choking(b);
        }
    }

    /// this peer is interested in localhost.
    pub fn peer_interested(&self) -> bool {
        self.res.as_ref().map_or(false, |r| r.peer_interested())
    }

    /// Sets whether this peer is interested in localhost.
    pub fn peer_interested_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_peer_interested(b);
        }
    }

    /// this peer should be choked.
    pub fn choking_required(&self) -> bool {
        self.res.as_ref().map_or(true, |r| r.choking_required())
    }

    /// Sets whether choking this peer is requested.
    pub fn choking_required_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_choking_required(b);
        }
    }

    /// this peer is eligible for unchoking optionally.
    pub fn opt_unchoking(&self) -> bool {
        self.res.as_ref().map_or(false, |r| r.opt_unchoking())
    }

    /// Sets whether this peer is eligible for optional unchoking.
    pub fn opt_unchoking_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_opt_unchoking(b);
        }
    }

    /// Returns true when this peer should be choked.
    pub fn should_be_choking(&self) -> bool {
        self.res.as_ref().map_or(true, |r| r.should_be_choking())
    }

    /// this peer is snubbing.
    pub fn snubbing(&self) -> bool {
        self.res.as_ref().map_or(false, |r| r.snubbing())
    }

    /// Sets the snubbing state.
    pub fn snubbing_set(&mut self, b: bool) {
        if let Some(res) = &mut self.res {
            res.set_snubbing(b);
        }
    }

    /// Adds `bytes` to the uploaded length counter.
    pub fn update_upload_length(&mut self, bytes: i64) {
        if let Some(res) = &mut self.res {
            res.update_upload_length(bytes);
        }
    }

    /// Adds `bytes` to the downloaded length counter.
    pub fn update_download(&mut self, bytes: i64) {
        if let Some(res) = &mut self.res {
            res.update_download(bytes);
        }
    }

    /// Returns the number of bytes uploaded to the remote host.
    pub fn session_upload_length(&self) -> i64 {
        self.res.as_ref().map_or(0, |r| r.upload_length())
    }

    /// Returns the number of bytes downloaded from the remote host.
    pub fn session_download_length(&self) -> i64 {
        self.res.as_ref().map_or(0, |r| r.download_length())
    }

    /// Marks every piece as owned by the peer (seeds the whole torrent).
    ///
    /// Mirrors the C++ `setAllBitfield`.
    pub fn set_all_bitfield(&mut self) {
        if let Some(res) = &mut self.res {
            res.mark_seeder();
        }
        self.update_seeder();
    }

    /// Sets or clears the bit at `index`.
    ///
    /// `operation` == 1 sets the bit, `operation` == 0 clears it. Mirrors
    /// the C++ `updateBitfield(size_t index, int operation)`.
    pub fn update_bitfield(&mut self, index: u32, operation: i32) {
        if let Some(res) = &mut self.res {
            res.update_bitfield(index as usize, operation);
        }
        self.update_seeder();
    }

    /// Returns true when the peer has the piece at `index`.
    pub fn has_piece(&self, index: u32) -> bool {
        self.res
            .as_ref()
            .map_or(false, |r| r.has_piece(index as usize))
    }

    /// Sets the peer's bitfield from `bitfield`.
    ///
    /// Mirrors the C++ `Peer::setBitfield`, which delegates to
    /// `PeerSessionResource::setBitfield` and refreshes the seeder flag.
    pub fn set_bitfield(&mut self, bitfield: &[u8]) {
        if let Some(res) = &mut self.res {
            res.set_bitfield(bitfield);
        }
        self.update_seeder();
    }

    /// Returns the peer's bitfield as bytes.
    ///
    /// Mirrors the C++ `Peer::getBitfield`.
    pub fn get_bitfield(&self) -> Vec<u8> {
        self.res.as_ref().map_or_else(Vec::new, |r| r.get_bitfield())
    }

    /// Returns the peer's bitfield length in bytes.
    ///
    /// Mirrors the C++ `Peer::getBitfieldLength`.
    pub fn get_bitfield_length(&self) -> usize {
        self.res.as_ref().map_or(0, |r| r.get_bitfield_length())
    }

    /// Enables or disables the fast extension.
    pub fn set_fast_extension_enabled(&mut self, enabled: bool) {
        if let Some(res) = &mut self.res {
            res.set_fast_extension_enabled(enabled);
        }
    }

    /// Returns true when the fast extension is enabled.
    pub fn fast_extension_enabled(&self) -> bool {
        self.res
            .as_ref()
            .map_or(false, |r| r.fast_extension_enabled())
    }

    /// Adds an index to the fast set a peer has sent to localhost.
    pub fn add_peer_allowed_index(&mut self, index: i64) {
        if let Some(res) = &mut self.res {
            res.add_peer_allowed_index(index);
        }
    }

    /// Returns true when `index` is in the peer allowed index set.
    pub fn is_in_peer_allowed_index_set(&self, index: i64) -> bool {
        self.res
            .as_ref()
            .map_or(false, |r| r.peer_allowed_index_set_contains(index))
    }

    /// Adds an index to the fast set localhost has sent to a peer.
    pub fn add_am_allowed_index(&mut self, index: i64) {
        if let Some(res) = &mut self.res {
            res.add_am_allowed_index(index);
        }
    }

    /// Returns true when `index` is in the am allowed index set.
    pub fn is_in_am_allowed_index_set(&self, index: i64) -> bool {
        self.res
            .as_ref()
            .map_or(false, |r| r.am_allowed_index_set_contains(index))
    }

    /// Enables or disables extended messaging.
    pub fn set_extended_messaging_enabled(&mut self, enabled: bool) {
        if let Some(res) = &mut self.res {
            res.set_extended_messaging_enabled(enabled);
        }
    }

    /// Returns true when extended messaging is enabled.
    pub fn is_extended_messaging_enabled(&self) -> bool {
        self.res
            .as_ref()
            .map_or(false, |r| r.extended_messaging_enabled())
    }
}
