// DHT Task Factory - migrated from aria2 DHTTaskFactory.h

use std::sync::Arc;

use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::node::DHTNode;
use crate::dht::task::DHTTask;

/// Trait for creating DHT tasks.
///
/// Mirrors the C++ `DHTTaskFactory` interface. The `Send` bound was dropped
/// (tasks hold borrowed references and are single-threaded here). The methods
/// with C++-only parameters (download context, peer storage, bucket) are
/// omitted; the remaining ones are the ones the DHT infrastructure needs.
pub trait DHTTaskFactory {
    /// Create a ping task for the given remote node.
    fn create_ping_task(
        &self,
        _remote_node: Arc<DHTNode>,
        _num_retry: i32,
    ) -> Option<Box<dyn DHTTask>> {
        None
    }

    /// Create a node lookup task for the given target ID.
    fn create_node_lookup_task(
        &self,
        _target_id: &[u8; DHT_ID_LENGTH],
    ) -> Option<Box<dyn DHTTask>> {
        None
    }

    /// Create a bucket refresh task.
    fn create_bucket_refresh_task(&self) -> Option<Box<dyn DHTTask>> {
        None
    }

    /// Create a peer announce task for the given info hash.
    fn create_peer_announce_task(
        &self,
        _info_hash: &[u8; DHT_ID_LENGTH],
    ) -> Option<Box<dyn DHTTask>> {
        None
    }
}

/// Mock DHT task factory for testing.
pub struct MockDHTTaskFactory;

impl MockDHTTaskFactory {
    pub fn new() -> Self {
        MockDHTTaskFactory
    }
}

impl Default for MockDHTTaskFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl DHTTaskFactory for MockDHTTaskFactory {}
