// Migrated from aria2 DHTMessageFactoryImplTest.cc
// Tests DHTMessageFactoryImpl: creating DHT messages from bencoded dictionaries.
//
// The C++ test suite contains 11 test methods:
//   testCreatePingMessage, testCreatePingReplyMessage,
//   testCreateFindNodeMessage, testCreateFindNodeReplyMessage,
//   testCreateFindNodeReplyMessage6, testCreateGetPeersMessage,
//   testCreateGetPeersReplyMessage, testCreateGetPeersReplyMessage6,
//   testCreateAnnouncePeerMessage, testCreateAnnouncePeerReplyMessage,
//   testReceivedErrorMessage

use std::collections::BTreeMap;
use std::sync::Arc;

use aria2_rs::bittorrent::bencode::Bencode;
use aria2_rs::dht::bucket::DHTBucket;
use aria2_rs::dht::constants::{
    AF_INET, AF_INET6, COMPACT_LEN_IPV4, COMPACT_LEN_IPV6, DHT_ID_LENGTH,
    DHT_TRANSACTION_ID_LENGTH,
};
use aria2_rs::dht::message::DHTMessage;
use aria2_rs::dht::message_factory_impl::DHTMessageFactoryImpl;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table::DHTRoutingTable;
use aria2_rs::dht::routing_table_serializer::pack_compact;

// Address family constants (re-exported from constants module for convenience)
const _AF_INET: i32 = AF_INET;
const _AF_INET6: i32 = AF_INET6;

/// Helper to create a test transaction ID (all 0xff bytes).
fn create_test_transaction_id() -> Vec<u8> {
    vec![0xff; DHT_TRANSACTION_ID_LENGTH]
}

/// Helper to create a test remote node ID (all 0x0f bytes).
fn create_test_remote_node_id() -> [u8; DHT_ID_LENGTH] {
    [0x0f; DHT_ID_LENGTH]
}

/// Helper to create a target node ID (all 0x11 bytes).
fn create_test_target_node_id() -> [u8; DHT_ID_LENGTH] {
    [0x11; DHT_ID_LENGTH]
}

/// Helper to create a test info hash (all 0x11 bytes).
fn create_test_info_hash() -> [u8; DHT_ID_LENGTH] {
    [0x11; DHT_ID_LENGTH]
}

/// Convert raw bytes to the lossy string form used for transaction IDs.
fn tid_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// Set up a DHTMessageFactoryImpl with local node and routing table (AF_INET).
fn setup_factory() -> (DHTMessageFactoryImpl, Arc<DHTNode>, Arc<DHTRoutingTable>) {
    let local_node = Arc::new(DHTNode::new());
    let mut factory = DHTMessageFactoryImpl::new(AF_INET);
    factory.set_local_node(local_node.clone());

    let routing_table = Arc::new(DHTRoutingTable::new(local_node.clone()));
    factory.set_routing_table(routing_table.clone());

    (factory, local_node, routing_table)
}

/// Set up a DHTMessageFactoryImpl with local node and routing table (AF_INET6).
fn setup_factory6() -> (DHTMessageFactoryImpl, Arc<DHTNode>, Arc<DHTRoutingTable>) {
    let local_node = Arc::new(DHTNode::new());
    let mut factory = DHTMessageFactoryImpl::new(AF_INET6);
    factory.set_local_node(local_node.clone());

    let routing_table = Arc::new(DHTRoutingTable::new(local_node.clone()));
    factory.set_routing_table(routing_table.clone());

    (factory, local_node, routing_table)
}

/// Create a remote node with IPv4 address and specific ID.
fn create_remote_node() -> Arc<DHTNode> {
    let mut node = DHTNode::new_with_id(create_test_remote_node_id());
    node.set_ip_address("192.168.0.1");
    node.set_port(6881);
    Arc::new(node)
}

/// Create a remote node with IPv6 address and specific ID.
fn create_remote_node6() -> Arc<DHTNode> {
    let mut node = DHTNode::new_with_id(create_test_remote_node_id());
    node.set_ip_address("2001::2001");
    node.set_port(6881);
    Arc::new(node)
}

