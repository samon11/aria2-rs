// Migrated from aria2 DHTRoutingTableTest.cc
// Tests DHTRoutingTable: adding nodes, local node handling, and closest K nodes.

use std::sync::Arc;

use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table::DHTRoutingTable;
use aria2_rs::dht::task_factory::{DHTTaskFactory, MockDHTTaskFactory};
use aria2_rs::dht::task_queue::{DHTTaskQueue, MockDHTTaskQueue};

/// Helper to create an ID array with first and last bytes set.
fn create_id(first_char: u8, last_char: u8) -> [u8; DHT_ID_LENGTH] {
    let mut id = [0u8; DHT_ID_LENGTH];
    id[0] = first_char;
    id[DHT_ID_LENGTH - 1] = last_char;
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTRoutingTableTest::testAddNode.
    #[test]
    fn test_add_node() {
        let local_node = Arc::new(DHTNode::new());
        let mut table = DHTRoutingTable::new(local_node);
        table.set_task_factory(Box::new(MockDHTTaskFactory::new()));
        table.set_task_queue(Box::new(MockDHTTaskQueue::new()));
        let mut count = 0u32;
        for _ in 0..100 {
            if table.add_node(Arc::new(DHTNode::new())) {
                count += 1;
            }
        }
        table.show_buckets();
        // Sanity: the table should have created at least the root bucket and
        // accepted some nodes.
        assert!(table.get_num_bucket() >= 1);
        assert!(count > 0);
    }

    /// Mirrors DHTRoutingTableTest::testAddNode_localNode.
    #[test]
    fn test_add_node_local_node() {
        let local_node = Arc::new(DHTNode::new());
        let mut table = DHTRoutingTable::new(local_node.clone());
        table.set_task_factory(Box::new(MockDHTTaskFactory::new()));
        table.set_task_queue(Box::new(MockDHTTaskQueue::new()));

        let new_node = Arc::new(DHTNode::new_with_id(*local_node.get_id()));
        assert!(!table.add_node(new_node));
    }

    /// Mirrors DHTRoutingTableTest::testGetClosestKNodes.
    #[test]
    fn test_get_closest_k_nodes() {
        let local_id = create_id(0x81, 0x00);
        let local_node = Arc::new(DHTNode::new_with_id(local_id));
        let mut table = DHTRoutingTable::new(local_node);

        let mut nodes2: Vec<Arc<DHTNode>> = Vec::new();
        for i in 0..aria2_rs::dht::bucket::DHTBucket::K {
            let id = create_id(0xf0, i as u8);
            let n = Arc::new(DHTNode::new_with_id(id));
            assert!(table.add_node(n.clone()));
        }
        for i in 0..aria2_rs::dht::bucket::DHTBucket::K {
            let id = create_id(0x80, i as u8);
            let n = Arc::new(DHTNode::new_with_id(id));
            assert!(table.add_node(n.clone()));
            nodes2.push(n);
        }
        for i in 0..aria2_rs::dht::bucket::DHTBucket::K {
            let id = create_id(0x70, i as u8);
            let n = Arc::new(DHTNode::new_with_id(id));
            assert!(table.add_node(n.clone()));
        }

        {
            let key = create_id(0x80, 0x10);
            let nodes = table.get_closest_k_nodes(&key);
            assert_eq!(nodes.len(), 8);
            assert_eq!(nodes[0].get_id(), nodes2[0].get_id());
        }
    }
}