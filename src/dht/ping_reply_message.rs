// DHT Ping Reply Message - migrated from aria2 DHTPingReplyMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::node::DHTNode;

/// DHT Ping Reply message.
pub struct DHTPingReplyMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    remote_node_id: [u8; DHT_ID_LENGTH],
    transaction_id: String,
    version: String,
}

impl DHTPingReplyMessage {
    /// Create a new ping reply message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        remote_node_id: [u8; DHT_ID_LENGTH],
        transaction_id: String,
    ) -> Self {
        DHTPingReplyMessage {
            local_node,
            remote_node,
            remote_node_id,
            transaction_id,
            version: String::new(),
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

    /// Get the bencoded message.
    ///
    /// Mirrors the C++ `getBencodedMessage` for a ping reply:
    /// `d1:t<tid>1:v<ver>1:y1:r1:r d2:id<nodeID>ee e`.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.remote_node_id.to_vec()),
        );
        let r = Bencode::Dict(r_map);
        encode_message(&self.transaction_id, &self.version, "r", vec![(key::R, r)])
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

    /// Get the remote node ID.
    pub fn get_remote_node_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.remote_node_id
    }

    /// Get the message type.
    pub fn get_message_type(&self) -> &str {
        "ping"
    }
}

impl DHTMessage for DHTPingReplyMessage {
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
        "ping"
    }

    fn is_reply(&self) -> bool {
        true
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        // Ping replies carry no further action.
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht response ping TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}