/// Build a query dictionary: t, y=q, q=<method>, a=<args>.
fn build_query_dict(transaction_id: &[u8], method: &str, a: Bencode) -> Bencode {
    let mut map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
    map.insert(b"t".to_vec(), Bencode::ByteArray(transaction_id.to_vec()));
    map.insert(b"y".to_vec(), Bencode::ByteArray(b"q".to_vec()));
    map.insert(b"q".to_vec(), Bencode::ByteArray(method.as_bytes().to_vec()));
    map.insert(b"a".to_vec(), a);
    Bencode::Dict(map)
}

/// Build a response dictionary: t, y=r, r=<response>.
fn build_response_dict(transaction_id: &[u8], r: Bencode) -> Bencode {
    let mut map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
    map.insert(b"t".to_vec(), Bencode::ByteArray(transaction_id.to_vec()));
    map.insert(b"y".to_vec(), Bencode::ByteArray(b"r".to_vec()));
    map.insert(b"r".to_vec(), r);
    Bencode::Dict(map)
}

/// Build compact node info (id + compact address) for K nodes.
fn build_compact_nodes(family: i32, ip_prefix: &str) -> (Vec<u8>, Vec<Arc<DHTNode>>) {
    let clen = if family == AF_INET6 {
        COMPACT_LEN_IPV6
    } else {
        COMPACT_LEN_IPV4
    };
    let mut compact: Vec<u8> = Vec::new();
    let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
    for i in 0..DHTBucket::K {
        let mut node = DHTNode::new();
        node.set_ip_address(&format!("{}{}", ip_prefix, i + 1));
        node.set_port(6881 + i as u16);
        let mut buf = [0u8; COMPACT_LEN_IPV6];
        let compactlen = pack_compact(&mut buf, node.get_ip_address(), node.get_port());
        assert_eq!(compactlen, clen);
        compact.extend_from_slice(node.get_id());
        compact.extend_from_slice(&buf[..clen]);
        nodes.push(Arc::new(node));
    }
    (compact, nodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aria2_rs::dht::announce_peer_message::DHTAnnouncePeerMessage;
    use aria2_rs::dht::announce_peer_reply_message::DHTAnnouncePeerReplyMessage;
    use aria2_rs::dht::find_node_message::DHTFindNodeMessage;
    use aria2_rs::dht::find_node_reply_message::DHTFindNodeReplyMessage;
    use aria2_rs::dht::get_peers_message::DHTGetPeersMessage;
    use aria2_rs::dht::get_peers_reply_message::DHTGetPeersReplyMessage;
    use aria2_rs::dht::ping_message::DHTPingMessage;
    use aria2_rs::dht::ping_reply_message::DHTPingReplyMessage;

    /// C++ test: testCreatePingMessage
    /// Verifies that creating a ping query message from a bencoded dict
    /// produces a DHTPingMessage with correct local node, remote node, and
    /// transaction ID.
    #[test]
    fn test_create_ping_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        let dict = build_query_dict(&transaction_id, "ping", Bencode::Dict(a_map));

        let r = factory
            .create_query_message(&dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTPingMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreatePingReplyMessage
    /// Verifies that creating a ping reply message from a bencoded dict
    /// produces a DHTPingReplyMessage with correct local node, remote node,
    /// and transaction ID.
    #[test]
    fn test_create_ping_reply_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("ping", &dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTPingReplyMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreateFindNodeMessage
    /// Verifies that creating a find_node query message produces a
    /// DHTFindNodeMessage with correct target node ID.
    #[test]
    fn test_create_find_node_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();
        let target_node_id = create_test_target_node_id();

        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        a_map.insert(
            b"target".to_vec(),
            Bencode::ByteArray(target_node_id.to_vec()),
        );
        let dict = build_query_dict(&transaction_id, "find_node", Bencode::Dict(a_map));

        let r = factory
            .create_query_message(&dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTFindNodeMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
        assert_eq!(m.get_target_node_id(), &target_node_id);
    }

    /// C++ test: testCreateFindNodeReplyMessage
    /// Verifies that creating a find_node reply message with compact node
    /// info produces a DHTFindNodeReplyMessage with 8 closest K nodes.
    #[test]
    fn test_create_find_node_reply_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let (compact, nodes) = build_compact_nodes(AF_INET, "192.168.0.");
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        r_map.insert(b"nodes".to_vec(), Bencode::ByteArray(compact));
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("find_node", &dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTFindNodeReplyMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(m.get_closest_k_nodes().len(), DHTBucket::K);
        assert_eq!(
            m.get_closest_k_nodes()[0].get_id(),
            nodes[0].get_id()
        );
        assert_eq!(
            m.get_closest_k_nodes()[DHTBucket::K - 1].get_id(),
            nodes[DHTBucket::K - 1].get_id()
        );
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreateFindNodeReplyMessage6
    /// Same as testCreateFindNodeReplyMessage but for IPv6 (AF_INET6).
    #[test]
    fn test_create_find_node_reply_message6() {
        let (mut factory, local_node, _routing_table) = setup_factory6();
        let transaction_id = create_test_transaction_id();

        let (compact, nodes) = build_compact_nodes(AF_INET6, "2001::000");
        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        r_map.insert(b"nodes6".to_vec(), Bencode::ByteArray(compact));
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("find_node", &dict, "2001::2001", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTFindNodeReplyMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(m.get_closest_k_nodes().len(), DHTBucket::K);
        assert_eq!(
            m.get_closest_k_nodes()[0].get_id(),
            nodes[0].get_id()
        );
        assert_eq!(
            m.get_closest_k_nodes()[DHTBucket::K - 1].get_id(),
            nodes[DHTBucket::K - 1].get_id()
        );
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreateGetPeersMessage
    /// Verifies that creating a get_peers query message produces a
    /// DHTGetPeersMessage with correct info hash.
    #[test]
    fn test_create_get_peers_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();
        let info_hash = create_test_info_hash();

        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        a_map.insert(
            b"info_hash".to_vec(),
            Bencode::ByteArray(info_hash.to_vec()),
        );
        let dict = build_query_dict(&transaction_id, "get_peers", Bencode::Dict(a_map));

        let r = factory
            .create_query_message(&dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTGetPeersMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
        assert_eq!(m.get_info_hash(), &info_hash);
    }

    /// C++ test: testCreateGetPeersReplyMessage
    /// Verifies that creating a get_peers reply message with nodes and values
    /// produces a DHTGetPeersReplyMessage with correct token, closest nodes,
    /// and peer values.
    #[test]
    fn test_create_get_peers_reply_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let (compact, nodes) = build_compact_nodes(AF_INET, "192.168.0.");
        let mut values_list: Vec<Bencode> = Vec::new();
        let mut peers: Vec<(String, u16)> = Vec::new();
        for i in 0..4 {
            let ip = format!("192.168.0.{}", i + 1);
            let port = 6881 + i as u16;
            let mut buf = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buf, &ip, port);
            assert_eq!(compactlen, COMPACT_LEN_IPV4);
            values_list.push(Bencode::ByteArray(buf[..COMPACT_LEN_IPV4].to_vec()));
            peers.push((ip, port));
        }

        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        r_map.insert(b"nodes".to_vec(), Bencode::ByteArray(compact));
        r_map.insert(b"values".to_vec(), Bencode::List(values_list));
        r_map.insert(b"token".to_vec(), Bencode::ByteArray(b"token".to_vec()));
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("get_peers", &dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTGetPeersReplyMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(String::from_utf8_lossy(m.get_token()), "token");
        assert_eq!(m.get_closest_k_nodes().len(), DHTBucket::K);
        assert_eq!(
            m.get_closest_k_nodes()[0].get_id(),
            nodes[0].get_id()
        );
        assert_eq!(
            m.get_closest_k_nodes()[DHTBucket::K - 1].get_id(),
            nodes[DHTBucket::K - 1].get_id()
        );
        assert_eq!(m.get_values().len(), 4);
        for (i, (ip, port)) in peers.iter().enumerate() {
            assert_eq!(m.get_values()[i].get_ip(), ip.as_str());
            assert_eq!(m.get_values()[i].get_port(), *port);
        }
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreateGetPeersReplyMessage6
    /// Same as testCreateGetPeersReplyMessage but for IPv6 (AF_INET6).
    #[test]
    fn test_create_get_peers_reply_message6() {
        let (mut factory, local_node, _routing_table) = setup_factory6();
        let transaction_id = create_test_transaction_id();

        let (compact, nodes) = build_compact_nodes(AF_INET6, "2001::000");
        let mut values_list: Vec<Bencode> = Vec::new();
        let mut peers: Vec<(String, u16)> = Vec::new();
        for i in 0..4 {
            let ip = format!("2001::100{}", i + 1);
            let port = 6881 + i as u16;
            let mut buf = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut buf, &ip, port);
            assert_eq!(compactlen, COMPACT_LEN_IPV6);
            values_list.push(Bencode::ByteArray(buf[..COMPACT_LEN_IPV6].to_vec()));
            peers.push((ip, port));
        }

        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        r_map.insert(b"nodes6".to_vec(), Bencode::ByteArray(compact));
        r_map.insert(b"values".to_vec(), Bencode::List(values_list));
        r_map.insert(b"token".to_vec(), Bencode::ByteArray(b"token".to_vec()));
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("get_peers", &dict, "2001::2001", 6881)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTGetPeersReplyMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(String::from_utf8_lossy(m.get_token()), "token");
        assert_eq!(m.get_closest_k_nodes().len(), DHTBucket::K);
        assert_eq!(
            m.get_closest_k_nodes()[0].get_id(),
            nodes[0].get_id()
        );
        assert_eq!(
            m.get_closest_k_nodes()[DHTBucket::K - 1].get_id(),
            nodes[DHTBucket::K - 1].get_id()
        );
        assert_eq!(m.get_values().len(), 4);
        for (i, (ip, port)) in peers.iter().enumerate() {
            assert_eq!(m.get_values()[i].get_ip(), ip.as_str());
            assert_eq!(m.get_values()[i].get_port(), *port);
        }
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testCreateAnnouncePeerMessage
    /// Verifies that creating an announce_peer query message produces a
    /// DHTAnnouncePeerMessage with correct token, info hash, and TCP port.
    #[test]
    fn test_create_announce_peer_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();
        let info_hash = create_test_info_hash();
        let token = "ffff";
        let port: u16 = 6881;

        let mut a_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        a_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        a_map.insert(
            b"info_hash".to_vec(),
            Bencode::ByteArray(info_hash.to_vec()),
        );
        a_map.insert(b"port".to_vec(), Bencode::Integer(port as i64));
        a_map.insert(b"token".to_vec(), Bencode::ByteArray(token.as_bytes().to_vec()));
        let dict = build_query_dict(&transaction_id, "announce_peer", Bencode::Dict(a_map));

        let r = factory
            .create_query_message(&dict, "192.168.0.1", 6882)
            .unwrap();
        let m = r.as_any().downcast_ref::<DHTAnnouncePeerMessage>().unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(m.get_token(), token.as_bytes());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
        assert_eq!(m.get_info_hash(), &info_hash);
        assert_eq!(m.get_tcp_port(), port);
    }

    /// C++ test: testCreateAnnouncePeerReplyMessage
    /// Verifies that creating an announce_peer reply message produces a
    /// DHTAnnouncePeerReplyMessage with correct local/remote nodes.
    #[test]
    fn test_create_announce_peer_reply_message() {
        let (mut factory, local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let mut r_map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        r_map.insert(
            b"id".to_vec(),
            Bencode::ByteArray(create_test_remote_node_id().to_vec()),
        );
        let dict = build_response_dict(&transaction_id, Bencode::Dict(r_map));

        let r = factory
            .create_response_message("announce_peer", &dict, "192.168.0.1", 6881)
            .unwrap();
        let m = r
            .as_any()
            .downcast_ref::<DHTAnnouncePeerReplyMessage>()
            .unwrap();

        assert_eq!(m.get_local_node().get_id(), local_node.get_id());
        assert_eq!(m.get_remote_node().get_id(), &create_test_remote_node_id());
        assert_eq!(
            tid_string(m.get_transaction_id().as_bytes()),
            tid_string(&transaction_id)
        );
    }

    /// C++ test: testReceivedErrorMessage
    /// Verifies that an error message (y=e) causes an error to be returned.
    #[test]
    fn test_received_error_message() {
        let (mut factory, _local_node, _routing_table) = setup_factory();
        let transaction_id = create_test_transaction_id();

        let mut e_list: Vec<Bencode> = Vec::new();
        e_list.push(Bencode::Integer(404));
        e_list.push(Bencode::ByteArray(b"Not found".to_vec()));

        let mut map: BTreeMap<Vec<u8>, Bencode> = BTreeMap::new();
        map.insert(b"t".to_vec(), Bencode::ByteArray(transaction_id.to_vec()));
        map.insert(b"y".to_vec(), Bencode::ByteArray(b"e".to_vec()));
        map.insert(b"e".to_vec(), Bencode::List(e_list));
        let dict = Bencode::Dict(map);

        let result = factory.create_response_message("announce_peer", &dict, "192.168.0.1", 6881);
        assert!(result.is_err());
    }
}
