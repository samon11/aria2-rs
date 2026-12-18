// Migrated from aria2-src/test/DHTBucketTreeTest.cc
//
// Tests the Kademlia DHT routing tree: DHTBucketTreeNode, dig, findBucketFor,
// findClosestKNodes, and enumerateBucket.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use aria2_rs::dht::bucket::DHTBucket;
use aria2_rs::dht::bucket_tree::{
    DHTBucketTreeNode, enumerate_bucket, find_bucket_for, find_closest_k_nodes,
};
use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::node::DHTNode;

/// Adds one random in-range node to a bucket (used while the bucket's strong
/// count is still 1, before the tree clones it).
fn add_random(bucket: &mut DHTBucket) {
    let id = bucket.get_random_node_id();
    bucket.add_node(Arc::new(DHTNode::new_with_id(id)));
}

/// Creates the five buckets used by the tree tests, mirroring the C++ split
/// sequence:
///   bucket1 = full range
///   bucket2 = bucket1.split()   (lower half)
///   bucket3 = bucket1.split()   (next lower half)
///   bucket4 = bucket3.split()
///   bucket5 = bucket3.split()
///
/// Each bucket gets `base` random nodes; bucket4 additionally gets `extra4`
/// more. Nodes are added before the tree is built so the tree (which holds
/// shared `Arc`s) observes them without requiring shared mutability.
fn make_buckets(
    local_node: &Arc<DHTNode>,
    base: usize,
    extra4: usize,
) -> (
    Arc<DHTBucket>,
    Arc<DHTBucket>,
    Arc<DHTBucket>,
    Arc<DHTBucket>,
    Arc<DHTBucket>,
) {
    let mut bucket1 = DHTBucket::new(local_node.clone());
    let mut bucket2 = bucket1.split();
    let mut bucket3 = bucket1.split();
    let mut bucket4 = {
        let b = Arc::get_mut(&mut bucket3).unwrap();
        b.split()
    };
    let mut bucket5 = {
        let b = Arc::get_mut(&mut bucket3).unwrap();
        b.split()
    };
    let mut bucket1 = Arc::new(bucket1);

    for _ in 0..base {
        add_random(Arc::get_mut(&mut bucket1).unwrap());
        add_random(Arc::get_mut(&mut bucket2).unwrap());
        add_random(Arc::get_mut(&mut bucket3).unwrap());
        add_random(Arc::get_mut(&mut bucket4).unwrap());
        add_random(Arc::get_mut(&mut bucket5).unwrap());
    }
    for _ in 0..extra4 {
        add_random(Arc::get_mut(&mut bucket4).unwrap());
    }
    (bucket1, bucket2, bucket3, bucket4, bucket5)
}

/// Builds the 5-bucket tree:
///        bp4
///      /      \
///    b2        bp3
///            /     \
///          bp2      b1
///         /    \
///       b4      bp1
///             /    \
///           b5      b3
fn build_tree(
    b1: Arc<DHTBucket>,
    b2: Arc<DHTBucket>,
    b3: Arc<DHTBucket>,
    b4: Arc<DHTBucket>,
    b5: Arc<DHTBucket>,
) -> Rc<RefCell<DHTBucketTreeNode>> {
    let l1 = DHTBucketTreeNode::new_leaf(b1);
    let l2 = DHTBucketTreeNode::new_leaf(b2);
    let l3 = DHTBucketTreeNode::new_leaf(b3);
    let l4 = DHTBucketTreeNode::new_leaf(b4);
    let l5 = DHTBucketTreeNode::new_leaf(b5);
    let bp1 = DHTBucketTreeNode::new_internal(l5, l3);
    let bp2 = DHTBucketTreeNode::new_internal(l4, bp1);
    let bp3 = DHTBucketTreeNode::new_internal(bp2, l1);
    DHTBucketTreeNode::new_internal(l2, bp3)
}

/// Mirrors DHTBucketTreeTest::testDig.
#[test]
fn test_dig() {
    let local_node_id = [0xffu8; DHT_ID_LENGTH];
    let local_node = Arc::new(DHTNode::new_with_id(local_node_id));

    let mut bucket1 = DHTBucket::new(local_node.clone());
    let _bucket2 = bucket1.split();
    let bucket3 = bucket1.split();
    let bucket1 = Arc::new(bucket1);

    {
        let b = DHTBucketTreeNode::new_leaf(bucket1.clone());
        assert!(b.borrow().dig(&local_node_id).is_none());
    }
    {
        let b3 = DHTBucketTreeNode::new_leaf(bucket3.clone());
        let b1 = DHTBucketTreeNode::new_leaf(bucket1.clone());
        let b = DHTBucketTreeNode::new_internal(b3, b1);
        let result = b.borrow().dig(&local_node_id);
        let right = b.borrow().get_right().unwrap();
        assert!(result.is_some());
        assert!(Rc::ptr_eq(&result.unwrap(), &right));
    }
}

