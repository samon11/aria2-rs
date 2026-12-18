// DHT Get Peers Message - migrated from aria2 DHTGetPeersMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::constants::{AF_INET, DHT_ID_LENGTH};
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::message_dispatcher::DHTMessageDispatcher;
use crate::dht::message_factory::DHTMessageFactory;
use crate::dht::node::DHTNode;
use crate::dht::peer_announce_storage::DHTPeerAnnounceStorage;
use crate::dht::routing_table::DHTRoutingTable;
use crate::dht::token_tracker::DHTTokenTracker;

/// DHT get_peers query message.
pub struct DHTGetPeersMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    info_hash: [u8; DHT_ID_LENGTH],
    transaction_id: String,
    version: String,
    family: i32,
    dispatcher: *mut dyn DHTMessageDispatcher,
    factory: *mut dyn DHTMessageFactory,
    routing_table: *mut DHTRoutingTable,
    token_tracker: *const DHTTokenTracker,
    peer_announce_storage: *const DHTPeerAnnounceStorage,
}

impl DHTGetPeersMessage {
    /// Create a new get_peers message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        info_hash: [u8; DHT_ID_LENGTH],
        transaction_id: String,
    ) -> Self {
        DHTGetPeersMessage {
            local_node,
            remote_node,
            info_hash,
            transaction_id,
            version: String::new(),
            family: AF_INET,
            dispatcher: crate::dht::message::null_ptr(),
            factory: crate::dht::message::null_ptr(),
            routing_table: std::ptr::null_mut(),
            token_tracker: std::ptr::null(),
            peer_announce_storage: std::ptr::null(),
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

    /// Set the address family.
    pub fn set_family(&mut self, family: i32) {
        self.family = family;
    }

    /// Get the bencoded message.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        a_map.insert(
            b"info_hash".to_vec(),
            Bencode::ByteArray(self.info_hash.to_vec()),
        );
        let a = Bencode::Dict(a_map);
        encode_message(
            &self.transaction_id,
            &self.version,
            "q",
            vec![
                (key::Q, Bencode::ByteArray(b"get_peers".to_vec())),
                (key::A, a),
            ],
        )
    }

    /// Get the info hash.
    pub fn get_info_hash(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.info_hash
    }

    /// Set the routing table.
    pub fn set_routing_table(&mut self, routing_table: &mut DHTRoutingTable) {
        self.routing_table = unsafe { std::mem::transmute(routing_table) };
    }

    /// Set the token tracker.
    pub fn set_token_tracker(&mut self, token_tracker: &DHTTokenTracker) {
        self.token_tracker = unsafe { std::mem::transmute(token_tracker) };
    }

    /// Set the message dispatcher.
    pub fn set_message_dispatcher(&mut self, dispatcher: &mut dyn DHTMessageDispatcher) {
        self.dispatcher = unsafe { std::mem::transmute(dispatcher) };
    }

    /// Set the message factory.
    pub fn set_message_factory(&mut self, factory: &mut dyn DHTMessageFactory) {
        self.factory = unsafe { std::mem::transmute(factory) };
    }

    /// Set the peer announce storage.
    pub fn set_peer_announce_storage(&mut self, storage: &DHTPeerAnnounceStorage) {
        self.peer_announce_storage = storage as *const DHTPeerAnnounceStorage;
    }

    /// Do received action: reply with the closest K nodes and any known peers.
    pub fn do_received_action(&mut self) {
        let dispatcher_ptr = self.dispatcher;
        let factory_ptr = self.factory;
        let routing_table_ptr = self.routing_table;
        let token_tracker_ptr = self.token_tracker;
        let peer_announce_storage_ptr = self.peer_announce_storage;
        let remote_node = self.remote_node.clone();
        let info_hash = self.info_hash;
        let transaction_id = self.transaction_id.clone();
        unsafe {
            if dispatcher_ptr.is_null()
                || factory_ptr.is_null()
                || routing_table_ptr.is_null()
                || token_tracker_ptr.is_null()
                || peer_announce_storage_ptr.is_null()
            {
                return;
            }
            let token_tracker = &*token_tracker_ptr;
            let token = token_tracker.generate_token(
                &info_hash,
                remote_node.get_ip_address(),
                remote_node.get_port(),
            );
            let peer_announce_storage = &*peer_announce_storage_ptr;
            let mut peers = Vec::new();
            peer_announce_storage.get_peers(&mut peers, &info_hash);
            let routing_table = &*routing_table_ptr;
            let nodes = routing_table.get_closest_k_nodes(&info_hash);
            let factory = &mut *factory_ptr;
            let dispatcher = &mut *dispatcher_ptr;
            if let Some(reply) = factory.create_get_peers_reply_message(
                remote_node,
                nodes,
                peers,
                &token,
                &transaction_id,
            ) {
                dispatcher.add_message_to_queue(reply);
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
}

impl DHTMessage for DHTGetPeersMessage {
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
        false
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        DHTGetPeersMessage::do_received_action(self);
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht query get_peers TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}