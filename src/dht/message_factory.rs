// DHT Message Factory - migrated from aria2 DHTMessageFactory.h

use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::peer::Peer;
use crate::dht::constants::{AF_INET, DHT_ID_LENGTH};
use crate::dht::message::DHTMessage;
use crate::dht::node::DHTNode;

/// Trait for creating DHT messages.
///
/// Mirrors the C++ `DHTMessageFactory` interface. The `Send` bound was
/// dropped (see [`crate::dht::message::DHTMessage`]).
pub trait DHTMessageFactory {
    /// Create a query message from a bencoded dictionary.
    fn create_query_message(
        &self,
        _dict: &Bencode,
        _ipaddr: &str,
        _port: u16,
    ) -> Option<Box<dyn DHTMessage>> {
        None
    }

    /// Create a response message from a bencoded dictionary.
    fn create_response_message(
        &self,
        _message_type: &str,
        _dict: &Bencode,
        _ipaddr: &str,
        _port: u16,
    ) -> Option<Box<dyn DHTMessage>> {
        None
    }

    /// Create a ping message.
    fn create_ping_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::ping_message::DHTPingMessage>> {
        None
    }

    /// Create a ping reply message.
    fn create_ping_reply_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _remote_node_id: &[u8; DHT_ID_LENGTH],
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::ping_reply_message::DHTPingReplyMessage>> {
        None
    }

    /// Create a find_node message.
    fn create_find_node_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _target_node_id: &[u8; DHT_ID_LENGTH],
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::find_node_message::DHTFindNodeMessage>> {
        None
    }

    /// Create a find_node reply message.
    fn create_find_node_reply_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _closest_k_nodes: Vec<Arc<DHTNode>>,
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::find_node_reply_message::DHTFindNodeReplyMessage>> {
        None
    }

    /// Create a get_peers message.
    fn create_get_peers_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _info_hash: &[u8; DHT_ID_LENGTH],
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::get_peers_message::DHTGetPeersMessage>> {
        None
    }

    /// Create a get_peers reply message.
    fn create_get_peers_reply_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _closest_k_nodes: Vec<Arc<DHTNode>>,
        _values: Vec<Arc<Peer>>,
        _token: &[u8],
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::get_peers_reply_message::DHTGetPeersReplyMessage>> {
        None
    }

    /// Create an announce_peer message.
    fn create_announce_peer_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _info_hash: &[u8; DHT_ID_LENGTH],
        _tcp_port: u16,
        _token: &[u8],
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::announce_peer_message::DHTAnnouncePeerMessage>> {
        None
    }

    /// Create an announce_peer reply message.
    fn create_announce_peer_reply_message(
        &self,
        _remote_node: Arc<DHTNode>,
        _transaction_id: &str,
    ) -> Option<Box<crate::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage>> {
        None
    }

    /// Set the local node.
    fn set_local_node(&mut self, _node: Arc<DHTNode>) {}
}

/// Mock DHT message factory for testing.
///
/// Mirrors the C++ `MockDHTMessageFactory`: `createResponseMessage` builds a
/// mock response message carrying the sender's address and the transaction ID
/// from the dictionary. Unlike the C++ original (which returns null for every
/// other creator), the Rust mock builds the real message types so that the
/// `do_received_action` tests can verify that replies are queued; the C++
/// tests achieve the same by subclassing the mock (e.g.
/// `MockDHTMessageFactory2` in DHTFindNodeMessageTest.cc).
pub struct MockDHTMessageFactory {
    local_node: Option<Arc<DHTNode>>,
}

impl MockDHTMessageFactory {
    pub fn new() -> Self {
        MockDHTMessageFactory { local_node: None }
    }

    pub fn with_local_node(mut self, node: Arc<DHTNode>) -> Self {
        self.local_node = Some(node);
        self
    }
}

