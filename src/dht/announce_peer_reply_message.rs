// DHT Announce Peer Reply Message - migrated from aria2 DHTAnnouncePeerReplyMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::node::DHTNode;

/// DHT announce_peer reply message.
pub struct DHTAnnouncePeerReplyMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    transaction_id: String,
    version: String,
}

impl DHTAnnouncePeerReplyMessage {
    /// Create a new announce_peer reply message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        transaction_id: String,
    ) -> Self {
        DHTAnnouncePeerReplyMessage {
            local_node,
            remote_node,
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
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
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

    /// Get the message type.
    pub fn get_message_type(&self) -> &str {
        "announce_peer"
    }
}

impl DHTMessage for DHTAnnouncePeerReplyMessage {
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
        "announce_peer"
    }

    fn is_reply(&self) -> bool {
        true
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        // Announce peer replies carry no further action.
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht response announce_peer TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}