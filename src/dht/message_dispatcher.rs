// DHT Message Dispatcher - migrated from aria2 DHTMessageDispatcher.h
// Stub implementation.

use crate::dht::message::DHTMessage;

/// Trait for dispatching DHT messages.
///
/// The `Send` bound was dropped (see [`crate::dht::message::DHTMessage`]):
/// queued messages hold borrowed dispatcher/factory references and are not
/// `Send`.
pub trait DHTMessageDispatcher {
    /// Add a message to the queue.
    fn add_message_to_queue(&mut self, message: Box<dyn DHTMessage>);

    /// Send queued messages.
    fn send_messages(&mut self);

    /// Count messages in queue.
    fn count_message_in_queue(&self) -> usize;
}

/// Entry in the mock message dispatcher queue.
pub struct MockEntry {
    pub message: Box<dyn DHTMessage>,
}

/// Mock DHT message dispatcher for testing.
pub struct MockDHTMessageDispatcher {
    pub message_queue: Vec<MockEntry>,
}

impl MockDHTMessageDispatcher {
    pub fn new() -> Self {
        MockDHTMessageDispatcher {
            message_queue: Vec::new(),
        }
    }
}

impl DHTMessageDispatcher for MockDHTMessageDispatcher {
    fn add_message_to_queue(&mut self, message: Box<dyn DHTMessage>) {
        self.message_queue.push(MockEntry { message });
    }

    fn send_messages(&mut self) {
        // No-op for mock
    }

    fn count_message_in_queue(&self) -> usize {
        self.message_queue.len()
    }
}