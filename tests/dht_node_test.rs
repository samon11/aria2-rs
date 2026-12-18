// Migrated from aria2 DHTNodeTest.cc
// Tests DHTNode ID generation.
//
// The C++ test suite contains 1 test method:
//   testGenerateID

use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::constants::DHT_ID_LENGTH;

#[cfg(test)]
mod tests {
    use super::*;

    /// C++ test: testGenerateID
    /// Creates a DHTNode and verifies that the generated ID has the correct
    /// length (DHT_ID_LENGTH = 20 bytes). The C++ test simply prints the hex
    /// of the generated ID; we verify the length instead.
    #[test]
    fn test_generate_id() {
        let node = DHTNode::new();
        let id = node.get_id();
        assert_eq!(id.len(), DHT_ID_LENGTH);
    }
}