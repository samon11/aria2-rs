// Migrated from aria2 DHTRoutingTableDeserializerTest.cc
// Tests DHTRoutingTableDeserializer: round-tripping a serialized routing
// table and skipping entries with non-numerical hostnames.

use std::sync::Arc;

use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table_deserializer::DHTRoutingTableDeserializer;
use aria2_rs::dht::routing_table_serializer::{
    DHTRoutingTableSerializer, AF_INET, AF_INET6,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTRoutingTableDeserializerTest::testDeserialize.
    #[test]
    fn test_deserialize() {
        let local_node = Arc::new(DHTNode::new());

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..3usize {
            let mut n = DHTNode::new();
            n.set_ip_address(&format!("192.168.0.{}", i + 1));
            n.set_port(6881 + i as u16);
            nodes.push(Arc::new(n));
        }
        {
            let mut n = DHTNode::new_with_id(*nodes[1].get_id());
            n.set_ip_address("non-numerical-name");
            n.set_port(nodes[1].get_port());
            nodes[1] = Arc::new(n);
        }

        let mut s = DHTRoutingTableSerializer::new(AF_INET);
        s.set_local_node(local_node.clone());
        s.set_nodes(nodes.clone());

        let filename = std::env::temp_dir().join("aria2_dht_deserializer_test.bin");
        let filename = filename.to_str().unwrap();
        s.serialize(filename).unwrap();

        let mut d = DHTRoutingTableDeserializer::new(AF_INET);
        d.deserialize(filename).unwrap();

        assert_eq!(d.get_local_node().unwrap().get_id(), local_node.get_id());
        assert_eq!(d.get_nodes().len(), 2);
        assert_eq!(d.get_nodes()[0].get_ip_address(), "192.168.0.1");
        assert_eq!(d.get_nodes()[0].get_port(), 6881);
        assert_eq!(d.get_nodes()[0].get_id(), nodes[0].get_id());
        assert_eq!(d.get_nodes()[1].get_ip_address(), "192.168.0.3");
        assert_eq!(d.get_nodes()[1].get_port(), 6883);
        assert_eq!(d.get_nodes()[1].get_id(), nodes[2].get_id());
    }

    /// Mirrors DHTRoutingTableDeserializerTest::testDeserialize6.
    #[test]
    fn test_deserialize6() {
        let local_node = Arc::new(DHTNode::new());

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..3usize {
            let mut n = DHTNode::new();
            n.set_ip_address(&format!("2001::100{}", i + 1));
            n.set_port(6881 + i as u16);
            nodes.push(Arc::new(n));
        }
        {
            let mut n = DHTNode::new_with_id(*nodes[1].get_id());
            n.set_ip_address("non-numerical-name");
            n.set_port(nodes[1].get_port());
            nodes[1] = Arc::new(n);
        }

        let mut s = DHTRoutingTableSerializer::new(AF_INET6);
        s.set_local_node(local_node.clone());
        s.set_nodes(nodes.clone());

        let filename = std::env::temp_dir().join("aria2_dht_deserializer6_test.bin");
        let filename = filename.to_str().unwrap();
        s.serialize(filename).unwrap();

        let mut d = DHTRoutingTableDeserializer::new(AF_INET6);
        d.deserialize(filename).unwrap();

        assert_eq!(d.get_local_node().unwrap().get_id(), local_node.get_id());
        assert_eq!(d.get_nodes().len(), 2);
        assert_eq!(d.get_nodes()[0].get_ip_address(), "2001::1001");
        assert_eq!(d.get_nodes()[0].get_port(), 6881);
        assert_eq!(d.get_nodes()[0].get_id(), nodes[0].get_id());
        assert_eq!(d.get_nodes()[1].get_ip_address(), "2001::1003");
        assert_eq!(d.get_nodes()[1].get_port(), 6883);
        assert_eq!(d.get_nodes()[1].get_id(), nodes[2].get_id());
    }
}