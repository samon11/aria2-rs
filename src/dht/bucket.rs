// DHT Bucket - migrated from aria2 DHTBucket.h/DHTBucket.cc

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::dht::constants::{DHT_BUCKET_REFRESH_INTERVAL, DHT_ID_LENGTH};
use crate::dht::node::DHTNode;

/// Flips the bit at `bit_index` in a big-endian bit array of `length` bytes.
/// Bit 0 is the most significant bit of byte 0.
fn flip_bit(data: &mut [u8], bit_index: usize) {
    let byte_index = bit_index / 8;
    let mask = 128u8 >> (bit_index % 8);
    data[byte_index] ^= mask;
}

/// A DHT bucket containing up to K nodes.
pub struct DHTBucket {
    prefix_length: usize,
    min: [u8; DHT_ID_LENGTH],
    max: [u8; DHT_ID_LENGTH],
    local_node: Arc<DHTNode>,
    nodes: VecDeque<Arc<DHTNode>>,
    cached_nodes: VecDeque<Arc<DHTNode>>,
    last_updated: Instant,
}

impl DHTBucket {
    /// Maximum number of nodes in a bucket.
    pub const K: usize = 8;

    /// Maximum number of cached (replacement) nodes.
    pub const CACHE_SIZE: usize = 2;

    /// Create a new bucket covering the full ID space.
    pub fn new(local_node: Arc<DHTNode>) -> Self {
        DHTBucket {
            prefix_length: 0,
            min: [0u8; DHT_ID_LENGTH],
            max: [0xffu8; DHT_ID_LENGTH],
            local_node,
            nodes: VecDeque::new(),
            cached_nodes: VecDeque::new(),
            last_updated: Instant::now(),
        }
    }

    /// Create a new bucket with a specific prefix length, max, and min.
    pub fn new_with_range(
        prefix_length: usize,
        max: [u8; DHT_ID_LENGTH],
        min: [u8; DHT_ID_LENGTH],
        local_node: Arc<DHTNode>,
    ) -> Self {
        DHTBucket {
            prefix_length,
            min,
            max,
            local_node,
            nodes: VecDeque::new(),
            cached_nodes: VecDeque::new(),
            last_updated: Instant::now(),
        }
    }

    /// Get a random node ID within this bucket's range.
    ///
    /// For a full-range bucket, any random ID is valid. Otherwise the first
    /// `lastByteIndex + 1` bytes are forced to match `min` so the ID lies in
    /// the bucket's range, mirroring the C++ implementation.
    pub fn get_random_node_id(&self) -> [u8; DHT_ID_LENGTH] {
        use rand::RngCore;
        let mut node_id = [0u8; DHT_ID_LENGTH];
        rand::thread_rng().fill_bytes(&mut node_id);
        if self.prefix_length != 0 {
            let last_byte_index = (self.prefix_length - 1) / 8;
            node_id[..=last_byte_index].copy_from_slice(&self.min[..=last_byte_index]);
        }
        node_id
    }

    /// Check if a node is within this bucket's range.
    pub fn is_in_range(&self, node: &DHTNode) -> bool {
        self.is_in_range_id(node.get_id())
    }

    /// Check if a node ID is within this bucket's range.
    pub fn is_in_range_id(&self, node_id: &[u8; DHT_ID_LENGTH]) -> bool {
        self.is_in_range_id_with(node_id, &self.max, &self.min)
    }

    /// Returns true if `node_id` is in [min, max] (inclusive).
    fn is_in_range_id_with(
        &self,
        node_id: &[u8; DHT_ID_LENGTH],
        max: &[u8; DHT_ID_LENGTH],
        min: &[u8; DHT_ID_LENGTH],
    ) -> bool {
        node_id >= min && node_id <= max
    }

    /// Add a node to this bucket.
    ///
    /// Returns true if the node was added (or replaced an existing entry),
    /// false if the bucket is full and no bad node could be evicted.
    pub fn add_node(&mut self, node: Arc<DHTNode>) -> bool {
        self.notify_update();
        if let Some(pos) = self.find_node(&node) {
            self.nodes.remove(pos);
            self.nodes.push_back(node);
            true
        } else if self.nodes.len() < Self::K {
            self.nodes.push_back(node);
            true
        } else if self.nodes.front().map(|n| n.is_bad()) == Some(true) {
            self.nodes.pop_front();
            self.nodes.push_back(node);
            true
        } else {
            false
        }
    }

    /// Cache a node for future use. Cached nodes are sorted by most recently
    /// seen (front is newest).
    pub fn cache_node(&mut self, node: Arc<DHTNode>) {
        self.cached_nodes.push_front(node);
        if self.cached_nodes.len() > Self::CACHE_SIZE {
            self.cached_nodes.truncate(Self::CACHE_SIZE);
        }
    }

    /// Check if this bucket can be split.
    pub fn split_allowed(&self) -> bool {
        self.prefix_length < DHT_ID_LENGTH * 8 - 1 && self.is_in_range(&self.local_node)
    }

