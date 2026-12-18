//! uTorrent Peer Exchange (ut_pex) extension message.
//!
//! Migrated from aria2 `UTPexExtensionMessage.h` / `UTPexExtensionMessage.cc`.
//!
//! The message carries two lists of compact peers: "fresh" peers recently
//! discovered by the remote peer and "dropped" peers it has disconnected
//! from. Both IPv4 (`added`, `dropped`) and IPv6 (`added6`, `dropped6`)
//! compact forms are supported, with an optional seeder flag string
//! (`added.f`, `added6.f`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::bittorrent::bencode::{decode, Bencode};
use crate::bittorrent::bt_extended_message::ExtensionMessage;
use crate::bittorrent::helper::{pack_compact, unpack_compact};

/// The canonical extension name.
pub const EXTENSION_NAME: &str = "ut_pex";

/// Default maximum number of fresh peers (sum of IPv4 and IPv6).
///
/// Mirrors the C++ `DEFAULT_MAX_FRESH_PEER`.
pub const DEFAULT_MAX_FRESH_PEER: usize = 50;

/// Default maximum number of dropped peers (sum of IPv4 and IPv6).
///
/// Mirrors the C++ `DEFAULT_MAX_DROPPED_PEER`.
pub const DEFAULT_MAX_DROPPED_PEER: usize = 50;

/// A peer advertised through peer exchange.
///
/// This is the subset of the C++ `Peer` state that ut_pex cares about:
/// address family/port, seeder flag, whether the peer is inbound (cannot be
/// re-advertised), and the first-contact / drop-start timestamps used to
/// filter stale advertisements.
#[derive(Debug, Clone)]
pub struct PexPeer {
    address: String,
    port: u16,
    seeder: bool,
    incoming: bool,
    first_contact_time: Instant,
    /// `None` until [`PexPeer::start_drop`] is called; mirrors the C++
    /// `dropStartTime_` initialized to `Timer::zero()`.
    drop_start_time: Option<Instant>,
}

impl PexPeer {
    /// Creates a new outbound (connectable) peer first contacted now.
    pub fn new(address: &str, port: u16) -> Self {
        Self {
            address: address.to_string(),
            port,
            seeder: false,
            incoming: false,
            first_contact_time: Instant::now(),
            drop_start_time: None,
        }
    }

    /// Creates a new inbound peer first contacted now. Inbound peers must
    /// not be advertised back to other peers.
    pub fn new_incoming(address: &str, port: u16) -> Self {
        Self {
            incoming: true,
            ..Self::new(address, port)
        }
    }

    /// Returns the IP address of the peer.
    pub fn get_ip_address(&self) -> &str {
        &self.address
    }

    /// Returns the port of the peer.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns true when the peer has every piece.
    pub fn is_seeder(&self) -> bool {
        self.seeder
    }

    /// Marks the peer as a seeder (or not).
    pub fn set_seeder(&mut self, seeder: bool) {
        self.seeder = seeder;
    }

    /// Returns true when this peer is inbound and must not be advertised.
    pub fn is_incoming_peer(&self) -> bool {
        self.incoming
    }

    /// Overrides the first-contact time (used to simulate stale peers).
    pub fn set_first_contact_time(&mut self, time: Instant) {
        self.first_contact_time = time;
    }

    /// Returns the first-contact time.
    pub fn get_first_contact_time(&self) -> Instant {
        self.first_contact_time
    }

    /// Marks this peer as gracefully disconnected now.
    ///
    /// Mirrors the C++ `startDrop`.
    pub fn start_drop(&mut self) {
        self.drop_start_time = Some(Instant::now());
    }

    /// Returns true when the address parses as IPv6.
    pub fn is_ipv6(&self) -> bool {
        self.address.parse::<std::net::Ipv6Addr>().is_ok()
    }
}

/// Peer storage operations required by peer exchange.
///
/// Mirrors the `PeerStorage::addPeer` calls made by the C++
/// `doReceivedAction`; peers are delivered one at a time.
pub trait PexPeerStorage {
    /// Adds a peer discovered through peer exchange.
    fn add_peer(&mut self, peer: &PexPeer);
}

