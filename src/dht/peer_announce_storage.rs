// DHT peer announce storage - migrated from aria2 DHTPeerAnnounceStorage.h/DHTPeerAnnounceStorage.cc

use std::sync::Arc;
use std::time::Duration;

use crate::bittorrent::peer::Peer;
use crate::dht::constants::{DHT_ID_LENGTH, DHT_PEER_ANNOUNCE_INTERVAL, DHT_PEER_ANNOUNCE_PURGE_INTERVAL};
use crate::dht::peer_addr_entry::PeerAddrEntry;
use crate::dht::peer_announce_entry::DHTPeerAnnounceEntry;
use crate::dht::task_factory::DHTTaskFactory;
use crate::dht::task_queue::DHTTaskQueue;

/// Stores the peer announce entries, keyed by info hash.
///
/// Mirrors aria2's `DHTPeerAnnounceStorage`, which keeps a set of
/// `DHTPeerAnnounceEntry` ordered by info hash. Here a `Vec` with linear
/// search is used since the entry count is small.
pub struct DHTPeerAnnounceStorage {
    entries: Vec<DHTPeerAnnounceEntry>,
    task_queue: Option<Box<dyn DHTTaskQueue>>,
    task_factory: Option<Box<dyn DHTTaskFactory>>,
}

impl DHTPeerAnnounceStorage {
    /// Creates an empty storage.
    pub fn new() -> Self {
        DHTPeerAnnounceStorage {
            entries: Vec::new(),
            task_queue: None,
            task_factory: None,
        }
    }

    /// Returns the announce entry for the given info hash, creating it if
    /// necessary.
    fn get_peer_announce_entry(
        &mut self,
        info_hash: &[u8; DHT_ID_LENGTH],
    ) -> &mut DHTPeerAnnounceEntry {
        let pos = match self
            .entries
            .iter()
            .position(|e| e.get_info_hash() == info_hash)
        {
            Some(pos) => pos,
            None => {
                self.entries.push(DHTPeerAnnounceEntry::new(info_hash));
                self.entries.len() - 1
            }
        };
        &mut self.entries[pos]
    }

    /// Records a peer announce for the given info hash.
    pub fn add_peer_announce(&mut self, info_hash: &[u8; DHT_ID_LENGTH], ipaddr: &str, port: u16) {
        let entry = self.get_peer_announce_entry(info_hash);
        entry.add_peer_addr_entry(PeerAddrEntry::new(ipaddr, port));
    }

    /// Returns true if an announce entry exists for the given info hash.
    pub fn contains(&self, info_hash: &[u8; DHT_ID_LENGTH]) -> bool {
        self.entries.iter().any(|e| e.get_info_hash() == info_hash)
    }

    /// Appends the peers announced for the given info hash to `peers`.
    pub fn get_peers(&self, peers: &mut Vec<Arc<Peer>>, info_hash: &[u8; DHT_ID_LENGTH]) {
        if let Some(entry) = self.entries.iter().find(|e| e.get_info_hash() == info_hash) {
            entry.get_peers(peers);
        }
    }

    /// Drops announce entries that have not been updated within
    /// DHT_PEER_ANNOUNCE_PURGE_INTERVAL seconds.
    pub fn handle_timeout(&mut self) {
        let purge = Duration::from_secs(DHT_PEER_ANNOUNCE_PURGE_INTERVAL);
        self.entries.retain_mut(|e| {
            e.remove_stale_peer_addr_entry(purge);
            !e.empty()
        });
    }

    /// Announces peers for every non-stale torrent.
    ///
    /// Mirrors the C++ `announcePeer`, which creates a peer announce task for
    /// each entry whose last update is older than
    /// `DHT_PEER_ANNOUNCE_INTERVAL` and enqueues it on the task queue. When no
    /// task factory/queue is attached this is a no-op.
    pub fn announce_peer(&mut self) {
        let stale = Duration::from_secs(DHT_PEER_ANNOUNCE_INTERVAL);
        let stale_hashes: Vec<[u8; DHT_ID_LENGTH]> = self
            .entries
            .iter()
            .filter(|e| e.get_last_updated().is_stale(stale))
            .map(|e| *e.get_info_hash())
            .collect();
        if stale_hashes.is_empty() {
            return;
        }
        let mut tasks = Vec::new();
        if let Some(factory) = self.task_factory.as_mut() {
            for hash in &stale_hashes {
                if let Some(task) = factory.create_peer_announce_task(hash) {
                    tasks.push(task);
                }
            }
        }
        if let Some(queue) = self.task_queue.as_mut() {
            for task in tasks {
                queue.enqueue(task);
            }
        }
    }

    /// Sets the task queue used to enqueue announce tasks.
    pub fn set_task_queue(&mut self, task_queue: Box<dyn DHTTaskQueue>) {
        self.task_queue = Some(task_queue);
    }

    /// Sets the task factory used to create announce tasks.
    pub fn set_task_factory(&mut self, task_factory: Box<dyn DHTTaskFactory>) {
        self.task_factory = Some(task_factory);
    }
}

impl Default for DHTPeerAnnounceStorage {
    fn default() -> Self {
        DHTPeerAnnounceStorage::new()
    }
}