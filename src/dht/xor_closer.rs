// XOR-based node closeness comparator - migrated from aria2 XORCloser.h
// Stub implementation - tests will fail until real implementation is provided.

/// Compares two DHT IDs by their XOR distance to a target ID.
///
/// The C++ original is a functor used as a comparator for
/// `std::sort`; in Rust it is used with `sort_by`/`sort_by_cached_key`.
pub struct XORCloser {
    key: Vec<u8>,
    #[allow(dead_code)]
    length: usize,
}

impl XORCloser {
    /// Creates a closer for the given target key.
    pub fn new(key: &[u8]) -> Self {
        let length = key.len();
        XORCloser {
            key: key.to_vec(),
            length,
        }
    }

    /// Returns true if `key1` is closer to the target key than `key2`,
    /// i.e. the XOR difference `key ^ key1` is lexicographically smaller
    /// than `key ^ key2`. Ties (identical keys) return true, matching the
    /// C++ original.
    pub fn closer(&self, key1: &[u8], key2: &[u8]) -> bool {
        for i in 0..self.length {
            let c1 = self.key[i] ^ key1[i];
            let c2 = self.key[i] ^ key2[i];
            if c1 < c2 {
                return true;
            } else if c1 > c2 {
                return false;
            }
        }
        true
    }
}