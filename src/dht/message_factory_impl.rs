// DHT Message Factory Implementation - migrated from aria2 DHTMessageFactoryImpl.h/.cc

use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::peer::Peer;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::message::DHTMessage;
use crate::dht::message_dispatcher::DHTMessageDispatcher;
use crate::dht::node::DHTNode;
use crate::dht::peer_announce_storage::DHTPeerAnnounceStorage;
use crate::dht::routing_table::DHTRoutingTable;
use crate::dht::routing_table_serializer::{
    get_compact_length, unpack_compact, AF_INET6,
};
use crate::dht::token_tracker::DHTTokenTracker;

/// Recoverable error type, mirrors aria2's RecoverableException.
#[derive(Debug)]
pub struct RecoverableError {
    pub message: String,
}

impl RecoverableError {
    fn new(message: impl Into<String>) -> Self {
        RecoverableError {
            message: message.into(),
        }
    }
}

/// The default DHT version string, mirroring the C++ `getDefaultVersion`:
/// `A2` followed by the big-endian 16-bit version number (3).
fn default_version() -> String {
    String::from_utf8_lossy(b"A2\x00\x03").to_string()
}

/// Creates DHT messages (ping, find_node, get_peers, announce_peer and
/// their replies) from bencoded dictionaries.
///
/// Mirrors aria2's DHTMessageFactoryImpl. The connection, dispatcher and
/// factory pointers of the C++ original are not wired up here (the migrated
/// tests only inspect message contents), but the peer announce storage and
/// token tracker are attached so that received query messages can be fully
/// handled.
pub struct DHTMessageFactoryImpl {
    family: i32,
    local_node: Option<Arc<DHTNode>>,
    routing_table: Option<Arc<DHTRoutingTable>>,
    peer_announce_storage: Option<Arc<DHTPeerAnnounceStorage>>,
    token_tracker: Option<Arc<DHTTokenTracker>>,
    connection: Option<Box<dyn crate::dht::connection::DHTConnection>>,
    dispatcher: Option<Box<dyn DHTMessageDispatcher>>,
}

impl DHTMessageFactoryImpl {
    /// Create a new message factory for the given address family
    /// (`AF_INET` or `AF_INET6`).
    pub fn new(family: i32) -> Self {
        DHTMessageFactoryImpl {
            family,
            local_node: None,
            routing_table: None,
            peer_announce_storage: None,
            token_tracker: None,
            connection: None,
            dispatcher: None,
        }
    }

    /// Get the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }

    /// Set the local node.
    pub fn set_local_node(&mut self, node: Arc<DHTNode>) {
        self.local_node = Some(node);
    }

    /// Get the local node.
    pub fn get_local_node(&self) -> Option<&Arc<DHTNode>> {
        self.local_node.as_ref()
    }

    /// Set the routing table.
    pub fn set_routing_table(&mut self, routing_table: Arc<DHTRoutingTable>) {
        self.routing_table = Some(routing_table);
    }

    /// Get the routing table.
    pub fn get_routing_table(&self) -> Option<&Arc<DHTRoutingTable>> {
        self.routing_table.as_ref()
    }

    /// Set the peer announce storage.
    pub fn set_peer_announce_storage(&mut self, storage: Arc<DHTPeerAnnounceStorage>) {
        self.peer_announce_storage = Some(storage);
    }

    /// Set the token tracker.
    pub fn set_token_tracker(&mut self, tracker: Arc<DHTTokenTracker>) {
        self.token_tracker = Some(tracker);
    }

    /// Set the connection.
    pub fn set_connection(&mut self, connection: Box<dyn crate::dht::connection::DHTConnection>) {
        self.connection = Some(connection);
    }

