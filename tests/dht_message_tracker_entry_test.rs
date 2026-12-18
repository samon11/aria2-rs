// Migrated from aria2 DHTMessageTrackerEntryTest.cc
// Tests DHTMessageTrackerEntry: matching and timeout handling.

use std::sync::Arc;
use std::time::Duration;

use aria2_rs::dht::constants::DHT_MESSAGE_TIMEOUT;
use aria2_rs::dht::message::DHTMessage;
use aria2_rs::dht::message::MockDHTMessage;
use aria2_rs::dht::message_tracker_entry::DHTMessageTrackerEntry;
use aria2_rs::dht::node::DHTNode;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTMessageTrackerEntryTest::testMatch.
    ///
    /// Creates two MockDHTMessages with different remote nodes and a
    /// DHTMessageTrackerEntry from the first message. Verifies that
    /// matching the first message's transaction ID/IP/port returns true,
    /// and matching the second message's returns false.
    #[test]
    fn test_match() {
        let local_node = Arc::new(DHTNode::new());

        let mut r1 = DHTNode::new();
        r1.set_ip_address("192.168.0.1");
        r1.set_port(6881);
        let r1 = Arc::new(r1);

        let mut r2 = DHTNode::new();
        r2.set_ip_address("192.168.0.2");
        r2.set_port(6882);
        let r2 = Arc::new(r2);

        let m1 = MockDHTMessage::new(local_node.clone(), r1.clone(), Some("mock"), Some("1"));
        let m2 = MockDHTMessage::new(local_node, r2, Some("mock"), Some("2"));

        let entry = DHTMessageTrackerEntry::new(
            m1.get_remote_node().clone(),
            m1.get_transaction_id().to_string(),
            m1.get_message_type().to_string(),
            Duration::from_secs(DHT_MESSAGE_TIMEOUT),
            None,
        );

        assert!(entry.match_entry(
            m1.get_transaction_id(),
            m1.get_remote_node().get_ip_address(),
            m1.get_remote_node().get_port(),
        ));
        assert!(!entry.match_entry(
            m2.get_transaction_id(),
            m2.get_remote_node().get_ip_address(),
            m2.get_remote_node().get_port(),
        ));
        // Same transaction ID but wrong port must not match.
        assert!(!entry.match_entry(
            m1.get_transaction_id(),
            m1.get_remote_node().get_ip_address(),
            9999,
        ));
    }

    /// Mirrors DHTMessageTrackerEntryTest::testHandleTimeout.
    ///
    /// Empty test in C++ - placeholder for timeout handling.
    #[test]
    fn test_handle_timeout() {
        // Empty test in C++ - placeholder for timeout handling
    }
}
