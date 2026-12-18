// Migrated from aria2 DHTIDCloserTest.cc
// Tests DHTIDCloser: sorting DHTNodeLookupEntry by XOR distance of node IDs
// to a target ID.

use std::cmp::Ordering;
use std::sync::Arc;

use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::id_closer::DHTIDCloser;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::node_lookup_entry::DHTNodeLookupEntry;

#[test]
fn test_operator() {
    let mut id = [0xf0u8; DHT_ID_LENGTH];
    let e1 = Arc::new(DHTNode::new_with_id(id));
    id[0] = 0xb0;
    let e2 = Arc::new(DHTNode::new_with_id(id));
    id[0] = 0xa0;
    let e3 = Arc::new(DHTNode::new_with_id(id));
    id[0] = 0x80;
    let e4 = Arc::new(DHTNode::new_with_id(id));
    id[0] = 0x00;
    let e5 = Arc::new(DHTNode::new_with_id(id));

    let mut entries = vec![
        DHTNodeLookupEntry::new(e1.clone()),
        DHTNodeLookupEntry::new(e2.clone()),
        DHTNodeLookupEntry::new(e3.clone()),
        DHTNodeLookupEntry::new(e4.clone()),
        DHTNodeLookupEntry::new(e5.clone()),
    ];

    let closer = DHTIDCloser::new(e3.get_id());
    entries.sort_by(|a, b| {
        if closer.closer(a, b) {
            Ordering::Less
        } else if closer.closer(b, a) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });

    // Expected order by XOR distance to e3 (0xa0...): e3, e2, e4, e1, e5.
    assert_eq!(entries[0].node.get_id(), e3.get_id());
    assert_eq!(entries[1].node.get_id(), e2.get_id());
    assert_eq!(entries[2].node.get_id(), e4.get_id());
    assert_eq!(entries[3].node.get_id(), e1.get_id());
    assert_eq!(entries[4].node.get_id(), e5.get_id());
}