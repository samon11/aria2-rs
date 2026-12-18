// DHT Find Node Reply Message - migrated from aria2 DHTFindNodeReplyMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::bucket::DHTBucket;
use crate::dht::constants::{AF_INET, DHT_ID_LENGTH};
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::node::DHTNode;
use crate::dht::routing_table::DHTRoutingTable;
use crate::dht::routing_table_serializer::{get_compact_length, pack_compact};

/// DHT find_node reply message.
pub struct DHTFindNodeReplyMessage {
    family: i32,
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    transaction_id: String,
    version: String,
    closest_k_nodes: Vec<Arc<DHTNode>>,
    routing_table: *mut DHTRoutingTable,
}

impl DHTFindNodeReplyMessage {
    /// Create a new find_node reply message.
    pub fn new(
        family: i32,
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        transaction_id: String,
    ) -> Self {
        DHTFindNodeReplyMessage {
            family,
            local_node,
            remote_node,
            transaction_id,
            version: String::new(),
            closest_k_nodes: Vec::new(),
            routing_table: std::ptr::null_mut(),
        }
    }

    /// Set the version.
    pub fn set_version(&mut self, version: &str) {
        self.version = version.to_string();
    }

    /// Get the version.
    pub fn get_version(&self) -> &str {
        &self.version
    }

    /// Set the closest K nodes to report.
    pub fn set_closest_k_nodes(&mut self, closest_k_nodes: Vec<Arc<DHTNode>>) {
        self.closest_k_nodes = closest_k_nodes;
    }

    /// Get the closest K nodes.
    pub fn get_closest_k_nodes(&self) -> &[Arc<DHTNode>] {
        &self.closest_k_nodes
    }

    /// Set the routing table.
    pub fn set_routing_table(&mut self, routing_table: &mut DHTRoutingTable) {
        self.routing_table = unsafe { std::mem::transmute(routing_table) };
    }

    /// Get the bencoded message.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let clen = get_compact_length(self.family);
        let mut compact: Vec<u8> = Vec::new();
        let mut k = 0usize;
        for node in self.closest_k_nodes.iter() {
            if k >= DHTBucket::K {
                break;
            }
            compact.extend_from_slice(node.get_id());
            let mut buf = [0u8; 18];
            let compactlen = pack_compact(&mut buf, node.get_ip_address(), node.get_port());
            if compactlen == clen {
                compact.extend_from_slice(&buf[..clen]);
                k += 1;
            } else {
                // Roll back the ID bytes we appended for this skipped node.
                compact.truncate(compact.len() - DHT_ID_LENGTH);
            }
        }

        let nodes_key: &[u8] = if self.family == AF_INET {
            b"nodes".as_slice()
        } else {
            b"nodes6".as_slice()
        };

        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        r_map.insert(nodes_key.to_vec(), Bencode::ByteArray(compact));
        let r = Bencode::Dict(r_map);
        encode_message(&self.transaction_id, &self.version, "r", vec![(key::R, r)])
    }

    /// Do received action: add the reported nodes to the routing table.
    pub fn do_received_action(&mut self) {
        let routing_table_ptr = self.routing_table;
        let local_id = *self.local_node.get_id();
        let nodes: Vec<Arc<DHTNode>> = self
            .closest_k_nodes
            .iter()
            .filter(|n| n.get_id() != &local_id)
            .cloned()
            .collect();
        unsafe {
            if routing_table_ptr.is_null() {
                return;
            }
            let routing_table = &mut *routing_table_ptr;
            for node in nodes {
                routing_table.add_node(node);
            }
        }
    }

    /// Get the transaction ID.
    pub fn get_transaction_id(&self) -> &str {
        &self.transaction_id
    }

    /// Get the local node.
    pub fn get_local_node(&self) -> &Arc<DHTNode> {
        &self.local_node
    }

    /// Get the remote node.
    pub fn get_remote_node(&self) -> &Arc<DHTNode> {
        &self.remote_node
    }

    /// Get the message type.
    pub fn get_message_type(&self) -> &str {
        "find_node"
    }

    /// Get the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }
}

impl DHTMessage for DHTFindNodeReplyMessage {
    fn get_transaction_id(&self) -> &str {
        &self.transaction_id
    }

    fn get_remote_node(&self) -> &Arc<DHTNode> {
        &self.remote_node
    }

    fn get_remote_node_mut(&mut self) -> &mut Arc<DHTNode> {
        &mut self.remote_node
    }

    fn get_local_node(&self) -> &Arc<DHTNode> {
        &self.local_node
    }

    fn get_message_type(&self) -> &str {
        "find_node"
    }

    fn is_reply(&self) -> bool {
        true
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        DHTFindNodeReplyMessage::do_received_action(self);
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht response find_node TransactionID={} nodes={}",
            self.transaction_id,
            self.closest_k_nodes.len()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}