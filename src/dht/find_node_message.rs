// DHT Find Node Message - migrated from aria2 DHTFindNodeMessage.h/.cc

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::message::{encode_message, key, DHTMessage};
use crate::dht::message_dispatcher::DHTMessageDispatcher;
use crate::dht::message_factory::DHTMessageFactory;
use crate::dht::node::DHTNode;
use crate::dht::routing_table::DHTRoutingTable;

/// DHT find_node query message.
pub struct DHTFindNodeMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    target_node_id: [u8; DHT_ID_LENGTH],
    transaction_id: String,
    version: String,
    dispatcher: *mut dyn DHTMessageDispatcher,
    factory: *mut dyn DHTMessageFactory,
    routing_table: *mut DHTRoutingTable,
}

impl DHTFindNodeMessage {
    /// Create a new find_node message.
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        target_node_id: [u8; DHT_ID_LENGTH],
        transaction_id: String,
    ) -> Self {
        DHTFindNodeMessage {
            local_node,
            remote_node,
            target_node_id,
            transaction_id,
            version: String::new(),
            dispatcher: crate::dht::message::null_ptr(),
            factory: crate::dht::message::null_ptr(),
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

    /// Get the bencoded message.
    pub fn get_bencoded_message(&self) -> Vec<u8> {
        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            key::ID.to_vec(),
            Bencode::ByteArray(self.local_node.get_id().to_vec()),
        );
        a_map.insert(
            b"target".to_vec(),
            Bencode::ByteArray(self.target_node_id.to_vec()),
        );
        let a = Bencode::Dict(a_map);
        encode_message(
            &self.transaction_id,
            &self.version,
            "q",
            vec![
                (key::Q, Bencode::ByteArray(b"find_node".to_vec())),
                (key::A, a),
            ],
        )
    }

    /// Get the target node ID.
    pub fn get_target_node_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.target_node_id
    }

    /// Set the message dispatcher.
    pub fn set_message_dispatcher(&mut self, dispatcher: &mut dyn DHTMessageDispatcher) {
        self.dispatcher = unsafe { std::mem::transmute(dispatcher) };
    }

    /// Set the message factory.
    pub fn set_message_factory(&mut self, factory: &mut dyn DHTMessageFactory) {
        self.factory = unsafe { std::mem::transmute(factory) };
    }

    /// Set the routing table.
    pub fn set_routing_table(&mut self, routing_table: &mut DHTRoutingTable) {
        self.routing_table = unsafe { std::mem::transmute(routing_table) };
    }

    /// Do received action: reply with the closest K nodes to the target.
    pub fn do_received_action(&mut self) {
        let dispatcher_ptr = self.dispatcher;
        let factory_ptr = self.factory;
        let routing_table_ptr = self.routing_table;
        let remote_node = self.remote_node.clone();
        let target_node_id = self.target_node_id;
        let transaction_id = self.transaction_id.clone();
        unsafe {
            if dispatcher_ptr.is_null() || factory_ptr.is_null() || routing_table_ptr.is_null() {
                return;
            }
            let routing_table = &mut *routing_table_ptr;
            let nodes = routing_table.get_closest_k_nodes(&target_node_id);
            let factory = &mut *factory_ptr;
            let dispatcher = &mut *dispatcher_ptr;
            if let Some(reply) =
                factory.create_find_node_reply_message(remote_node, nodes, &transaction_id)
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

impl DHTMessage for DHTFindNodeMessage {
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
        false
    }

    fn send(&self) -> bool {
        false
    }

    fn do_received_action(&mut self) {
        DHTFindNodeMessage::do_received_action(self);
    }

    fn to_string_repr(&self) -> String {
        format!(
            "dht query find_node TransactionID={} Remote:{}",
            self.transaction_id,
            self.remote_node.get_ip_address()
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}