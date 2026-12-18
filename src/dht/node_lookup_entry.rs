// DHT node lookup entry - migrated from aria2 DHTNodeLookupEntry.h/DHTNodeLookupEntry.cc
// Stub implementation.

use std::sync::Arc;

use crate::dht::node::DHTNode;

/// A node encountered during a DHT node lookup, together with the
/// "used during this lookup" flag.
pub struct DHTNodeLookupEntry {
    /// The looked-up node.
    pub node: Arc<DHTNode>,
    /// True if this node has been queried during the current lookup.
    pub used: bool,
}

impl DHTNodeLookupEntry {
    /// Creates a new lookup entry for the given node, initially unused.
    pub fn new(node: Arc<DHTNode>) -> Self {
        DHTNodeLookupEntry { node, used: false }
    }
}

impl PartialEq for DHTNodeLookupEntry {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.node, &other.node)
    }
}