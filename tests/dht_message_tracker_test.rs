// Migrated from aria2 DHTMessageTrackerTest.cc
// Tests DHTMessageTracker: message arrival handling and timeout.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use aria2_rs::bittorrent::bencode::Bencode;
use aria2_rs::dht::constants::DHT_MESSAGE_TIMEOUT;
use aria2_rs::dht::message::DHTMessage;
use aria2_rs::dht::message::MockDHTMessage;
use aria2_rs::dht::message_factory::MockDHTMessageFactory;
use aria2_rs::dht::message_tracker::DHTMessageTracker;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table::DHTRoutingTable;

/// Build a response dictionary carrying the transaction ID under key "t".
fn make_response_dict(transaction_id: &str) -> Bencode {
    let mut map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
    map.insert(
        b"t".to_vec(),
        Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
    );
    Bencode::Dict(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTMessageTrackerTest::testMessageArrived.
    ///
    /// Creates a routing table and message tracker, adds 3 messages,
    /// then simulates message arrivals:
    /// - m2 arrives from correct IP/port: reply is Some, entry removed, count=2
    /// - m3 arrives from correct IP/port: reply is Some, entry removed, count=1
    /// - m1 arrives from wrong IP/port: reply is None
    #[test]
    fn test_message_arrived() {
        let local_node = Arc::new(DHTNode::new());
        let routing_table = Arc::new(DHTRoutingTable::new(local_node.clone()));
        let factory = Arc::new(
            MockDHTMessageFactory::new().with_local_node(local_node.clone()),
        );

        let mut r1 = DHTNode::new();
        r1.set_ip_address("192.168.0.1");
        r1.set_port(6881);
        let r1 = Arc::new(r1);
        let mut r2 = DHTNode::new();
        r2.set_ip_address("192.168.0.2");
        r2.set_port(6882);
        let r2 = Arc::new(r2);
        let mut r3 = DHTNode::new();
        r3.set_ip_address("192.168.0.3");
        r3.set_port(6883);
        let r3 = Arc::new(r3);

        let m1 = MockDHTMessage::new(local_node.clone(), r1, Some("mock"), Some("1"));
        let m2 = MockDHTMessage::new(local_node.clone(), r2.clone(), Some("mock"), Some("2"));
        let m3 = MockDHTMessage::new(local_node, r3.clone(), Some("mock"), Some("3"));

        let timeout = Duration::from_secs(DHT_MESSAGE_TIMEOUT);
        let mut tracker = DHTMessageTracker::new();
        tracker.set_routing_table(routing_table);
        tracker.set_message_factory(factory);
        tracker.add_message(&m1, timeout);
        tracker.add_message(&m2, timeout);
        tracker.add_message(&m3, timeout);

        {
            let dict = make_response_dict(m2.get_transaction_id());
            let reply = tracker.message_arrived(&dict, r2.get_ip_address(), r2.get_port());
            assert!(reply.is_some());
            assert!(tracker.get_entry_for(&m2).is_none());
            assert_eq!(tracker.count_entry(), 2);
        }
        {
            let dict = make_response_dict(m3.get_transaction_id());
            let reply = tracker.message_arrived(&dict, r3.get_ip_address(), r3.get_port());
            assert!(reply.is_some());
            assert!(tracker.get_entry_for(&m3).is_none());
            assert_eq!(tracker.count_entry(), 1);
        }
        {
            let dict = make_response_dict(m1.get_transaction_id());
            let reply = tracker.message_arrived(&dict, "192.168.1.100", 6889);
            assert!(reply.is_none());
        }
    }

    /// Mirrors DHTMessageTrackerTest::testHandleTimeout.
    ///
    /// Empty test in C++ - placeholder for timeout handling.
    #[test]
    fn test_handle_timeout() {
        // Empty test in C++ - no implementation needed
    }
}
