// DHT Get Peers Reply Message - migrated from aria2 DHTGetPeersReplyMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::peer::Peer;
use crate::dht::bucket::DHTBucket;
use crate::dht::constants::{AF_INET, COMPACT_LEN_IPV6};
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::node::DHTNode;
use crate::dht::routing_table_serializer::{get_compact_length, pack_compact};

/// Maximum number of peer entries carried in a single get_peers reply.
const MAX_VALUES_SIZE: usize = 25;

/// DHT get_peers reply message.
pub struct DHTGetPeersReplyMessage {
    family: i32,
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    token: Vec<u8>,
    transaction_id: String,
    version: String,
    closest_k_nodes: Vec<Arc<DHTNode>>,
    values: Vec<Arc<Peer>>,
}

impl DHTGetPeersReplyMessage {
    /// Create a new get_peers reply message.
    pub fn new(
        family: i32,
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        token: Vec<u8>,
        transaction_id: String,
    ) -> Self {
        DHTGetPeersReplyMessage {
            family,
            local_node,
            remote_node,
            token,
            transaction_id,
            version: String::new(),
            closest_k_nodes: Vec::new(),
            values: Vec::new(),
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

    /// Set the peer values.
    pub fn set_values(&mut self, values: Vec<Arc<Peer>>) {
        self.values = values;
    }

    /// Get the peer values.
    pub fn get_values(&self) -> &[Arc<Peer>] {
        &self.values
    }

    /// Get the token.
    pub fn get_token(&self) -> &[u8] {
        &self.token
    }

    /// Get the bencoded message.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let clen = get_compact_length(self.family);
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        r_map.insert(b"token".to_vec(), Bencode::ByteArray(self.token.clone()));

        if !self.closest_k_nodes.is_empty() {
            let mut compact: Vec<u8> = Vec::new();
            let mut k = 0usize;
            for node in self.closest_k_nodes.iter() {
                if k >= DHTBucket::K {
                    break;
                }
                let mut buf = [0u8; COMPACT_LEN_IPV6];
                let compactlen = pack_compact(&mut buf, node.get_ip_address(), node.get_port());
                if compactlen == clen {
                    compact.extend_from_slice(node.get_id());
                    compact.extend_from_slice(&buf[..clen]);
                    k += 1;
                }
            }
            let nodes_key: &[u8] = if self.family == AF_INET {
                b"nodes".as_slice()
            } else {
                b"nodes6".as_slice()
            };
            r_map.insert(nodes_key.to_vec(), Bencode::ByteArray(compact));
        }

        if !self.values.is_empty() {
            let mut values_list: Vec<Bencode> = Vec::new();
            for peer in self.values.iter() {
                if values_list.len() >= MAX_VALUES_SIZE {
                    break;
                }
                let mut buf = [0u8; COMPACT_LEN_IPV6];
                let compactlen =
                    pack_compact(&mut buf, peer.get_ip(), peer.get_port());
                if compactlen == clen {
                    values_list.push(Bencode::ByteArray(buf[..clen].to_vec()));
                }
            }
            r_map.insert(b"values".to_vec(), Bencode::List(values_list));
        }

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
        "get_peers"
    }

    /// Get the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }
}

impl DHTMessage for DHTGetPeersReplyMessage {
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
        "get_peers"
    }

    fn is_reply(&self) -> bool {
        true
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        // Returned peers and nodes are handled by the peer lookup task.
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht response get_peers TransactionID={} values={} nodes={}",
            self.transaction_id,
            self.values.len(),
            self.closest_k_nodes.len()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}