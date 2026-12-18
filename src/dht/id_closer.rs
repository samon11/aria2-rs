// DHT ID closer - migrated from aria2 DHTIDCloser.h
// Stub implementation - tests will fail until real implementation is provided.

use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::node_lookup_entry::DHTNodeLookupEntry;
use crate::dht::xor_closer::XORCloser;

/// Compares two DHT node lookup entries by the XOR distance of their node
/// IDs to a target ID.
///
/// The C++ original is a functor used as a comparator for `std::sort`;
/// in Rust it is used with `sort_by`.
pub struct DHTIDCloser {
    closer: XORCloser,
}

impl DHTIDCloser {
    /// Creates a closer for the given target node ID.
    pub fn new(target_id: &[u8; DHT_ID_LENGTH]) -> Self {
        DHTIDCloser {
            closer: XORCloser::new(target_id),
        }
    }

    /// Returns true if `entry1`'s node ID is closer to the target ID than
    /// `entry2`'s node ID.
    pub fn closer(&self, entry1: &DHTNodeLookupEntry, entry2: &DHTNodeLookupEntry) -> bool {
        self.closer.closer(entry1.node.get_id(), entry2.node.get_id())
    }
}