/// Mirrors DHTBucketTreeTest::testFindBucketFor.
#[test]
fn test_find_bucket_for() {
    let local_node_id = [0xaau8; DHT_ID_LENGTH];
    let local_node = Arc::new(DHTNode::new_with_id(local_node_id));

    let (bucket1, bucket2, bucket3, bucket4, bucket5) = make_buckets(&local_node, 0, 0);

    {
        let b = DHTBucketTreeNode::new_leaf(bucket5.clone());
        let found = find_bucket_for(&b, &local_node_id);
        assert_eq!(found.get_min_id(), bucket5.get_min_id());
        assert_eq!(found.get_max_id(), bucket5.get_max_id());
    }
    {
        let bp4 = build_tree(
            bucket1.clone(),
            bucket2.clone(),
            bucket3.clone(),
            bucket4.clone(),
            bucket5.clone(),
        );
        let found = find_bucket_for(&bp4, &local_node_id);
        assert_eq!(found.get_min_id(), bucket5.get_min_id());
        assert_eq!(found.get_max_id(), bucket5.get_max_id());
    }
}

/// Mirrors DHTBucketTreeTest::testFindClosestKNodes.
#[test]
fn test_find_closest_k_nodes() {
    let local_node_id = [0xaau8; DHT_ID_LENGTH];
    let local_node = Arc::new(DHTNode::new_with_id(local_node_id));

    // Sub-tests 1 and 2: two nodes per bucket.
    {
        let (bucket1, bucket2, bucket3, bucket4, bucket5) = make_buckets(&local_node, 2, 0);
        let bp4 = build_tree(
            bucket1.clone(),
            bucket2.clone(),
            bucket3.clone(),
            bucket4.clone(),
            bucket5.clone(),
        );

        // target 0x80...
        {
            let target = [0x80u8; DHT_ID_LENGTH];
            let mut nodes = Vec::new();
            find_closest_k_nodes(&mut nodes, &bp4, &target);
            assert_eq!(nodes.len(), 8);
            assert!(bucket4.is_in_range(&nodes[0]));
            assert!(bucket4.is_in_range(&nodes[1]));
            assert!(bucket5.is_in_range(&nodes[2]));
            assert!(bucket5.is_in_range(&nodes[3]));
            assert!(bucket3.is_in_range(&nodes[4]));
            assert!(bucket3.is_in_range(&nodes[5]));
            assert!(bucket1.is_in_range(&nodes[6]));
            assert!(bucket1.is_in_range(&nodes[7]));
        }
        // target 0xf0...
        {
            let target = [0xf0u8; DHT_ID_LENGTH];
            let mut nodes = Vec::new();
            find_closest_k_nodes(&mut nodes, &bp4, &target);
            assert_eq!(nodes.len(), 8);
            assert!(bucket1.is_in_range(&nodes[0]));
            assert!(bucket1.is_in_range(&nodes[1]));
            assert!(bucket3.is_in_range(&nodes[2]));
            assert!(bucket3.is_in_range(&nodes[3]));
            assert!(bucket5.is_in_range(&nodes[4]));
            assert!(bucket5.is_in_range(&nodes[5]));
            assert!(bucket4.is_in_range(&nodes[6]));
            assert!(bucket4.is_in_range(&nodes[7]));
        }
    }

    // Sub-test 3: bucket4 has 8 nodes; target 0x80 returns all from bucket4.
    {
        let (bucket1, bucket2, bucket3, bucket4, bucket5) = make_buckets(&local_node, 2, 6);
        let bp4 = build_tree(
            bucket1.clone(),
            bucket2.clone(),
            bucket3.clone(),
            bucket4.clone(),
            bucket5.clone(),
        );
        let target = [0x80u8; DHT_ID_LENGTH];
        let mut nodes = Vec::new();
        find_closest_k_nodes(&mut nodes, &bp4, &target);
        assert_eq!(nodes.len(), 8);
        for n in nodes.iter() {
            assert!(bucket4.is_in_range(n));
        }
    }
}

/// Mirrors DHTBucketTreeTest::testEnumerateBucket.
#[test]
fn test_enumerate_bucket() {
    let local_node_id = [0xaau8; DHT_ID_LENGTH];
    let local_node = Arc::new(DHTNode::new_with_id(local_node_id));

    let (bucket1, bucket2, bucket3, bucket4, bucket5) = make_buckets(&local_node, 0, 0);

    {
        let b = DHTBucketTreeNode::new_leaf(bucket1.clone());
        let buckets = enumerate_bucket(&b);
        assert_eq!(buckets.len(), 1);
        assert_eq!(buckets[0].get_min_id(), bucket1.get_min_id());
        assert_eq!(buckets[0].get_max_id(), bucket1.get_max_id());
    }
    {
        let bp4 = build_tree(
            bucket1.clone(),
            bucket2.clone(),
            bucket3.clone(),
            bucket4.clone(),
            bucket5.clone(),
        );
        let buckets = enumerate_bucket(&bp4);
        assert_eq!(buckets.len(), 5);
        // left-to-right: bucket2, bucket4, bucket5, bucket3, bucket1
        assert_eq!(buckets[0].get_min_id(), bucket2.get_min_id());
        assert_eq!(buckets[0].get_max_id(), bucket2.get_max_id());
        assert_eq!(buckets[1].get_min_id(), bucket4.get_min_id());
        assert_eq!(buckets[1].get_max_id(), bucket4.get_max_id());
        assert_eq!(buckets[2].get_min_id(), bucket5.get_min_id());
        assert_eq!(buckets[2].get_max_id(), bucket5.get_max_id());
        assert_eq!(buckets[3].get_min_id(), bucket3.get_min_id());
        assert_eq!(buckets[3].get_max_id(), bucket3.get_max_id());
        assert_eq!(buckets[4].get_min_id(), bucket1.get_min_id());
        assert_eq!(buckets[4].get_max_id(), bucket1.get_max_id());
    }
}