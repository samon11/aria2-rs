// Migrated from aria2 DHTPingMessageTest.cc
// Tests DHTPingMessage: bencoded message generation and received action handling.

use std::collections::BTreeMap;
use std::sync::Arc;

use aria2_rs::bittorrent::bencode::Bencode;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::ping_message::DHTPingMessage;
use aria2_rs::dht::message_dispatcher::MockDHTMessageDispatcher;
use aria2_rs::dht::message_factory::{DHTMessageFactory, MockDHTMessageFactory};
use aria2_rs::dht::constants::{DHT_ID_LENGTH, DHT_TRANSACTION_ID_LENGTH};

/// Generate a deterministic transaction ID for testing.
fn generate_transaction_id() -> String {
    let tid = [0x01u8, 0x02, 0x03, 0x04];
    String::from_utf8_lossy(&tid).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ test: testGetBencodedMessage
    /// Creates a DHTPingMessage, sets version "A200", and verifies the bencoded
    /// output matches the expected dict structure:
    ///   d1:t<tid>1:v4:A2001:y1:q1:q4:ping1:a d2:id<localNodeID>ee
    #[test]
    fn test_get_bencoded_message() {
        let local_node = Arc::new(DHTNode::new());
        let remote_node = Arc::new(DHTNode::new());
        let transaction_id = generate_transaction_id();

        let mut msg = DHTPingMessage::new(
            local_node.clone(),
            remote_node,
            transaction_id.clone(),
        );
        msg.set_version("A200");

        let msgbody = msg.get_bencoded_message();

        // Build the expected bencoded dict:
        // d
        //   1:t <transactionID>
        //   1:v 4:A200
        //   1:y 1:q
        //   1:q 4:ping
        //   1:a d
        //         2:id <localNodeID>
        //       e
        // e
        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(local_node.get_id().to_vec()),
        );
        let mut dict: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        dict.insert(
            b"t".to_vec(),
            Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
        );
        dict.insert(b"v".to_vec(), Bencode::ByteArray(b"A200".to_vec()));
        dict.insert(b"y".to_vec(), Bencode::ByteArray(b"q".to_vec()));
        dict.insert(b"q".to_vec(), Bencode::ByteArray(b"ping".to_vec()));
        dict.insert(b"a".to_vec(), Bencode::Dict(a_map));
        let expected = Bencode::Dict(dict).encode();

        assert_eq!(expected, msgbody);
    }

    /// C++ test: testDoReceivedAction
    /// Creates a DHTPingMessage with mock dispatcher and factory, calls
    /// do_received_action, and verifies that a DHTPingReplyMessage is queued
    /// with correct local node, remote node, message type "ping", and
    /// transaction ID.
    #[test]
    fn test_do_received_action() {
        let local_node = Arc::new(DHTNode::new());
        let mut remote_node = DHTNode::new();
        remote_node.set_ip_address("192.168.0.1");
        remote_node.set_port(6881);
        let remote_node = Arc::new(remote_node);

        let transaction_id = generate_transaction_id();

        let mut dispatcher = MockDHTMessageDispatcher::new();
        let mut factory = MockDHTMessageFactory::new();
        factory.set_local_node(local_node.clone());

        let mut msg = DHTPingMessage::new(
            local_node.clone(),
            remote_node.clone(),
            transaction_id.clone(),
        );
        msg.set_message_dispatcher(&mut dispatcher);
        msg.set_message_factory(&mut factory);

        msg.do_received_action();

        // Should have queued 1 message (the ping reply)
        assert_eq!(dispatcher.message_queue.len(), 1);
        let queued = &dispatcher.message_queue[0].message;
        assert_eq!(queued.get_message_type(), "ping");
        assert_eq!(queued.get_transaction_id(), transaction_id);
        assert!(queued.is_reply());
        assert_eq!(
            queued.get_local_node().get_id(),
            local_node.get_id()
        );
        assert_eq!(
            queued.get_remote_node().get_id(),
            remote_node.get_id()
        );
    }
}
