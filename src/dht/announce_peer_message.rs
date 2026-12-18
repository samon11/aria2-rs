// DHT Announce Peer Message - migrated from aria2 DHTAnnouncePeerMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::message_dispatcher::DHTMessageDispatcher;
use crate::dht::message_factory::DHTMessageFactory;
use crate::dht::node::DHTNode;
use crate::dht::peer_announce_storage::DHTPeerAnnounceStorage;
use crate::dht::token_tracker::DHTTokenTracker;

/// DHT announce_peer query message.
pub struct DHTAnnouncePeerMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    info_hash: [u8; DHT_ID_LENGTH],
    tcp_port: u16,
    token: Vec<u8>,
    transaction_id: String,
    version: String,
    dispatcher: *mut dyn DHTMessageDispatcher,
    factory: *mut dyn DHTMessageFactory,
    peer_announce_storage: *mut DHTPeerAnnounceStorage,
    token_tracker: *const DHTTokenTracker,
}

impl DHTAnnouncePeerMessage {
    /// Create a new announce_peer message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        info_hash: [u8; DHT_ID_LENGTH],
        tcp_port: u16,
        token: &[u8],
        transaction_id: String,
    ) -> Self {
        DHTAnnouncePeerMessage {
            local_node,
            remote_node,
            info_hash,
            tcp_port,
            token: token.to_vec(),
            transaction_id,
            version: String::new(),
            dispatcher: crate::dht::message::null_ptr(),
            factory: crate::dht::message::null_ptr(),
            peer_announce_storage: std::ptr::null_mut(),
            token_tracker: std::ptr::null(),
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
        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        a_map.insert(
            b"info_hash".to_vec(),
            Bencode::ByteArray(self.info_hash.to_vec()),
        );
        a_map.insert(b"port".to_vec(), Bencode::Integer(self.tcp_port as i64));
        a_map.insert(b"token".to_vec(), Bencode::ByteArray(self.token.clone()));
        let a = Bencode::Dict(a_map);
        encode_message(
            &self.transaction_id,
            &self.version,
            "q",
            vec![
                (key::Q, Bencode::ByteArray(b"announce_peer".to_vec())),
                (key::A, a),
            ],
        )
    }

    /// Get the info hash.
    pub fn get_info_hash(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.info_hash
    }

    /// Get the TCP port being announced.
    pub fn get_tcp_port(&self) -> u16 {
        self.tcp_port
    }

    /// Get the token.
    pub fn get_token(&self) -> &[u8] {
        &self.token
    }

    /// Set the peer announce storage.
    pub fn set_peer_announce_storage(&mut self, storage: &mut DHTPeerAnnounceStorage) {
        self.peer_announce_storage = storage as *mut DHTPeerAnnounceStorage;
    }

    /// Set the message factory.
    pub fn set_message_factory(&mut self, factory: &mut dyn DHTMessageFactory) {
        self.factory = unsafe { std::mem::transmute(factory) };
    }

    /// Set the message dispatcher.
    pub fn set_message_dispatcher(&mut self, dispatcher: &mut dyn DHTMessageDispatcher) {
        self.dispatcher = unsafe { std::mem::transmute(dispatcher) };
    }

    /// Set the token tracker (used by [`validate`](Self::validate)).
    pub fn set_token_tracker(&mut self, token_tracker: &DHTTokenTracker) {
        self.token_tracker = unsafe { std::mem::transmute(token_tracker) };
    }

    /// Validate the token against the token tracker.
    ///
    /// Mirrors the C++ `validate`, which throws on an invalid token. Returns
    /// `true` when the token is valid (or no tracker is attached).
    pub fn validate(&self) -> bool {
        unsafe {
            if self.token_tracker.is_null() {
                return true;
            }
            let tracker = &*self.token_tracker;
            tracker.validate_token(
                &self.token,
                &self.info_hash,
                self.remote_node.get_ip_address(),
                self.remote_node.get_port(),
            )
        }
    }

    /// Do received action: record the peer announce and send back a reply.
    pub fn do_received_action(&mut self) {
        let dispatcher_ptr = self.dispatcher;
        let factory_ptr = self.factory;
        let peer_announce_storage_ptr = self.peer_announce_storage;
        let remote_node = self.remote_node.clone();
        let info_hash = self.info_hash;
        let tcp_port = self.tcp_port;
        let transaction_id = self.transaction_id.clone();
        unsafe {
            if dispatcher_ptr.is_null() || factory_ptr.is_null() || peer_announce_storage_ptr.is_null()
            {
                return;
            }
            let peer_announce_storage = &mut *peer_announce_storage_ptr;
            peer_announce_storage.add_peer_announce(
                &info_hash,
                remote_node.get_ip_address(),
                tcp_port,
            );
            let factory = &mut *factory_ptr;
            let dispatcher = &mut *dispatcher_ptr;
            if let Some(reply) =
                factory.create_announce_peer_reply_message(remote_node, &transaction_id)
            {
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

impl DHTMessage for DHTAnnouncePeerMessage {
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
        false
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        DHTAnnouncePeerMessage::do_received_action(self);
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht query announce_peer TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}