/// Compact peer list split by address family:
/// `(ipv4_addrs, ipv4_flags, ipv6_addrs, ipv6_flags)`.
type CompactPeerPair = (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>);

fn create_compact_peer_list_and_flag(peers: &[PexPeer]) -> CompactPeerPair {
    let mut addr4 = Vec::new();
    let mut flag4 = Vec::new();
    let mut addr6 = Vec::new();
    let mut flag6 = Vec::new();
    let mut compact = [0u8; 18];
    for peer in peers {
        let compactlen = pack_compact(&mut compact, &peer.address, peer.port);
        let flag = if peer.is_seeder() { 0x02u8 } else { 0x00u8 };
        if compactlen == 6 {
            addr4.extend_from_slice(&compact[..6]);
            flag4.push(flag);
        } else if compactlen == 18 {
            addr6.extend_from_slice(&compact[..18]);
            flag6.push(flag);
        }
    }
    (addr4, flag4, addr6, flag6)
}

/// uTorrent Peer Exchange extension message.
pub struct UTPexExtensionMessage {
    extension_message_id: u8,
    fresh_peers: Vec<PexPeer>,
    dropped_peers: Vec<PexPeer>,
    peer_storage: Option<Rc<RefCell<dyn PexPeerStorage>>>,
    interval: Duration,
    max_fresh_peer: usize,
    max_dropped_peer: usize,
}

impl std::fmt::Debug for UTPexExtensionMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UTPexExtensionMessage")
            .field("extension_message_id", &self.extension_message_id)
            .field("fresh_peers", &self.fresh_peers.len())
            .field("dropped_peers", &self.dropped_peers.len())
            .field("peer_storage", &self.peer_storage.is_some())
            .finish()
    }
}

impl UTPexExtensionMessage {
    /// Creates a message for the given extension message ID.
    pub fn new(extension_message_id: u8) -> Self {
        Self {
            extension_message_id,
            fresh_peers: Vec::new(),
            dropped_peers: Vec::new(),
            peer_storage: None,
            interval: Duration::from_secs(60), // DEFAULT_INTERVAL = 1_min
            max_fresh_peer: DEFAULT_MAX_FRESH_PEER,
            max_dropped_peer: DEFAULT_MAX_DROPPED_PEER,
        }
    }