    /// Split this bucket into two.
    ///
    /// Mutates self to become the left (lower-ID-boundary) bucket and returns
    /// the right bucket. Mirrors the C++ `split()` which mutates `min_` and
    /// redistributes `nodes_`.
    pub fn split(&mut self) -> Arc<DHTBucket> {
        assert!(self.split_allowed());

        let mut r_max = self.max;
        flip_bit(&mut r_max, self.prefix_length);
        let r_min = self.min;

        flip_bit(&mut self.min, self.prefix_length);

        let new_prefix = self.prefix_length + 1;
        self.prefix_length = new_prefix;
        let mut r_bucket =
            DHTBucket::new_with_range(new_prefix, r_max, r_min, self.local_node.clone());

        let mut l_nodes: VecDeque<Arc<DHTNode>> = VecDeque::new();
        let nodes = std::mem::take(&mut self.nodes);
        for node in nodes {
            if r_bucket.is_in_range(&node) {
                r_bucket.nodes.push_back(node);
            } else {
                l_nodes.push_back(node);
            }
        }
        self.nodes = l_nodes;
        Arc::new(r_bucket)
    }

    /// Non-mutating split: returns the (lower, upper) halves as new buckets,
    /// distributing the current nodes to the appropriate half. Used by the
    /// bucket tree, which holds buckets behind `Arc` and therefore cannot
    /// mutate them in place.
    pub fn split_shared(&self) -> (Arc<DHTBucket>, Arc<DHTBucket>) {
        assert!(self.split_allowed());
        let mut r_max = self.max;
        flip_bit(&mut r_max, self.prefix_length);
        let mut u_min = self.min;
        flip_bit(&mut u_min, self.prefix_length);
        let new_prefix = self.prefix_length + 1;
        // lower half: [min, max-with-bit-flipped]
        let mut lower =
            DHTBucket::new_with_range(new_prefix, r_max, self.min, self.local_node.clone());
        // upper half: [min-with-bit-flipped, max]
        let mut upper =
            DHTBucket::new_with_range(new_prefix, self.max, u_min, self.local_node.clone());
        for node in self.nodes.iter() {
            if lower.is_in_range(node) {
                lower.nodes.push_back(node.clone());
            } else {
                upper.nodes.push_back(node.clone());
            }
        }
        (Arc::new(lower), Arc::new(upper))
    }

    /// Get good (non-bad) nodes.
    pub fn get_good_nodes(&self) -> Vec<Arc<DHTNode>> {
        self.nodes.iter().filter(|n| !n.is_bad()).cloned().collect()
    }

    /// Drop a node from this bucket, replacing it with a cached node if one
    /// is available.
    pub fn drop_node(&mut self, node: &Arc<DHTNode>) {
        if !self.cached_nodes.is_empty() {
            if let Some(pos) = self.find_node(node) {
                self.nodes.remove(pos);
                if let Some(cached) = self.cached_nodes.pop_front() {
                    self.nodes.push_back(cached);
                }
            }
        }
    }

    /// Move a node to the head of the bucket.
    pub fn move_to_head(&mut self, node: &Arc<DHTNode>) {
        if let Some(pos) = self.find_node(node) {
            let n = self.nodes.remove(pos).unwrap();
            self.nodes.push_front(n);
        }
    }

    /// Move a node to the tail of the bucket.
    pub fn move_to_tail(&mut self, node: &Arc<DHTNode>) {
        if let Some(pos) = self.find_node(node) {
            let n = self.nodes.remove(pos).unwrap();
            self.nodes.push_back(n);
        }
    }

    /// Check if this bucket contains a node (by ID equality).
    pub fn contains(&self, node: &Arc<DHTNode>) -> bool {
        self.find_node(node).is_some()
    }

    /// Get a node by ID, IP, and port.
    pub fn get_node(
        &self,
        node_id: &[u8; DHT_ID_LENGTH],
        ipaddr: &str,
        port: u16,
    ) -> Option<Arc<DHTNode>> {
        for node in self.nodes.iter() {
            if *node.get_id() == *node_id
                && node.get_ip_address() == ipaddr
                && node.get_port() == port
            {
                return Some(node.clone());
            }
        }
        None
    }

    /// Get cached nodes.
    pub fn get_cached_nodes(&self) -> &VecDeque<Arc<DHTNode>> {
        &self.cached_nodes
    }

    /// Get the nodes.
    pub fn get_nodes(&self) -> &VecDeque<Arc<DHTNode>> {
        &self.nodes
    }

    /// Count the number of nodes.
    pub fn count_node(&self) -> usize {
        self.nodes.len()
    }

    /// Get the prefix length.
    pub fn get_prefix_length(&self) -> usize {
        self.prefix_length
    }

    /// Get the max ID.
    pub fn get_max_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.max
    }

    /// Get the min ID.
    pub fn get_min_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.min
    }

    /// Check if this bucket needs refresh.
    pub fn needs_refresh(&self) -> bool {
        self.nodes.len() < Self::K
            || self.last_updated.elapsed() >= Duration::from_secs(DHT_BUCKET_REFRESH_INTERVAL)
    }

    /// Notify update.
    pub fn notify_update(&mut self) {
        self.last_updated = Instant::now();
    }

    /// Check if bucket contains questionable nodes.
    pub fn contains_questionable_node(&self) -> bool {
        self.nodes.iter().any(|n| n.is_questionable())
    }

    /// Get LRU questionable node.
    pub fn get_lru_questionable_node(&self) -> Option<Arc<DHTNode>> {
        self.nodes.iter().find(|n| n.is_questionable()).cloned()
    }

    /// Find the index of a node with the same ID.
    fn find_node(&self, node: &Arc<DHTNode>) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| *n.get_id() == *node.get_id())
    }
}