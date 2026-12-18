// Integration tests for DHTUnknownMessage (migrated from aria2 DHTUnknownMessageTest.cc)
// Tests DHTUnknownMessage::toString() formatting for various data lengths.

use std::sync::Arc;

use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::unknown_message::DHTUnknownMessage;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTUnknownMessageTest::testToString.
    #[test]
    fn test_to_string() {
        let local_node = Arc::new(DHTNode::new());
        let ipaddr = "192.168.0.1";
        let port: u16 = 6881;

        {
            // data.size() > 8
            let data = b"chocolate";
            let msg = DHTUnknownMessage::new(local_node.clone(), data, ipaddr, port);
            assert_eq!(
                msg.to_string_repr(),
                "dht unknown Remote:192.168.0.1(6881) length=9, first 8 bytes(hex)=63686f636f6c6174"
            );
        }
        {
            // data.size() == 3
            let data = b"foo";
            let msg = DHTUnknownMessage::new(local_node, data, ipaddr, port);
            assert_eq!(
                msg.to_string_repr(),
                "dht unknown Remote:192.168.0.1(6881) length=3, first 8 bytes(hex)=666f6f"
            );
        }
    }
}