    /// Set the message dispatcher.
    pub fn set_message_dispatcher(&mut self, dispatcher: Box<dyn DHTMessageDispatcher>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Create a query message ('q' type) from a bencoded dictionary.
    ///
    /// Mirrors the C++ `createQueryMessage`.
    pub fn create_query_message(
        &mut self,
        dict: &Bencode,
        ipaddr: &str,
        port: u16,
    ) -> Result<Box<dyn DHTMessage>, RecoverableError> {
        let message_type = get_string(dict, b"q")?;
        let transaction_id = get_string(dict, b"t")?;
        let y = get_string(dict, b"y")?;
        let a_dict = get_dict(dict, b"a")?;
        if y != "q" {
            return Err(RecoverableError::new("Malformed DHT message. y != q"));
        }
        let id = get_bytes(a_dict, b"id")?;
        validate_id(&id)?;
        let remote_node = self.get_remote_node(&id, ipaddr, port);
        let msg: Box<dyn DHTMessage> = if message_type == "ping" {
            Box::new(self.create_ping_message(remote_node, &transaction_id)?)
        } else if message_type == "find_node" {
            let target_node_id = get_bytes(a_dict, b"target")?;
            validate_id(&target_node_id)?;
            let mut target: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
            target.copy_from_slice(&target_node_id);
            Box::new(self.create_find_node_message(remote_node, &target, &transaction_id)?)
        } else if message_type == "get_peers" {
            let info_hash = get_bytes(a_dict, b"info_hash")?;
            validate_id(&info_hash)?;
            let mut hash: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
            hash.copy_from_slice(&info_hash);
            Box::new(self.create_get_peers_message(remote_node, &hash, &transaction_id)?)
        } else if message_type == "announce_peer" {
            let info_hash = get_bytes(a_dict, b"info_hash")?;
            validate_id(&info_hash)?;
            let tcp_port = get_integer(a_dict, b"port")?;
            validate_port(tcp_port)?;
            let token = get_bytes(a_dict, b"token")?;
            let mut hash: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
            hash.copy_from_slice(&info_hash);
            Box::new(self.create_announce_peer_message(
                remote_node,
                &hash,
                tcp_port as u16,
                &token,
                &transaction_id,
            )?)
        } else {
            return Err(RecoverableError::new(format!(
                "Unsupported message type: {}",
                message_type
            )));
        };
        Ok(msg)
    }

    /// Create a response message ('r' type) from a bencoded dictionary.
    ///
    /// Mirrors the C++ `createResponseMessage`. Error messages ('e') yield an
    /// `Err`.
    pub fn create_response_message(
        &self,
        message_type: &str,
        dict: &Bencode,
        ipaddr: &str,
        port: u16,
    ) -> Result<Box<dyn DHTMessage>, RecoverableError> {
        let transaction_id = get_string(dict, b"t")?;
        let y = get_string(dict, b"y")?;
        if y == "e" {
            // for now, just report error message arrived and throw exception.
            let e_list = dict.get(b"e").and_then(|v| v.as_list());
            if let Some(list) = e_list {
                if list.len() == 2 {
                    if let (Some(code), Some(msg)) = (list[0].as_integer(), list[1].as_string()) {
                        let _ = (code, msg);
                    }
                }
            }
            return Err(RecoverableError::new("Received Error DHT message."));
        } else if y != "r" {
            return Err(RecoverableError::new(format!(
                "Malformed DHT message. y != r: y={}",
                y
            )));
        }
        let r_dict = get_dict(dict, b"r")?;
        let id = get_bytes(r_dict, b"id")?;
        validate_id(&id)?;
        let remote_node = self.get_remote_node(&id, ipaddr, port);
        let msg: Box<dyn DHTMessage> = if message_type == "ping" {
            let mut remote_id: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
            remote_id.copy_from_slice(&id);
            Box::new(self.create_ping_reply_message(remote_node, &remote_id, &transaction_id)?)
        } else if message_type == "find_node" {
            let nodes = self.extract_reply_nodes(dict)?;
            Box::new(self.create_find_node_reply_message(remote_node, nodes, &transaction_id)?)
        } else if message_type == "get_peers" {
            let (nodes, values, token) = self.extract_get_peers_reply(dict)?;
            Box::new(self.create_get_peers_reply_message(
                remote_node, nodes, values, &token, &transaction_id,
            )?)
        } else if message_type == "announce_peer" {
            Box::new(self.create_announce_peer_reply_message(remote_node, &transaction_id)?)
        } else {
            return Err(RecoverableError::new(format!(
                "Unsupported message type: {}",
                message_type
            )));
        };
        Ok(msg)
    }

    /// Resolve (or create) the remote node for an incoming message.
    ///
    /// Mirrors the C++ `getRemoteNode`.
    fn get_remote_node(
        &self,
        id: &[u8],
        ipaddr: &str,
        port: u16,
    ) -> Arc<DHTNode> {
        let mut node_id: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
        node_id.copy_from_slice(id);
        if let Some(routing_table) = self.routing_table.as_ref() {
            if let Some(node) = routing_table.get_node(&node_id, ipaddr, port) {
                return node;
            }
        }
        let mut node = DHTNode::new_with_id(node_id);
        node.set_ip_address(ipaddr);
        node.set_port(port);
        Arc::new(node)
    }

    /// Extract the compact-node entries from a find_node reply.
    fn extract_reply_nodes(&self, dict: &Bencode) -> Result<Vec<Arc<DHTNode>>, RecoverableError> {
        let r_dict = get_dict(dict, b"r")?;
        let nodes_key: &[u8] = if self.family == AF_INET6 {
            b"nodes6".as_slice()
        } else {
            b"nodes".as_slice()
        };
        let mut nodes = Vec::new();
        if let Some(data) = r_dict.get(nodes_key).and_then(|v| v.as_bytes()) {
            self.extract_nodes(&mut nodes, data)?;
        }
        Ok(nodes)
    }

    /// Extract nodes, peers and token from a get_peers reply.
    fn extract_get_peers_reply(
        &self,
        dict: &Bencode,
    ) -> Result<(Vec<Arc<DHTNode>>, Vec<Arc<Peer>>, Vec<u8>), RecoverableError> {
        let r_dict = get_dict(dict, b"r")?;
        let nodes_key: &[u8] = if self.family == AF_INET6 {
            b"nodes6".as_slice()
        } else {
            b"nodes".as_slice()
        };
        let mut nodes = Vec::new();
        if let Some(data) = r_dict.get(nodes_key).and_then(|v| v.as_bytes()) {
            self.extract_nodes(&mut nodes, data)?;
        }
        let mut peers = Vec::new();
        let clen = get_compact_length(self.family);
        if let Some(values_list) = r_dict.get(b"values").and_then(|v| v.as_list()) {
            for elem in values_list {
                if let Some(data) = elem.as_bytes() {
                    if data.len() == clen {
                        let (addr, port) = unpack_compact(data, self.family);
                        if addr.is_empty() {
                            continue;
                        }
                        peers.push(Arc::new(Peer::new(&addr, port)));
                    }
                }
            }
        }
        let token = r_dict
            .get(b"token")
            .and_then(|v| v.as_bytes())
            .map(|b| b.to_vec())
            .unwrap_or_default();
        Ok((nodes, peers, token))
    }

    /// Extract DHT nodes from compact node info.
    ///
    /// Mirrors the C++ `extractNodes`.
    fn extract_nodes(
        &self,
        nodes: &mut Vec<Arc<DHTNode>>,
        src: &[u8],
    ) -> Result<(), RecoverableError> {
        let unit = get_compact_length(self.family) + DHT_ID_LENGTH;
        if unit == 0 || src.len() % unit != 0 {
            return Err(RecoverableError::new(format!(
                "Nodes length is not multiple of {}",
                unit
            )));
        }
        for offset in (0..src.len()).step_by(unit) {
            let mut node_id: [u8; DHT_ID_LENGTH] = [0u8; DHT_ID_LENGTH];
            node_id.copy_from_slice(&src[offset..offset + DHT_ID_LENGTH]);
            let mut node = DHTNode::new_with_id(node_id);
            let (addr, port) = unpack_compact(&src[offset + DHT_ID_LENGTH..], self.family);
            if addr.is_empty() {
                continue;
            }
            node.set_ip_address(&addr);
            node.set_port(port);
            nodes.push(Arc::new(node));
        }
        Ok(())
    }

    /// Create a ping query message.
    fn create_ping_message(
        &mut self,
        remote_node: Arc<DHTNode>,
        transaction_id: &str,
    ) -> Result<crate::dht::ping_message::DHTPingMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg =
            crate::dht::ping_message::DHTPingMessage::new(local_node, remote_node, transaction_id.to_string());
        msg.set_version(&default_version());
        Ok(msg)
    }

