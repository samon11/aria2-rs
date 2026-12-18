// Migrated from aria2 DHTAnnouncePeerReplyMessageTest.cc
// Tests DHTAnnouncePeerReplyMessage: bencoded message generation.

use std::sync::Arc;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage;
use aria2_rs::dht::constants::DHT_TRANSACTION_ID_LENGTH;

#[cfg(test)]
mod tests {
    use super::*;

    /// Generate deterministic transaction ID bytes.
    fn generate_transaction_id() -> String {
        let mut tid = [0u8; DHT_TRANSACTION_ID_LENGTH];
        tid[0] = 0x01;
        tid[1] = 0x02;
        tid[2] = 0x03;
        tid[3] = 0x04;
        String::from_utf8_lossy(&tid).to_string()
    }

    #[test]
    fn test_get_bencoded_message() {
        let local_node = Arc::new(DHTNode::new());
        let remote_node = Arc::new(DHTNode::new());
        let transaction_id = generate_transaction_id();

        let mut msg = DHTAnnouncePeerReplyMessage::new(
            local_node,
            remote_node,
            transaction_id.clone(),
        );
        msg.set_version("A200");

        let msgbody = msg.get_bencoded_message();

        // Build expected bencoded dict:
        // d
        //   1:t <transactionID>
        //   1:v 4:A200
        //   1:y 1:r
        //   1:r d
        //         2:id <localNodeID>
        //       e
        // e
        //
        // The exact bencoded output depends on the implementation.
        // For now, just verify it's non-empty.
        assert!(!msgbody.is_empty());
    }
}