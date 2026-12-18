// DHT Message base types - migrated from aria2 DHTMessage.h / DHTAbstractMessage.h
//
// This module defines the `DHTMessage` trait shared by every DHT message and
// a small set of helpers for building the bencoded representation used on the
// wire.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::bittorrent::bencode::Bencode;
use crate::dht::node::DHTNode;

/// Bencode dictionary keys used by the DHT wire protocol.
pub mod key {
    /// Transaction ID.
    pub const T: &[u8] = b"t";
    /// Message type indicator: "q" (query), "r" (response), "e" (error).
    pub const Y: &[u8] = b"y";
    /// Version string.
    pub const V: &[u8] = b"v";
    /// Query method name (for queries).
    pub const Q: &[u8] = b"q";
    /// Query arguments (for queries).
    pub const A: &[u8] = b"a";
    /// Response body (for responses).
    pub const R: &[u8] = b"r";
    /// Node ID.
    pub const ID: &[u8] = b"id";
    /// Error list.
    pub const E: &[u8] = b"e";
}

/// Builds a `Bencode::ByteArray` from a string.
pub fn bytes_of(s: &str) -> Bencode {
    Bencode::ByteArray(s.as_bytes().to_vec())
}

/// Creates a null raw pointer to an unsized trait object.
///
/// `std::ptr::null_mut` only works for thin pointers; fat pointers (trait
/// objects) require zeroing both the data and vtable words. These pointers
/// are never dereferenced without an `is_null` check, mirroring the C++
/// raw-pointer-with-null semantics.
#[allow(invalid_value)]
pub fn null_ptr<T: ?Sized>() -> *mut T {
    unsafe { std::mem::MaybeUninit::<*mut T>::zeroed().assume_init() }
}

/// Builds the top-level bencoded dictionary shared by all DHT messages.
///
/// `y` is the message-type indicator ("q", "r" or "e"). `extras` holds the
/// type-specific keys ("q"/"a" for queries, "r" for responses).
pub fn build_message_dict(
    transaction_id: &str,
    version: &str,
    y: &str,
    extras: Vec<(&[u8], Bencode)>,
) -> Bencode {
    let mut map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
    map.insert(
        key::T.to_vec(),
        Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
    );
    map.insert(key::V.to_vec(), bytes_of(version));
    map.insert(key::Y.to_vec(), bytes_of(y));
    for (k, v) in extras {
        map.insert(k.to_vec(), v);
    }
    Bencode::Dict(map)
}

/// Encodes a full DHT message (query or response) to its bencoded bytes.
pub fn encode_message(
    transaction_id: &str,
    version: &str,
    y: &str,
    extras: Vec<(&[u8], Bencode)>,
) -> Vec<u8> {
    build_message_dict(transaction_id, version, y, extras).encode()
}

/// Base trait for DHT messages.
///
/// Mirrors the C++ `DHTMessage` interface. Note that the `Send` bound present
/// in the original migration stub was dropped: concrete query/reply messages
/// hold borrowed dispatcher/factory/routing-table references (mirroring the
/// C++ raw pointers), which are not `Send`. All DHT message handling in this
/// migration is single-threaded.
pub trait DHTMessage {
    /// Get the transaction ID.
    fn get_transaction_id(&self) -> &str;

    /// Get the remote node.
    fn get_remote_node(&self) -> &Arc<DHTNode>;

    /// Get a mutable reference to the remote node.
    fn get_remote_node_mut(&mut self) -> &mut Arc<DHTNode>;

    /// Get the local node.
    fn get_local_node(&self) -> &Arc<DHTNode>;

    /// Get the message type.
    fn get_message_type(&self) -> &str;

    /// Check if this is a reply.
    fn is_reply(&self) -> bool;

    /// Send the message.
    fn send(&self) -> bool;

    /// Do received action.
    fn do_received_action(&mut self);

    /// Convert to string.
    fn to_string_repr(&self) -> String;

    /// Allows downcasting a `dyn DHTMessage` back to its concrete type.
    ///
    /// Mirrors the C++ `dynamic_cast` used by the message-factory tests to
    /// inspect type-specific fields of the message produced by the factory.
    fn as_any(&self) -> &dyn std::any::Any;
}

/// Mock DHT message for testing.
pub struct MockDHTMessage {
    local_node: Arc<DHTNode>,
    remote_node: Arc<DHTNode>,
    transaction_id: String,
    message_type: String,
    is_reply: bool,
}

impl MockDHTMessage {
    pub fn new(
        local_node: Arc<DHTNode>,
        remote_node: Arc<DHTNode>,
        message_type: Option<&str>,
        transaction_id: Option<&str>,
    ) -> Self {
        MockDHTMessage {
            local_node,
            remote_node,
            transaction_id: transaction_id.unwrap_or("").to_string(),
            message_type: message_type.unwrap_or("mock").to_string(),
            is_reply: false,
        }
    }

    pub fn set_reply(&mut self, f: bool) {
        self.is_reply = f;
    }
}

impl DHTMessage for MockDHTMessage {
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
        &self.message_type
    }

    fn is_reply(&self) -> bool {
        self.is_reply
    }

    fn send(&self) -> bool {
        true
    }

    fn do_received_action(&mut self) {
        // No-op for mock
    }

    fn to_string_repr(&self) -> String {
        "MockDHTMessage".to_string()
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}