// Migrated from aria2 DHTBucketTest.cc
// Tests DHTBucket operations: random node ID, range checks, splitting,
// adding/dropping nodes, moving nodes, caching, and node lookup.
//
// The C++ test suite contains 11 test methods:
//   testGetRandomNodeID, testIsInRange, testSplitAllowed, testSplit,
//   testAddNode, testMoveToHead, testMoveToTail, testGetGoodNodes,
//   testCacheNode, testDropNode, testGetNode

use std::sync::Arc;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::bucket::DHTBucket;
use aria2_rs::dht::constants::DHT_ID_LENGTH;

/// Helper to create an ID array with first and last bytes set.
/// Mirrors C++ createID(id, firstChar, lastChar).
fn create_id(first_char: u8, last_char: u8) -> [u8; DHT_ID_LENGTH] {
    let mut id = [0u8; DHT_ID_LENGTH];
    id[0] = first_char;
    id[DHT_ID_LENGTH - 1] = last_char;
    id
}

/// Build a 0x01,0x01,0xff... max ID (used by several range tests).
fn range_max() -> [u8; DHT_ID_LENGTH] {
    let mut max = [0xffu8; DHT_ID_LENGTH];
    max[0] = 0x01;
    max[1] = 0x01;
    max
}

/// Build a 0x01,0x01,0x00... min ID.
fn range_min() -> [u8; DHT_ID_LENGTH] {
    let mut min = [0x00u8; DHT_ID_LENGTH];
    min[0] = 0x01;
    min[1] = 0x01;
    min
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ test: testGetRandomNodeID
    #[test]
    fn test_get_random_node_id() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        {
            let bucket = DHTBucket::new(local_node.clone());
            let node_id = bucket.get_random_node_id();
            assert_eq!(node_id.len(), DHT_ID_LENGTH);
        }
        {
            let max = range_max();
            let min = range_min();
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            let node_id = bucket.get_random_node_id();
            // The first (prefix_length/8) bytes must match min.
            assert_eq!(&node_id[..2], &min[..2]);
        }
    }

    /// C++ test: testIsInRange
    #[test]
    fn test_is_in_range() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        {
            let node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
            let bucket = DHTBucket::new(local_node.clone());
            assert!(bucket.is_in_range(&node));
            let node_ff = Arc::new(DHTNode::new_with_id([0xffu8; DHT_ID_LENGTH]));
            assert!(bucket.is_in_range(&node_ff));
        }
        {
            let max = range_max();
            let min = range_min();
            // min boundary
            let node = Arc::new(DHTNode::new_with_id(min));
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            assert!(bucket.is_in_range(&node));
            // max boundary
            let node = Arc::new(DHTNode::new_with_id(max));
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            assert!(bucket.is_in_range(&node));
            // in the middle
            let mut mid = [0u8; DHT_ID_LENGTH];
            mid[0] = 0x01;
            mid[1] = 0x01;
            for b in mid[10..].iter_mut() {
                *b = 0xff;
            }
            let node = Arc::new(DHTNode::new_with_id(mid));
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            assert!(bucket.is_in_range(&node));
            // out of range: smaller than this range
            let node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            assert!(!bucket.is_in_range(&node));
            // out of range: larger than this range
            let mut big = [0u8; DHT_ID_LENGTH];
            big[0] = 0x01;
            big[1] = 0x02;
            for b in big[2..].iter_mut() {
                *b = 0xff;
            }
            let node = Arc::new(DHTNode::new_with_id(big));
            let bucket = DHTBucket::new_with_range(16, max, min, local_node.clone());
            assert!(!bucket.is_in_range(&node));
        }
    }

    /// C++ test: testSplitAllowed
    #[test]
    fn test_split_allowed() {
        {
            let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
            let bucket = DHTBucket::new(local_node);
            assert!(bucket.split_allowed());
        }
        {
            let mut max = [0xffu8; DHT_ID_LENGTH];
            let mut min = [0u8; DHT_ID_LENGTH];
            min[0] = 0xe0;
            {
                // local node 0x00 is outside [0xe0, 0xff]
                let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
                let bucket = DHTBucket::new_with_range(3, max, min, local_node);
                assert!(!bucket.split_allowed());
            }
            {
                let mut id = [0u8; DHT_ID_LENGTH];
                id[0] = 0xe0;
                id[DHT_ID_LENGTH - 1] = 0x01;
                let local_node = Arc::new(DHTNode::new_with_id(id));
                let bucket = DHTBucket::new_with_range(3, max, min, local_node);
                assert!(bucket.split_allowed());
            }
        }
    }

    /// C++ test: testSplit
    #[test]
    fn test_split() {
        {
            let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
            {
                let mut bucket = DHTBucket::new(local_node.clone());
                let r = bucket.split();
                let mut expected_r_max = [0xffu8; DHT_ID_LENGTH];
                expected_r_max[0] = 0x7f;
                assert_eq!(r.get_max_id(), &expected_r_max);
                assert_eq!(r.get_min_id(), &[0u8; DHT_ID_LENGTH]);
                assert_eq!(r.get_prefix_length(), 1);

                let mut expected_l_min = [0u8; DHT_ID_LENGTH];
                expected_l_min[0] = 0x80;
                assert_eq!(bucket.get_max_id(), &[0xffu8; DHT_ID_LENGTH]);
                assert_eq!(bucket.get_min_id(), &expected_l_min);
                assert_eq!(bucket.get_prefix_length(), 1);
            }
            {
                let mut bucket = Arc::new(DHTBucket::new(local_node.clone()));
                for _ in 0..159usize {
                    let r = {
                        let b = Arc::get_mut(&mut bucket).unwrap();
                        assert!(b.split_allowed());
                        b.split()
                    };
                    {
                        let b = Arc::get_mut(&mut bucket).unwrap();
                        assert!(!b.split_allowed());
                    }
                    bucket = r;
                }
                {
                    let b = Arc::get_mut(&mut bucket).unwrap();
                    assert!(!b.split_allowed());
                    let mut expected_max = [0u8; DHT_ID_LENGTH];
                    expected_max[DHT_ID_LENGTH - 1] = 0x01;
                    assert_eq!(b.get_max_id(), &expected_max);
                    assert_eq!(b.get_min_id(), &[0u8; DHT_ID_LENGTH]);
                    assert_eq!(b.get_prefix_length(), 159);
                }
            }
        }
        {
            let mut id = [0u8; DHT_ID_LENGTH];
            id[0] = 0x80;
            let local_node = Arc::new(DHTNode::new_with_id(id));
            let mut bucket = DHTBucket::new(local_node);
            let r = bucket.split();
            let mut expected_r_max = [0xffu8; DHT_ID_LENGTH];
            expected_r_max[0] = 0x7f;
            assert_eq!(r.get_max_id(), &expected_r_max);
            assert_eq!(r.get_min_id(), &[0u8; DHT_ID_LENGTH]);
            assert_eq!(r.get_prefix_length(), 1);

            let mut expected_l_min = [0u8; DHT_ID_LENGTH];
            expected_l_min[0] = 0x80;
            assert_eq!(bucket.get_max_id(), &[0xffu8; DHT_ID_LENGTH]);
            assert_eq!(bucket.get_min_id(), &expected_l_min);
            assert_eq!(bucket.get_prefix_length(), 1);
        }
    }

    /// C++ test: testAddNode
    #[test]
    fn test_add_node() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let node = Arc::new(DHTNode::new_with_id(id));
            assert!(bucket.add_node(node.clone()));
            nodes.push(node);
        }
        let new_node = Arc::new(DHTNode::new_with_id(create_id(0xf0, 0xff)));
        assert!(!bucket.add_node(new_node.clone()));

        // nodes[0] is at the head (least recently seen); mark it bad so the
        // next add evicts it.
        nodes[0].mark_bad();
        assert!(bucket.add_node(new_node.clone()));
        assert_eq!(
            bucket.get_nodes().back().unwrap().get_id(),
            new_node.get_id()
        );
    }

    /// C++ test: testMoveToHead
    #[test]
    fn test_move_to_head() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let node = Arc::new(DHTNode::new_with_id(id));
            assert!(bucket.add_node(node.clone()));
            nodes.push(node);
        }
        bucket.move_to_head(&nodes[DHTBucket::K - 1]);
        assert_eq!(
            bucket.get_nodes().front().unwrap().get_id(),
            nodes[DHTBucket::K - 1].get_id()
        );
    }

    /// C++ test: testMoveToTail
    #[test]
    fn test_move_to_tail() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let node = Arc::new(DHTNode::new_with_id(id));
            assert!(bucket.add_node(node.clone()));
            nodes.push(node);
        }
        bucket.move_to_tail(&nodes[0]);
        assert_eq!(
            bucket.get_nodes().back().unwrap().get_id(),
            nodes[0].get_id()
        );
    }

    /// C++ test: testGetGoodNodes
    #[test]
    fn test_get_good_nodes() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let mut node = DHTNode::new_with_id(id);
            node.set_port(6881 + i as u16);
            let node = Arc::new(node);
            assert!(bucket.add_node(node.clone()));
            nodes.push(node);
        }
        nodes[3].mark_bad();
        nodes[5].mark_bad();
        let good_nodes = bucket.get_good_nodes();
        assert_eq!(good_nodes.len(), 6);
        let ports: Vec<u16> = good_nodes.iter().map(|n| n.get_port()).collect();
        assert_eq!(ports, vec![6881, 6882, 6883, 6885, 6887, 6888]);
    }

    /// C++ test: testCacheNode
    #[test]
    fn test_cache_node() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let n1 = Arc::new(DHTNode::new());
        let n2 = Arc::new(DHTNode::new());
        let n3 = Arc::new(DHTNode::new());

        bucket.cache_node(n1.clone());
        bucket.cache_node(n2.clone());
        assert_eq!(bucket.get_cached_nodes().len(), 2);
        assert_eq!(bucket.get_cached_nodes()[0].get_id(), n2.get_id());

        bucket.cache_node(n3.clone());
        assert_eq!(bucket.get_cached_nodes().len(), 2);
        assert_eq!(bucket.get_cached_nodes()[0].get_id(), n3.get_id());
        assert_eq!(bucket.get_cached_nodes()[1].get_id(), n2.get_id());
    }

    /// C++ test: testDropNode
    #[test]
    fn test_drop_node() {
        let local_node = Arc::new(DHTNode::new_with_id([0u8; DHT_ID_LENGTH]));
        let mut bucket = DHTBucket::new(local_node);

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let mut node = DHTNode::new_with_id(id);
            node.set_port(6881 + i as u16);
            let node = Arc::new(node);
            assert!(bucket.add_node(node.clone()));
            nodes.push(node);
        }

        let cached_node1 = Arc::new(DHTNode::new());
        let cached_node2 = Arc::new(DHTNode::new());

        bucket.drop_node(&nodes[3]);
        // nothing happens because the replacement cache is empty.
        {
            let tnodes = bucket.get_nodes();
            assert_eq!(tnodes.len(), 8);
            assert_eq!(tnodes[3].get_id(), nodes[3].get_id());
        }

        bucket.cache_node(cached_node1.clone());
        bucket.cache_node(cached_node2.clone());

        bucket.drop_node(&nodes[3]);
        {
            let tnodes = bucket.get_nodes();
            assert_eq!(tnodes.len(), 8);
            assert!(tnodes.iter().all(|n| n.get_id() != nodes[3].get_id()));
            assert_eq!(tnodes[7].get_id(), cached_node2.get_id());
        }
        assert_eq!(bucket.get_cached_nodes().len(), 1);
        assert_eq!(bucket.get_cached_nodes()[0].get_id(), cached_node1.get_id());
    }

    /// C++ test: testGetNode
    #[test]
    fn test_get_node() {
        let local_node_id = [0u8; DHT_ID_LENGTH];
        let local_node = Arc::new(DHTNode::new_with_id(local_node_id));
        let mut bucket = DHTBucket::new(local_node);

        let id = create_id(0xf0, 0);
        let mut node = DHTNode::new_with_id(id);
        node.set_ip_address("192.168.0.1");
        node.set_port(6881);
        let node = Arc::new(node);
        assert!(bucket.add_node(node));
        assert!(bucket.get_node(&id, "192.168.0.1", 6881).is_some());
        assert!(bucket.get_node(&id, "192.168.0.2", 6881).is_none());
        assert!(bucket.get_node(&id, "192.168.0.1", 6882).is_none());
        assert!(bucket.get_node(&local_node_id, "192.168.0.1", 6881).is_none());
    }
}