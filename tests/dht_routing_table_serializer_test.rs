// Migrated from aria2 DHTRoutingTableSerializerTest.cc
// Tests DHTRoutingTableSerializer: the on-disk binary layout of the
// serialized routing table file (header, timestamp, local node, node
// entries with compact peer info).

use std::sync::Arc;

use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table_serializer::{
    unpack_compact, DHTRoutingTableSerializer, AF_INET, AF_INET6,
};

/// Sequential binary reader over the serialized file.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    fn read(&mut self, n: usize) -> &'a [u8] {
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        s
    }

    fn read_u8(&mut self) -> u8 {
        self.read(1)[0]
    }

    fn read_u32_be(&mut self) -> u32 {
        let b = self.read(4);
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    fn assert_zero(&mut self, n: usize) {
        assert!(
            self.read(n).iter().all(|&b| b == 0),
            "expected {} zero bytes at {}",
            n,
            self.pos - n
        );
    }

    fn eof(&self) -> bool {
        self.pos >= self.data.len()
    }
}

/// Checks the header + local node section, mirroring checkToLocalnode.
fn check_to_localnode(r: &mut Reader, local_node: &DHTNode) {
    // header
    assert_eq!(r.read_u8(), 0xa1);
    assert_eq!(r.read_u8(), 0xa2);
    assert_eq!(r.read_u8(), 0x02); // format ID
    r.assert_zero(3); // reserved
    assert_eq!(r.read_u8(), 0x00); // version high
    assert_eq!(r.read_u8(), 0x03); // version low
    // time (8 bytes) - not asserted
    r.read(8);
    // localnode: 8 bytes reserved
    r.assert_zero(8);
    // localnode ID
    assert_eq!(r.read(20), local_node.get_id());
    // 4 bytes reserved
    r.assert_zero(4);
}

fn check_num_nodes(r: &mut Reader, expected: u32) {
    assert_eq!(r.read_u32_be(), expected);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTRoutingTableSerializerTest::testSerialize.
    #[test]
    fn test_serialize() {
        let local_node = Arc::new(DHTNode::new());

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..3usize {
            let mut n = DHTNode::new();
            n.set_ip_address(&format!("192.168.0.{}", i + 1));
            n.set_port(6881 + i as u16);
            nodes.push(Arc::new(n));
        }
        // Overwrite node[1] with a non-numerical hostname. Build a fresh Arc
        // because the vector holds Arcs (shared ownership mirrors C++
        // shared_ptr).
        {
            let mut n = DHTNode::new_with_id(*nodes[1].get_id());
            n.set_ip_address("non-numerical-name");
            n.set_port(nodes[1].get_port());
            nodes[1] = Arc::new(n);
        }

        let mut s = DHTRoutingTableSerializer::new(AF_INET);
        s.set_local_node(local_node.clone());
        s.set_nodes(nodes.clone());

        let filename = std::env::temp_dir().join("aria2_dht_serializer_test.bin");
        let filename = filename.to_str().unwrap();
        s.serialize(filename).unwrap();

        let data = std::fs::read(filename).unwrap();
        let mut r = Reader::new(&data);

        check_to_localnode(&mut r, &local_node);
        check_num_nodes(&mut r, 3);
        r.assert_zero(4);

        // node[0]
        assert_eq!(r.read_u8(), 6); // compact peer format length
        r.assert_zero(7);
        let compact = r.read(6);
        let (ip, port) = unpack_compact(compact, AF_INET);
        assert_eq!(ip, "192.168.0.1");
        assert_eq!(port, 6881);
        r.assert_zero(2);
        r.assert_zero(16);
        assert_eq!(r.read(20), nodes[0].get_id());
        r.assert_zero(4);

        // node[1]: non-numerical hostname -> zero-filled compact peer
        assert_eq!(r.read_u8(), 6);
        r.assert_zero(7);
        r.assert_zero(6); // zero filled
        r.assert_zero(2);
        r.assert_zero(16);
        assert_eq!(r.read(20), nodes[1].get_id());
        r.assert_zero(4);

        // node[2]
        assert_eq!(r.read_u8(), 6);
        r.assert_zero(7);
        let compact = r.read(6);
        let (ip, port) = unpack_compact(compact, AF_INET);
        assert_eq!(ip, "192.168.0.3");
        assert_eq!(port, 6883);
        r.assert_zero(2);
        r.assert_zero(16);
        assert_eq!(r.read(20), nodes[2].get_id());
        r.assert_zero(4);

        // stream ends
        assert!(r.eof());
    }

    /// Mirrors DHTRoutingTableSerializerTest::testSerialize6.
    #[test]
    fn test_serialize6() {
        let local_node = Arc::new(DHTNode::new());

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..2usize {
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

        let filename = std::env::temp_dir().join("aria2_dht_serializer6_test.bin");
        let filename = filename.to_str().unwrap();
        s.serialize(filename).unwrap();

        let data = std::fs::read(filename).unwrap();
        let mut r = Reader::new(&data);

        check_to_localnode(&mut r, &local_node);
        check_num_nodes(&mut r, 2);
        r.assert_zero(4);

        // node[0]
        assert_eq!(r.read_u8(), 18); // compact peer format length
        r.assert_zero(7);
        let compact = r.read(18);
        let (ip, port) = unpack_compact(compact, AF_INET6);
        assert_eq!(ip, "2001::1001");
        assert_eq!(port, 6881);
        r.assert_zero(6);
        assert_eq!(r.read(20), nodes[0].get_id());
        r.assert_zero(4);

        // node[1]: non-numerical hostname -> zero-filled compact peer
        assert_eq!(r.read_u8(), 18);
        r.assert_zero(7);
        r.assert_zero(18); // zero filled
        r.assert_zero(6);
        assert_eq!(r.read(20), nodes[1].get_id());
        r.assert_zero(4);

        // stream ends
        assert!(r.eof());
    }
}