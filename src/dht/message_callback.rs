// DHT Message Callback - migrated from aria2 DHTMessageCallback.h
// Stub implementation.

use std::sync::Arc;
use crate::dht::node::DHTNode;
use crate::dht::ping_reply_message::DHTPingReplyMessage;

/// Trait for DHT message callbacks.
///
/// The `Send` bound was dropped (see [`crate::dht::message::DHTMessage`]).
pub trait DHTMessageCallback {
    /// Visit a ping reply message.
    fn visit_ping_reply(&mut self, _message: &DHTPingReplyMessage) {}

    /// Called on timeout.
    fn on_timeout(&mut self, _remote_node: Arc<DHTNode>) {}
}

/// Mock DHT message callback for testing.
pub struct MockDHTMessageCallback;

impl MockDHTMessageCallback {
    pub fn new() -> Self {
        MockDHTMessageCallback
    }
}

impl DHTMessageCallback for MockDHTMessageCallback {}