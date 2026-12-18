// DHT peer announce entry - migrated from aria2 DHTPeerAnnounceEntry.h/DHTPeerAnnounceEntry.cc
// Stub implementation - tests will fail until real implementation is provided.

use std::sync::Arc;
use std::time::Duration;

use crate::bittorrent::peer::Peer;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::peer_addr_entry::PeerAddrEntry;
use crate::dht::timer::Timer;

/// Holds the peer addresses announced for a single torrent info hash.
pub struct DHTPeerAnnounceEntry {
    info_hash: [u8; DHT_ID_LENGTH],
    peer_addr_entries: Vec<PeerAddrEntry>,
    last_updated: Timer,
}

impl DHTPeerAnnounceEntry {
    /// Creates a new entry for the given info hash.
    pub fn new(info_hash: &[u8; DHT_ID_LENGTH]) -> Self {
        DHTPeerAnnounceEntry {
            info_hash: *info_hash,
            peer_addr_entries: Vec::new(),
            last_updated: Timer::new(),
        }
    }

    /// Adds a peer address entry. If an equivalent entry already exists,
    /// updates its last-updated time instead.
    pub fn add_peer_addr_entry(&mut self, entry: PeerAddrEntry) {
        if let Some(pos) = self.peer_addr_entries.iter().position(|e| *e == entry) {
            self.peer_addr_entries[pos].notify_update();
        } else {
            self.peer_addr_entries.push(entry);
        }
        self.notify_update();
    }

    /// Returns the number of peer address entries.
    pub fn count_peer_addr_entry(&self) -> usize {
        self.peer_addr_entries.len()
    }

    /// Returns the peer address entries.
    pub fn get_peer_addr_entries(&self) -> &Vec<PeerAddrEntry> {
        &self.peer_addr_entries
    }

    /// Removes peer address entries that have not been updated within
    /// `timeout` seconds.
    pub fn remove_stale_peer_addr_entry(&mut self, timeout: Duration) {
        self.peer_addr_entries
            .retain(|e| !e.get_last_updated().is_stale(timeout));
    }

    /// Returns true if this entry holds no peer address entries.
    pub fn empty(&self) -> bool {
        self.peer_addr_entries.is_empty()
    }

    /// Returns the last-updated timer of this entry.
    pub fn get_last_updated(&self) -> &Timer {
        &self.last_updated
    }

    /// Marks this entry as updated at the current time.
    pub fn notify_update(&mut self) {
        self.last_updated = Timer::new();
    }

    /// Returns the info hash of this entry.
    pub fn get_info_hash(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.info_hash
    }

    /// Appends a Peer for every peer address entry to `peers`.
    pub fn get_peers(&self, peers: &mut Vec<Arc<Peer>>) {
        for p in self.peer_addr_entries.iter() {
            peers.push(Arc::new(Peer::new(p.get_ip_address(), p.get_port())));
        }
    }
}