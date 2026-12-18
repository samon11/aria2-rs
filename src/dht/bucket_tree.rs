// DHT bucket tree - migrated from aria2 DHTBucketTree.h/DHTBucketTree.cc
//
// This module represents the Kademlia DHT routing tree. Leaf nodes hold a
// DHT bucket; internal nodes have left and right children. The tree is a
// binary tree but highly unbalanced.
//
// The C++ implementation uses raw pointers with parent back-links (needed by
// `findClosestKNodes`, which walks upward). In Rust we model the tree with
// `Rc<RefCell<..>>` children and a `Weak` parent link so the upward walk is
// possible without ownership cycles.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use crate::dht::bucket::DHTBucket;
use crate::dht::constants::DHT_ID_LENGTH;
use crate::dht::node::DHTNode;

/// A node of the Kademlia DHT routing tree.
pub struct DHTBucketTreeNode {
    min_id: [u8; DHT_ID_LENGTH],
    max_id: [u8; DHT_ID_LENGTH],
    /// Some for leaf nodes, None for internal nodes.
    bucket: Option<Arc<DHTBucket>>,
    left: Option<Rc<RefCell<DHTBucketTreeNode>>>,
    right: Option<Rc<RefCell<DHTBucketTreeNode>>>,
    parent: RefCell<Weak<RefCell<DHTBucketTreeNode>>>,
    /// Weak self-reference, populated when the node is owned by an `Rc`,
    /// used by `split` to wire up parent links for the new children.
    self_ref: RefCell<Weak<RefCell<DHTBucketTreeNode>>>,
}

impl DHTBucketTreeNode {
    /// Creates a leaf node holding the given bucket.
    pub fn new_leaf(bucket: Arc<DHTBucket>) -> Rc<RefCell<DHTBucketTreeNode>> {
        let node = Rc::new(RefCell::new(DHTBucketTreeNode {
            min_id: *bucket.get_min_id(),
            max_id: *bucket.get_max_id(),
            bucket: Some(bucket),
            left: None,
            right: None,
            parent: RefCell::new(Weak::new()),
            self_ref: RefCell::new(Weak::new()),
        }));
        *node.borrow_mut().self_ref.get_mut() = Rc::downgrade(&node);
        node
    }

    /// Creates an internal node with the given children, wiring up parent
    /// links and computing the aggregated min/max ID range.
    pub fn new_internal(
        left: Rc<RefCell<DHTBucketTreeNode>>,
        right: Rc<RefCell<DHTBucketTreeNode>>,
    ) -> Rc<RefCell<DHTBucketTreeNode>> {
        let min_id = left.borrow().min_id;
        let max_id = right.borrow().max_id;
        let node = Rc::new(RefCell::new(DHTBucketTreeNode {
            min_id,
            max_id,
            bucket: None,
            left: Some(left.clone()),
            right: Some(right.clone()),
            parent: RefCell::new(Weak::new()),
            self_ref: RefCell::new(Weak::new()),
        }));
        *node.borrow_mut().self_ref.get_mut() = Rc::downgrade(&node);
        left.borrow_mut().parent.replace(Rc::downgrade(&node));
        right.borrow_mut().parent.replace(Rc::downgrade(&node));
        node
    }

    /// Returns true iff this is a leaf node.
    pub fn leaf(&self) -> bool {
        self.bucket.is_some()
    }

    /// Returns true if the key fits between this node's min and max ID.
    pub fn is_in_range(&self, key: &[u8; DHT_ID_LENGTH]) -> bool {
        key >= &self.min_id && key <= &self.max_id
    }

