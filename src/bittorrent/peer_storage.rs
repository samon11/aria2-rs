//! Peer storage module - manages peer storage for bittorrent downloads.
//!
//! Migrated from aria2 `PeerStorage.h` (interface) and the C++ test
//! `MockPeerStorage` (test implementation).

pub use crate::default_peer_storage::DefaultPeerStorage;

/// Storage abstraction for peers.
///
/// The C++ original is a large abstract class; this trait is intentionally
/// minimal and will grow as more of the API is migrated.
pub trait PeerStorage {
    /// Executes the choke action against the connected peers.
    ///
    /// Mirrors the C++ `PeerStorage::executeChoke`.
    fn execute_choke(&mut self);
}

/// Mock peer storage for testing.
///
/// Mirrors the C++ `MockPeerStorage` (test/MockPeerStorage.h): it counts
/// how often [`PeerStorage::execute_choke`] has been called.
#[derive(Debug, Default)]
pub struct MockPeerStorage {
    num_choke_executed: usize,
}

impl MockPeerStorage {
    /// Creates a new mock peer storage.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of times [`PeerStorage::execute_choke`] was called.
    ///
    /// Mirrors the C++ `MockPeerStorage::getNumChokeExecuted`.
    pub fn get_num_choke_executed(&self) -> usize {
        self.num_choke_executed
    }
}

impl PeerStorage for MockPeerStorage {
    fn execute_choke(&mut self) {
        self.num_choke_executed += 1;
    }
}