    /// Returns the canonical extension name.
    ///
    /// Mirrors the C++ `getExtensionName`.
    pub fn get_extension_name(&self) -> &'static str {
        EXTENSION_NAME
    }

    /// Appends `peer` to the fresh peer list.
    ///
    /// Returns false when the peer is inbound or its first contact is older
    /// than the advertisement interval.
    ///
    /// Mirrors the C++ `addFreshPeer`.
    pub fn add_fresh_peer(&mut self, peer: &PexPeer) -> bool {
        if !peer.is_incoming_peer()
            && peer.get_first_contact_time().elapsed() < self.interval
        {
            self.fresh_peers.push(peer.clone());
            true
        } else {
            false
        }
    }

    /// Returns the fresh peers.
    ///
    /// Mirrors the C++ `getFreshPeers`.
    pub fn get_fresh_peers(&self) -> &[PexPeer] {
        &self.fresh_peers
    }

    /// Returns true when the fresh peer list has reached its limit.
    ///
    /// Mirrors the C++ `freshPeersAreFull`.
    pub fn fresh_peers_are_full(&self) -> bool {
        self.fresh_peers.len() >= self.max_fresh_peer
    }

    /// Appends `peer` to the dropped peer list.
    ///
    /// Returns false when the peer is inbound or was never (or too long
    /// ago) dropped.
    ///
    /// Mirrors the C++ `addDroppedPeer`.
    pub fn add_dropped_peer(&mut self, peer: &PexPeer) -> bool {
        if !peer.is_incoming_peer()
            && peer
                .drop_start_time
                .map_or(false, |t| t.elapsed() < self.interval)
        {
            self.dropped_peers.push(peer.clone());
            true
        } else {
            false
        }
    }

    /// Returns the dropped peers.
    ///
    /// Mirrors the C++ `getDroppedPeers`.
    pub fn get_dropped_peers(&self) -> &[PexPeer] {
        &self.dropped_peers
    }

    /// Returns true when the dropped peer list has reached its limit.
    ///
    /// Mirrors the C++ `droppedPeersAreFull`.
    pub fn dropped_peers_are_full(&self) -> bool {
        self.dropped_peers.len() >= self.max_dropped_peer
    }

    /// Sets the maximum number of fresh peers.
    pub fn set_max_fresh_peer(&mut self, max_fresh_peer: usize) {
        self.max_fresh_peer = max_fresh_peer;
    }

    /// Returns the maximum number of fresh peers.
    pub fn get_max_fresh_peer(&self) -> usize {
        self.max_fresh_peer
    }

    /// Sets the maximum number of dropped peers.
    pub fn set_max_dropped_peer(&mut self, max_dropped_peer: usize) {
        self.max_dropped_peer = max_dropped_peer;
    }

    /// Returns the maximum number of dropped peers.
    pub fn get_max_dropped_peer(&self) -> usize {
        self.max_dropped_peer
    }

    /// Injects the peer storage that receives the advertised peers.
    pub fn set_peer_storage(&mut self, peer_storage: Rc<RefCell<dyn PexPeerStorage>>) {
        self.peer_storage = Some(peer_storage);
    }

    /// Creates a message from a payload that begins with the extension ID
    /// byte.
    ///
    /// Mirrors the C++ `create`.
    pub fn create(data: &[u8]) -> Result<Self, String> {
        if data.is_empty() {
            return Err(format!(
                "Payload size is too small. extensionName={}, len={}",
                EXTENSION_NAME,
                data.len()
            ));
        }
        let mut msg = Self::new(data[0]);
        let decoded = decode(&data[1..])?;
        if let Some(dict) = decoded.as_dict() {
            // Mirrors the C++ order: added, dropped, added6, dropped6.
            let sections: [(&[u8], bool, bool); 4] = [
                (b"added", false, true),
                (b"dropped", false, false),
                (b"added6", true, true),
                (b"dropped6", true, false),
            ];
            for (key, family, fresh) in sections {
                let Some(value) = dict.get(&key[..]).and_then(Bencode::as_bytes) else {
                    continue;
                };
                let peer_len = if family { 18 } else { 6 };
                if value.len() % peer_len != 0 {
                    return Err("Invalid peer data length.".to_string());
                }
                let mut offset = 0;
                while offset < value.len() {
                    let (ip, port) =
                        unpack_compact(&value[offset..offset + peer_len], family);
                    let peer = PexPeer::new(&ip, port);
                    if fresh {
                        msg.fresh_peers.push(peer);
                    } else {
                        msg.dropped_peers.push(peer);
                    }
                    offset += peer_len;
                }
            }
        }
        Ok(msg)
    }
}

impl ExtensionMessage for UTPexExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let (addr4, flag4, addr6, flag6) = create_compact_peer_list_and_flag(&self.fresh_peers);
        let (daddr4, _, daddr6, _) = create_compact_peer_list_and_flag(&self.dropped_peers);

        let mut dict = BTreeMap::new();
        if !addr4.is_empty() {
            dict.insert(b"added".to_vec(), Bencode::ByteArray(addr4));
            dict.insert(b"added.f".to_vec(), Bencode::ByteArray(flag4));
        }
        if !daddr4.is_empty() {
            dict.insert(b"dropped".to_vec(), Bencode::ByteArray(daddr4));
        }
        if !addr6.is_empty() {
            dict.insert(b"added6".to_vec(), Bencode::ByteArray(addr6));
            dict.insert(b"added6.f".to_vec(), Bencode::ByteArray(flag6));
        }
        if !daddr6.is_empty() {
            dict.insert(b"dropped6".to_vec(), Bencode::ByteArray(daddr6));
        }
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        let Some(peer_storage) = &self.peer_storage else {
            return Err("ut_pex message has no peer storage".to_string());
        };
        let fresh = self.fresh_peers.clone();
        let dropped = self.dropped_peers.clone();
        for peer in fresh.iter().chain(dropped.iter()) {
            peer_storage.borrow_mut().add_peer(peer);
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!(
            "ut_pex added={}, dropped={}",
            self.fresh_peers.len(),
            self.dropped_peers.len()
        )
    }
}