    /// Returns the min ID of this node's range.
    pub fn get_min_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.min_id
    }

    /// Returns the max ID of this node's range.
    pub fn get_max_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.max_id
    }

    /// Returns the bucket held by this leaf node, if any.
    pub fn get_bucket(&self) -> Option<&Arc<DHTBucket>> {
        self.bucket.as_ref()
    }

    /// Returns the left child, if any.
    pub fn get_left(&self) -> Option<Rc<RefCell<DHTBucketTreeNode>>> {
        self.left.clone()
    }

    /// Returns the right child, if any.
    pub fn get_right(&self) -> Option<Rc<RefCell<DHTBucketTreeNode>>> {
        self.right.clone()
    }

    /// Returns the parent node, if any.
    pub fn get_parent(&self) -> Option<Rc<RefCell<DHTBucketTreeNode>>> {
        self.parent.borrow().upgrade()
    }

    /// Try to add a node to this leaf's bucket. Returns `Some(true)` if the
    /// node was added, `Some(false)` if the bucket rejected it (full), or
    /// `None` if this is not a leaf node or the bucket is shared.
    ///
    /// Used by the routing table, which is the sole owner of each bucket
    /// (strong count 1), so `Arc::get_mut` succeeds.
    pub fn try_add_node(&mut self, node: Arc<DHTNode>) -> Option<bool> {
        let arc = self.bucket.as_mut()?;
        let b = Arc::get_mut(arc)?;
        Some(b.add_node(node))
    }

    /// Cache a node in this leaf's bucket (used when the bucket is full and
    /// cannot be split). No-op if this is not a leaf or the bucket is shared.
    pub fn cache_node(&mut self, node: Arc<DHTNode>) {
        if let Some(arc) = self.bucket.as_mut() {
            if let Some(b) = Arc::get_mut(arc) {
                b.cache_node(node);
            }
        }
    }

    /// Drop a node from this leaf's bucket.
    pub fn drop_node(&mut self, node: &Arc<DHTNode>) {
        if let Some(arc) = self.bucket.as_mut() {
            if let Some(b) = Arc::get_mut(arc) {
                b.drop_node(node);
            }
        }
    }

    /// Move a node to the head of this leaf's bucket.
    pub fn move_to_head(&mut self, node: &Arc<DHTNode>) {
        if let Some(arc) = self.bucket.as_mut() {
            if let Some(b) = Arc::get_mut(arc) {
                b.move_to_head(node);
            }
        }
    }

    /// Move a node to the tail of this leaf's bucket.
    pub fn move_to_tail(&mut self, node: &Arc<DHTNode>) {
        if let Some(arc) = self.bucket.as_mut() {
            if let Some(b) = Arc::get_mut(arc) {
                b.move_to_tail(node);
            }
        }
    }

    /// Returns true if this leaf's bucket can be split.
    pub fn bucket_split_allowed(&self) -> bool {
        self.bucket
            .as_ref()
            .map_or(false, |arc| arc.split_allowed())
    }

    /// Returns the child node (left or right) which contains the key.
    /// Returns None if called on a leaf node.
    pub fn dig(&self, key: &[u8; DHT_ID_LENGTH]) -> Option<Rc<RefCell<DHTBucketTreeNode>>> {
        if self.leaf() {
            return None;
        }
        let left = self.left.as_ref().unwrap();
        if left.borrow().is_in_range(key) {
            Some(left.clone())
        } else {
            Some(self.right.as_ref().unwrap().clone())
        }
    }

    /// Splits this leaf node's bucket into an internal node with left (lower)
    /// and right (upper) children. Panics if called on an internal node or if
    /// the node is not owned by an `Rc`.
    pub fn split(&mut self) {
        let bucket = self
            .bucket
            .take()
            .expect("DHTBucketTreeNode::split called on a non-leaf node");
        let (lower, upper) = bucket.split_shared();
        let lower_min = *lower.get_min_id();
        let upper_max = *upper.get_max_id();
        let left = DHTBucketTreeNode::new_leaf(lower);
        let right = DHTBucketTreeNode::new_leaf(upper);
        if let Some(self_rc) = self.self_ref.borrow().upgrade() {
            left.borrow_mut().parent.replace(Rc::downgrade(&self_rc));
            right.borrow_mut().parent.replace(Rc::downgrade(&self_rc));
        }
        self.min_id = lower_min;
        self.max_id = upper_max;
        self.left = Some(left);
        self.right = Some(right);
    }
}

/// Returns the tree node for the leaf where the key fits.
pub fn find_tree_node_for(
    root: &Rc<RefCell<DHTBucketTreeNode>>,
    key: &[u8; DHT_ID_LENGTH],
) -> Rc<RefCell<DHTBucketTreeNode>> {
    if root.borrow().leaf() {
        return root.clone();
    }
    let child = root.borrow().dig(key).unwrap();
    find_tree_node_for(&child, key)
}

/// Returns the bucket of the leaf node where the key fits between the
/// bucket's min and max ID range.
pub fn find_bucket_for(
    root: &Rc<RefCell<DHTBucketTreeNode>>,
    key: &[u8; DHT_ID_LENGTH],
) -> Arc<DHTBucket> {
    let leaf = find_tree_node_for(root, key);
    let bucket = {
        let guard = leaf.borrow();
        guard.get_bucket().cloned()
    };
    bucket.expect("leaf node has no bucket")
}

/// Appends the good nodes of a bucket to `nodes`.
fn collect_nodes(nodes: &mut Vec<Arc<DHTNode>>, bucket: &Arc<DHTBucket>) {
    nodes.extend(bucket.get_good_nodes());
}

