// Migrated from aria2 DHTGetPeersReplyMessageTest.cc
// Tests DHTGetPeersReplyMessage: bencoded message generation for IPv4 and IPv6.

use std::collections::BTreeMap;
use std::sync::Arc;

use aria2_rs::bittorrent::bencode::Bencode;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::dht::bucket::DHTBucket;
use aria2_rs::dht::constants::{
    AF_INET, AF_INET6, COMPACT_LEN_IPV4, COMPACT_LEN_IPV6, DHT_ID_LENGTH,
    DHT_TRANSACTION_ID_LENGTH,
};
use aria2_rs::dht::get_peers_reply_message::DHTGetPeersReplyMessage;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table_serializer::pack_compact;

/// Generate a deterministic transaction ID for testing.
fn generate_transaction_id() -> String {
    let tid = [0x01u8, 0x02, 0x03, 0x04];
    String::from_utf8_lossy(&tid).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ test: testGetBencodedMessage
    /// Creates local/remote DHTNode, generates a transaction ID, constructs
    /// DHTGetPeersReplyMessage(AF_INET, ...), sets version "A200", token,
    /// closest K nodes with IPv4 addresses, and peer values, then asserts
    /// getBencodedMessage() matches the expected bencoded dict.
    #[test]
    fn test_get_bencoded_message() {
        let local_node = Arc::new(DHTNode::new());
        let remote_node = Arc::new(DHTNode::new());
        let transaction_id = generate_transaction_id();
        let token = "token";

        let mut msg = DHTGetPeersReplyMessage::new(
            AF_INET,
            local_node.clone(),
            remote_node,
            token.as_bytes().to_vec(),
            transaction_id.clone(),
        );
        msg.set_version("A200");

        // Build compact node info for K nodes (IPv4)
        let mut compact_node_info: Vec<u8> = Vec::new();
        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let mut node = DHTNode::new();
            node.set_ip_address(&format!("192.168.0.{}", i + 1));
            node.set_port(6881 + i as u16);

            let mut buf = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buf, node.get_ip_address(), node.get_port());
            assert_eq!(compactlen, COMPACT_LEN_IPV4);
            compact_node_info.extend_from_slice(node.get_id());
            compact_node_info.extend_from_slice(&buf[..COMPACT_LEN_IPV4]);

            nodes.push(Arc::new(node));
        }
        msg.set_closest_k_nodes(nodes);

        // Build peer values
        let mut peers: Vec<Arc<Peer>> = Vec::new();
        let mut values_list: Vec<Bencode> = Vec::new();
        for i in 0..4 {
            let peer = Peer::new(&format!("192.168.0.{}", i + 1), 6881 + i as u16);
            let mut buffer = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buffer, peer.get_ip(), peer.get_port());
            assert_eq!(compactlen, COMPACT_LEN_IPV4);
            values_list.push(Bencode::ByteArray(buffer[..COMPACT_LEN_IPV4].to_vec()));
            peers.push(Arc::new(peer));
        }
        msg.set_values(peers);

        // Build expected bencoded dict
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(local_node.get_id().to_vec()),
        );
        r_map.insert(b"token".to_vec(), Bencode::ByteArray(token.as_bytes().to_vec()));
        r_map.insert(b"nodes".to_vec(), Bencode::ByteArray(compact_node_info));
        r_map.insert(b"values".to_vec(), Bencode::List(values_list));
        let mut dict: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        dict.insert(
            b"t".to_vec(),
            Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
        );
        dict.insert(b"v".to_vec(), Bencode::ByteArray(b"A200".to_vec()));
        dict.insert(b"y".to_vec(), Bencode::ByteArray(b"r".to_vec()));
        dict.insert(b"r".to_vec(), Bencode::Dict(r_map));
        let expected = Bencode::Dict(dict).encode();

        let msgbody = msg.get_bencoded_message();
        assert_eq!(expected, msgbody);
    }

    /// C++ test: testGetBencodedMessage6
    /// Same as test_get_bencoded_message but uses AF_INET6 with IPv6 node
    /// addresses ("2001::000N") and the "nodes6" key.
    #[test]
    fn test_get_bencoded_message6() {
        let local_node = Arc::new(DHTNode::new());
        let remote_node = Arc::new(DHTNode::new());
        let transaction_id = generate_transaction_id();
        let token = "token";

        let mut msg = DHTGetPeersReplyMessage::new(
            AF_INET6,
            local_node.clone(),
            remote_node,
            token.as_bytes().to_vec(),
            transaction_id.clone(),
        );
        msg.set_version("A200");

        // Build compact node info for K nodes (IPv6)
        let mut compact_node_info: Vec<u8> = Vec::new();
        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let mut node = DHTNode::new();
            node.set_ip_address(&format!("2001::000{}", i + 1));
            node.set_port(6881 + i as u16);

            let mut buf = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buf, node.get_ip_address(), node.get_port());
            assert_eq!(compactlen, COMPACT_LEN_IPV6);
            compact_node_info.extend_from_slice(node.get_id());
            compact_node_info.extend_from_slice(&buf[..COMPACT_LEN_IPV6]);

            nodes.push(Arc::new(node));
        }
        msg.set_closest_k_nodes(nodes);

        // Build peer values (IPv6)
        let mut peers: Vec<Arc<Peer>> = Vec::new();
        let mut values_list: Vec<Bencode> = Vec::new();
        for i in 0..4 {
            let peer = Peer::new(&format!("2001::100{}", i + 1), 6881 + i as u16);
            let mut buffer = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buffer, peer.get_ip(), peer.get_port());
            assert_eq!(compactlen, COMPACT_LEN_IPV6);
            values_list.push(Bencode::ByteArray(buffer[..COMPACT_LEN_IPV6].to_vec()));
            peers.push(Arc::new(peer));
        }
        msg.set_values(peers);

        // Build expected bencoded dict with "nodes6"
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(local_node.get_id().to_vec()),
        );
        r_map.insert(b"token".to_vec(), Bencode::ByteArray(token.as_bytes().to_vec()));
        r_map.insert(b"nodes6".to_vec(), Bencode::ByteArray(compact_node_info));
        r_map.insert(b"values".to_vec(), Bencode::List(values_list));
        let mut dict: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        dict.insert(
            b"t".to_vec(),
            Bencode::ByteArray(transaction_id.as_bytes().to_vec()),
        );
        dict.insert(b"v".to_vec(), Bencode::ByteArray(b"A200".to_vec()));
        dict.insert(b"y".to_vec(), Bencode::ByteArray(b"r".to_vec()));
        dict.insert(b"r".to_vec(), Bencode::Dict(r_map));
        let expected = Bencode::Dict(dict).encode();

        let msgbody = msg.get_bencoded_message();
        assert_eq!(expected, msgbody);
    }
}
