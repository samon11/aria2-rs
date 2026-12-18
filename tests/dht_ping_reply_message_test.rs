// Migrated from aria2 DHTPingReplyMessageTest.cc
// Tests DHTPingReplyMessage: bencoded message generation.

use std::collections::BTreeMap;
use std::sync::Arc;

use aria2_rs::bittorrent::bencode::Bencode;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::ping_reply_message::DHTPingReplyMessage;
use aria2_rs::dht::constants::{DHT_ID_LENGTH, DHT_TRANSACTION_ID_LENGTH};

/// Generate a deterministic transaction ID for testing.
fn generate_transaction_id() -> String {
    let tid = [0x01u8, 0x02, 0x03, 0x04];
    String::from_utf8_lossy(&tid).to_string()
}

/// Generate a deterministic node ID for testing.
fn generate_node_id() -> [u8; DHT_ID_LENGTH] {
    let mut id = [0u8; DHT_ID_LENGTH];
    id[0] = 0x42;
    id[DHT_ID_LENGTH - 1] = 0x99;
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ test: testGetBencodedMessage
    /// Creates a DHTPingReplyMessage with version "A200" and verifies the
    /// bencoded output matches the expected dict structure:
    ///   d1:t<tid>1:v4:A2001:y1:r1:r d2:id<nodeID>ee
    #[test]
    fn test_get_bencoded_message() {
        let local_node = Arc::new(DHTNode::new());
        let remote_node = Arc::new(DHTNode::new());
        let transaction_id = generate_transaction_id();
        let remote_node_id = generate_node_id();

        let mut msg = DHTPingReplyMessage::new(
            local_node,
            remote_node,
            remote_node_id,
            transaction_id.clone(),
        );
        msg.set_version("A200");

        let msgbody = msg.get_bencoded_message();

        // Build the expected bencoded dict:
        // d
        //   1:t <transactionID>
        //   1:v 4:A200
        //   1:y 1:r
        //   1:r d
        //         2:id <remoteNodeID>
        //       e
        // e
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(remote_node_id.to_vec()),
        );
        let mut dict: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        dict.insert(
            b"t".to_vec(),
            Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
        );
        dict.insert(b"v".to_vec(), Bencode::ByteArray(b"A200".to_vec()));
        dict.insert(b"y".to_vec(), Bencode::ByteArray(b"r".to_vec()));
        dict.insert(b"r".to_vec(), Bencode::Dict(r_map));
        let expected = Bencode::Dict(dict).encode();

        assert_eq!(expected, msgbody);
    }
}