/// Recursively collects nodes from the left subtree first, stopping once K
/// nodes have been gathered.
fn collect_downward_left_first(nodes: &mut Vec<Arc<DHTNode>>, tnode: &Rc<RefCell<DHTBucketTreeNode>>) {
    if tnode.borrow().leaf() {
        let bucket = tnode.borrow().get_bucket().cloned();
        if let Some(b) = bucket {
            collect_nodes(nodes, &b);
        }
    } else {
        let left = tnode.borrow().get_left().unwrap();
        collect_downward_left_first(nodes, &left);
        if nodes.len() < DHTBucket::K {
            let right = tnode.borrow().get_right().unwrap();
            collect_downward_left_first(nodes, &right);
        }
    }
}

/// Recursively collects nodes from the right subtree first, stopping once K
/// nodes have been gathered.
fn collect_downward_right_first(
    nodes: &mut Vec<Arc<DHTNode>>,
    tnode: &Rc<RefCell<DHTBucketTreeNode>>,
) {
    if tnode.borrow().leaf() {
        let bucket = tnode.borrow().get_bucket().cloned();
        if let Some(b) = bucket {
            collect_nodes(nodes, &b);
        }
    } else {
        let right = tnode.borrow().get_right().unwrap();
        collect_downward_right_first(nodes, &right);
        if nodes.len() < DHTBucket::K {
            let left = tnode.borrow().get_left().unwrap();
            collect_downward_right_first(nodes, &left);
        }
    }
}

/// Walks up the tree from `from`, adding the sibling bucket's nodes at each
/// ancestor until K nodes have been gathered.
fn collect_upward(nodes: &mut Vec<Arc<DHTNode>>, from: &Rc<RefCell<DHTBucketTreeNode>>) {
    let mut current = from.clone();
    loop {
        let parent = match current.borrow().get_parent() {
            Some(p) => p,
            None => break,
        };
        let is_left = {
            let p = parent.borrow();
            match p.get_left() {
                Some(l) => Rc::ptr_eq(&l, &current),
                None => false,
            }
        };
        let sibling = if is_left {
            parent.borrow().get_right().unwrap()
        } else {
            parent.borrow().get_left().unwrap()
        };
        let bucket = sibling.borrow().get_bucket().cloned();
        if let Some(b) = bucket {
            collect_nodes(nodes, &b);
        }
        current = parent;
        if DHTBucket::K <= nodes.len() {
            break;
        }
    }
}

/// Returns up to K (DHTBucket::K) nodes closest to the key.
pub fn find_closest_k_nodes(
    nodes: &mut Vec<Arc<DHTNode>>,
    root: &Rc<RefCell<DHTBucketTreeNode>>,
    key: &[u8; DHT_ID_LENGTH],
) {
    if DHTBucket::K <= nodes.len() {
        return;
    }
    let leaf = find_tree_node_for(root, key);
    if Rc::ptr_eq(&leaf, root) {
        let bucket = leaf.borrow().get_bucket().cloned().unwrap();
        collect_nodes(nodes, &bucket);
    } else {
        let parent = leaf.borrow().get_parent().unwrap();
        let leaf_is_left = {
            let p = parent.borrow();
            match p.get_left() {
                Some(l) => Rc::ptr_eq(&l, &leaf),
                None => false,
            }
        };
        if leaf_is_left {
            collect_downward_left_first(nodes, &parent);
        } else {
            collect_downward_right_first(nodes, &parent);
        }
        if nodes.len() < DHTBucket::K {
            collect_upward(nodes, &parent);
        }
    }
    if DHTBucket::K < nodes.len() {
        nodes.truncate(DHTBucket::K);
    }
}

/// Returns all buckets in the tree, in left-to-right leaf order.
pub fn enumerate_bucket(root: &Rc<RefCell<DHTBucketTreeNode>>) -> Vec<Arc<DHTBucket>> {
    let mut buckets = Vec::new();
    enumerate_bucket_into(&mut buckets, root);
    buckets
}

fn enumerate_bucket_into(
    buckets: &mut Vec<Arc<DHTBucket>>,
    root: &Rc<RefCell<DHTBucketTreeNode>>,
) {
    if root.borrow().leaf() {
        if let Some(b) = root.borrow().get_bucket().cloned() {
            buckets.push(b);
        }
    } else {
        let left = root.borrow().get_left().unwrap();
        enumerate_bucket_into(buckets, &left);
        let right = root.borrow().get_right().unwrap();
        enumerate_bucket_into(buckets, &right);
    }
}