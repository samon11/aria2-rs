// DHT Routing Table - migrated from aria2 DHTRoutingTable.h/DHTRoutingTable.cc

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::dht::bucket::DHTBucket;
use crate::dht::bucket_tree::{
    DHTBucketTreeNode, enumerate_bucket, find_bucket_for, find_closest_k_nodes, find_tree_node_for,
};
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::node::DHTNode;
use crate::dht::task_factory::DHTTaskFactory;
use crate::dht::task_queue::DHTTaskQueue;

/// DHT Routing Table that manages buckets of nodes via a Kademlia bucket tree.
pub struct DHTRoutingTable {
    local_node: Arc<DHTNode>,
    root: Rc<RefCell<DHTBucketTreeNode>>,
    num_bucket: i32,
    task_queue: Option<Box<dyn DHTTaskQueue>>,
    task_factory: Option<Box<dyn DHTTaskFactory>>,
}

impl DHTRoutingTable {
    /// Create a new routing table with the given local node.
    pub fn new(local_node: Arc<DHTNode>) -> Self {
        let root_bucket = Arc::new(DHTBucket::new(local_node.clone()));
        let root = DHTBucketTreeNode::new_leaf(root_bucket);
        DHTRoutingTable {
            local_node,
            root,
            num_bucket: 1,
            task_queue: None,
            task_factory: None,
        }
    }

    /// Add a node to the routing table.
    pub fn add_node(&mut self, node: Arc<DHTNode>) -> bool {
        self.add_node_inner(node, false)
    }

    /// Add a good node to the routing table.
    pub fn add_good_node(&mut self, node: Arc<DHTNode>) -> bool {
        self.add_node_inner(node, true)
    }

    fn add_node_inner(&mut self, node: Arc<DHTNode>, good: bool) -> bool {
        // Adding a node with the same ID as the local node is not allowed.
        if self.local_node.get_id() == node.get_id() {
            return false;
        }
        let mut tree_node = find_tree_node_for(&self.root, node.get_id());
        loop {
            let added = tree_node.borrow_mut().try_add_node(node.clone());
            match added {
                Some(true) => return true,
                Some(false) => {
                    if tree_node.borrow().bucket_split_allowed() {
                        tree_node.borrow_mut().split();
                        self.num_bucket += 1;
                        let next = {
                            let left = tree_node.borrow().get_left().unwrap();
                            if left.borrow().is_in_range(node.get_id()) {
                                left
                            } else {
                                tree_node.borrow().get_right().unwrap()
                            }
                        };
                        tree_node = next;
                    } else {
                        if good {
                            tree_node.borrow_mut().cache_node(node.clone());
                        }
                        return false;
                    }
                }
                None => return false,
            }
        }
    }

    /// Get the closest K nodes to the given key.
    pub fn get_closest_k_nodes(&self, key: &[u8; DHT_ID_LENGTH]) -> Vec<Arc<DHTNode>> {
        let mut nodes = Vec::new();
        find_closest_k_nodes(&mut nodes, &self.root, key);
        nodes
    }

    /// Get the number of buckets.
    pub fn get_num_bucket(&self) -> i32 {
        self.num_bucket
    }

    /// Show buckets (debug). Mirrors the C++ no-op implementation.
    pub fn show_buckets(&self) {}

    /// Drop a node from the routing table.
    pub fn drop_node(&mut self, node: &Arc<DHTNode>) {
        let tree_node = find_tree_node_for(&self.root, node.get_id());
        tree_node.borrow_mut().drop_node(node);
    }

    /// Move a bucket to head.
    pub fn move_bucket_head(&mut self, node: &Arc<DHTNode>) {
        let tree_node = find_tree_node_for(&self.root, node.get_id());
        tree_node.borrow_mut().move_to_head(node);
    }

    /// Move a bucket to tail.
    pub fn move_bucket_tail(&mut self, node: &Arc<DHTNode>) {
        let tree_node = find_tree_node_for(&self.root, node.get_id());
        tree_node.borrow_mut().move_to_tail(node);
    }

    /// Get bucket for a node ID.
    pub fn get_bucket_for_id(&self, node_id: &[u8; DHT_ID_LENGTH]) -> Option<Arc<DHTBucket>> {
        Some(find_bucket_for(&self.root, node_id))
    }

    /// Get bucket for a node.
    pub fn get_bucket_for_node(&self, node: &Arc<DHTNode>) -> Option<Arc<DHTBucket>> {
        self.get_bucket_for_id(node.get_id())
    }

    /// Get a node by ID, IP, and port.
    pub fn get_node(
        &self,
        id: &[u8; DHT_ID_LENGTH],
        ipaddr: &str,
        port: u16,
    ) -> Option<Arc<DHTNode>> {
        let bucket = find_bucket_for(&self.root, id);
        bucket.get_node(id, ipaddr, port)
    }

    /// Get all buckets.
    pub fn get_buckets(&self) -> Vec<Arc<DHTBucket>> {
        enumerate_bucket(&self.root)
    }

    /// Set the task queue.
    pub fn set_task_queue(&mut self, task_queue: Box<dyn DHTTaskQueue>) {
        self.task_queue = Some(task_queue);
    }

    /// Set the task factory.
    pub fn set_task_factory(&mut self, task_factory: Box<dyn DHTTaskFactory>) {
        self.task_factory = Some(task_factory);
    }
}