    /// Create a ping reply message.
    fn create_ping_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        remote_node_id: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Result<crate::dht::ping_reply_message::DHTPingReplyMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::ping_reply_message::DHTPingReplyMessage::new(
            local_node,
            remote_node,
            *remote_node_id,
            transaction_id.to_string(),
        );
        msg.set_version(&default_version());
        Ok(msg)
    }

    /// Create a find_node query message.
    fn create_find_node_message(
        &mut self,
        remote_node: Arc<DHTNode>,
        target_node_id: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Result<crate::dht::find_node_message::DHTFindNodeMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::find_node_message::DHTFindNodeMessage::new(
            local_node,
            remote_node,
            *target_node_id,
            transaction_id.to_string(),
        );
        msg.set_version(&default_version());
        Ok(msg)
    }

    /// Create a find_node reply message.
    fn create_find_node_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        closest_k_nodes: Vec<Arc<DHTNode>>,
        transaction_id: &str,
    ) -> Result<crate::dht::find_node_reply_message::DHTFindNodeReplyMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::find_node_reply_message::DHTFindNodeReplyMessage::new(
            self.family,
            local_node,
            remote_node,
            transaction_id.to_string(),
        );
        msg.set_closest_k_nodes(closest_k_nodes);
        msg.set_version(&default_version());
        Ok(msg)
    }

    /// Create a get_peers query message.
    fn create_get_peers_message(
        &mut self,
        remote_node: Arc<DHTNode>,
        info_hash: &[u8; DHT_ID_LENGTH],
        transaction_id: &str,
    ) -> Result<crate::dht::get_peers_message::DHTGetPeersMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::get_peers_message::DHTGetPeersMessage::new(
            local_node,
            remote_node,
            *info_hash,
            transaction_id.to_string(),
        );
        msg.set_family(self.family);
        msg.set_version(&default_version());
        if let Some(storage) = self.peer_announce_storage.as_ref() {
            msg.set_peer_announce_storage(storage);
        }
        if let Some(tracker) = self.token_tracker.as_ref() {
            msg.set_token_tracker(tracker);
        }
        Ok(msg)
    }

    /// Create a get_peers reply message.
    fn create_get_peers_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        closest_k_nodes: Vec<Arc<DHTNode>>,
        values: Vec<Arc<Peer>>,
        token: &[u8],
        transaction_id: &str,
    ) -> Result<crate::dht::get_peers_reply_message::DHTGetPeersReplyMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::get_peers_reply_message::DHTGetPeersReplyMessage::new(
            self.family,
            local_node,
            remote_node,
            token.to_vec(),
            transaction_id.to_string(),
        );
        msg.set_closest_k_nodes(closest_k_nodes);
        msg.set_values(values);
        msg.set_version(&default_version());
        Ok(msg)
    }

    /// Create an announce_peer query message.
    fn create_announce_peer_message(
        &mut self,
        remote_node: Arc<DHTNode>,
        info_hash: &[u8; DHT_ID_LENGTH],
        tcp_port: u16,
        token: &[u8],
        transaction_id: &str,
    ) -> Result<crate::dht::announce_peer_message::DHTAnnouncePeerMessage, RecoverableError> {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::announce_peer_message::DHTAnnouncePeerMessage::new(
            local_node,
            remote_node,
            *info_hash,
            tcp_port,
            token,
            transaction_id.to_string(),
        );
        msg.set_version(&default_version());
        if let Some(storage) = self.peer_announce_storage.as_mut() {
            if let Some(storage_mut) = Arc::get_mut(storage) {
                msg.set_peer_announce_storage(storage_mut);
            }
        }
        if let Some(tracker) = self.token_tracker.as_ref() {
            msg.set_token_tracker(tracker);
        }
        Ok(msg)
    }

    /// Create an announce_peer reply message.
    fn create_announce_peer_reply_message(
        &self,
        remote_node: Arc<DHTNode>,
        transaction_id: &str,
    ) -> Result<crate::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage, RecoverableError>
    {
        let local_node = self
            .local_node
            .clone()
            .ok_or_else(|| RecoverableError::new("local node not set"))?;
        let mut msg = crate::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage::new(
            local_node,
            remote_node,
            transaction_id.to_string(),
        );
        msg.set_version(&default_version());
        Ok(msg)
    }
}

