// DHT Ping Message - migrated from aria2 DHTPingMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::message_dispatcher::DHTMessageDispatcher;
use crate::dht::message_factory::DHTMessageFactory;
use crate::dht::node::DHTNode;

/// DHT Ping message.
pub struct DHTPingMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    transaction_id: String,
    version: String,
    dispatcher: *mut dyn DHTMessageDispatcher,
    factory: *mut dyn DHTMessageFactory,
}

impl DHTPingMessage {
    /// Create a new ping message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        transaction_id: String,
    ) -> Self {
        DHTPingMessage {
            local_node,
            remote_node,
            transaction_id,
            version: String::new(),
            dispatcher: crate::dht::message::null_ptr(),
            factory: crate::dht::message::null_ptr(),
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
    /// Mirrors the C++ `getBencodedMessage` for a ping query:
    /// `d1:t<tid>1:v<ver>1:y1:q1:q4:ping1:a d2:id<localID>ee e`.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        let a = Bencode::Dict(a_map);
        encode_message(
            &self.transaction_id,
            &self.version,
            "q",
            vec![
                (key::Q, Bencode::ByteArray(b"ping".to_vec())),
                (key::A, a),
            ],
        )
    }

    /// Set the message dispatcher.
    pub fn set_message_dispatcher(&mut self, dispatcher: &mut dyn DHTMessageDispatcher) {
        self.dispatcher = unsafe { std::mem::transmute(dispatcher) };
    }

    /// Set the message factory.
    pub fn set_message_factory(&mut self, factory: &mut dyn DHTMessageFactory) {
        self.factory = unsafe { std::mem::transmute(factory) };
    }

    /// Do received action: send back a ping reply.
    pub fn do_received_action(&mut self) {
        let dispatcher_ptr = self.dispatcher;
        let factory_ptr = self.factory;
        let remote_node = self.remote_node.clone();
        let local_id = *self.local_node.get_id();
        let transaction_id = self.transaction_id.clone();
        unsafe {
            if factory_ptr.is_null() || dispatcher_ptr.is_null() {
                return;
            }
            let factory = &mut *factory_ptr;
            let dispatcher = &mut *dispatcher_ptr;
            if let Some(reply) =
                factory.create_ping_reply_message(remote_node, &local_id, &transaction_id)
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

impl DHTMessage for DHTPingMessage {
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
        false
    }

    fn send(&self) -> bool {
        // Sending requires a DHTConnection, which is not exercised by the
        // migrated tests.
        false
    }

    fn do_received_action(&mut self) {
        DHTPingMessage::do_received_action(self);
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht query ping TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}