impl Default for MockDHTMessageFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl DHTMessageFactory for MockDHTMessageFactory {
    fn create_response_message(
        &self,
        _message_type: &str,
        dict: &Bencode,
        ipaddr: &str,
        port: u16,
    ) -> Option<Box<dyn DHTMessage>> {
        let local_node = self.local_node.clone()?;
        let mut remote_node = DHTNode::new();
        remote_node.set_ip_address(ipaddr);
        remote_node.set_port(port);
        let transaction_id = dict
            .get(b"t")
            .map(|v| String::from_utf8_lossy(v.as_bytes().unwrap_or(&[])).to_string())
            .unwrap_or_default();
        let msg = crate::dht::message::MockDHTMessage::new(
            local_node,
            Arc::new(remote_node),
            Some("mock"),
            Some(&transaction_id),
        );
        Some(Box::new(msg))
    }

    fn create_ping_message(
        &self,
        remote_node: Arc<DHTNode>,
        transaction_id: &str,
    ) -> Option<Box<crate::dht::ping_message::DHTPingMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(crate::dht::ping_message::DHTPingMessage::new(
            local_node,
            remote_node,
            transaction_id.to_string(),
        )))
    }

    fn create_ping_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        remote_node_id: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Option<Box<crate::dht::ping_reply_message::DHTPingReplyMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(crate::dht::ping_reply_message::DHTPingReplyMessage::new(
            local_node,
            remote_node,
            *remote_node_id,
            transaction_id.to_string(),
        )))
    }

    fn create_find_node_message(
        &self,
        remote_node: Arc<DHTNode>,
        target_node_id: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Option<Box<crate::dht::find_node_message::DHTFindNodeMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(crate::dht::find_node_message::DHTFindNodeMessage::new(
            local_node,
            remote_node,
            *target_node_id,
            transaction_id.to_string(),
        )))
    }

    fn create_find_node_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        closest_k_nodes: Vec<Arc<DHTNode>>,
        transaction_id: &str,
    ) -> Option<Box<crate::dht::find_node_reply_message::DHTFindNodeReplyMessage>> {
        let local_node = self.local_node.clone()?;
        let mut msg = crate::dht::find_node_reply_message::DHTFindNodeReplyMessage::new(
            AF_INET,
            local_node,
            remote_node,
            transaction_id.to_string(),
        );
        msg.set_closest_k_nodes(closest_k_nodes);
        Some(Box::new(msg))
    }

    fn create_get_peers_message(
        &self,
        remote_node: Arc<DHTNode>,
        info_hash: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Option<Box<crate::dht::get_peers_message::DHTGetPeersMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(crate::dht::get_peers_message::DHTGetPeersMessage::new(
            local_node,
            remote_node,
            *info_hash,
            transaction_id.to_string(),
        )))
    }

    fn create_get_peers_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        closest_k_nodes: Vec<Arc<DHTNode>>,
        values: Vec<Arc<Peer>>,
        token: &[u8],
        transaction_id: &str,
    ) -> Option<Box<crate::dht::get_peers_reply_message::DHTGetPeersReplyMessage>> {
        let local_node = self.local_node.clone()?;
        let mut msg = crate::dht::get_peers_reply_message::DHTGetPeersReplyMessage::new(
            AF_INET,
            local_node,
            remote_node,
            token.to_vec(),
            transaction_id.to_string(),
        );
        msg.set_closest_k_nodes(closest_k_nodes);
        msg.set_values(values);
        Some(Box::new(msg))
    }

    fn create_announce_peer_message(
        &self,
        remote_node: Arc<DHTNode>,
        info_hash: &[u8; DHT_ID_LENGTH],
        tcp_port: u16,
        token: &[u8],
        transaction_id: &str,
    ) -> Option<Box<crate::dht::announce_peer_message::DHTAnnouncePeerMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(crate::dht::announce_peer_message::DHTAnnouncePeerMessage::new(
            local_node,
            remote_node,
            *info_hash,
            tcp_port,
            token,
            transaction_id.to_string(),
        )))
    }

    fn create_announce_peer_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        transaction_id: &str,
    ) -> Option<Box<crate::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage>> {
        let local_node = self.local_node.clone()?;
        Some(Box::new(
            crate::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage::new(
                local_node,
                remote_node,
                transaction_id.to_string(),
            ),
        ))
    }

    fn set_local_node(&mut self, node: Arc<DHTNode>) {
        self.local_node = Some(node);
    }
}