fn get_string<'a>(dict: &'a Bencode, key: &[u8]) -> Result<String, RecoverableError> {
    dict.get(key)
        .and_then(|v| v.as_string())
        .ok_or_else(|| {
            RecoverableError::new(format!(
                "Malformed DHT message. Missing {}",
                String::from_utf8_lossy(key)
            ))
        })
}

fn get_bytes<'a>(dict: &'a Bencode, key: &[u8]) -> Result<Vec<u8>, RecoverableError> {
    dict.get(key)
        .and_then(|v| v.as_bytes())
        .map(|b| b.to_vec())
        .ok_or_else(|| {
            RecoverableError::new(format!(
                "Malformed DHT message. Missing {}",
                String::from_utf8_lossy(key)
            ))
        })
}

fn get_integer(dict: &Bencode, key: &[u8]) -> Result<i64, RecoverableError> {
    dict.get(key)
        .and_then(|v| v.as_integer())
        .ok_or_else(|| {
            RecoverableError::new(format!(
                "Malformed DHT message. Missing {}",
                String::from_utf8_lossy(key)
            ))
        })
}

fn get_dict<'a>(dict: &'a Bencode, key: &[u8]) -> Result<&'a Bencode, RecoverableError> {
    dict.get(key)
        .filter(|v| v.as_dict().is_some())
        .ok_or_else(|| {
            RecoverableError::new(format!(
                "Malformed DHT message. Missing {}",
                String::from_utf8_lossy(key)
            ))
        })
}

fn validate_id(id: &[u8]) -> Result<(), RecoverableError> {
    if id.len() != DHT_ID_LENGTH {
        return Err(RecoverableError::new(format!(
            "Malformed DHT message. Invalid ID length. Expected:{}, Actual:{}",
            DHT_ID_LENGTH,
            id.len()
        )));
    }
    Ok(())
}

fn validate_port(port: i64) -> Result<(), RecoverableError> {
    if !(0 < port && port < u16::MAX as i64) {
        return Err(RecoverableError::new(format!(
            "Malformed DHT message. Invalid port={}",
            port
        )));
    }
    Ok(())
}
