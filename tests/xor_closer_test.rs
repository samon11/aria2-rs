// Migrated from aria2 XORCloserTest.cc
// Tests XORCloser: sorting node IDs by XOR distance to a target key.

use std::cmp::Ordering;

use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::xor_closer::XORCloser;

/// Mirrors XORCloserTest::testOperator.
#[test]
fn test_operator() {
    // C++: six 20-byte keys, zero-filled, then specific bytes overwritten.
    let mut keys = vec![[0u8; DHT_ID_LENGTH]; 6];
    keys[0][0] = 0xf0;
    keys[1][0] = 0xb0;
    keys[2][0] = 0xa0;
    keys[3][0] = 0x80;
    keys[4][0] = 0x00;
    keys[4][DHT_ID_LENGTH - 1] = 0x01;
    keys[5][0] = 0x00;

    // C++: std::sort(l.begin(), l.end(), XORCloser(keys[2], DHT_ID_LENGTH));
    let closer = XORCloser::new(&keys[2]);
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| {
        if closer.closer(&keys[a], &keys[b]) {
            Ordering::Less
        } else if closer.closer(&keys[b], &keys[a]) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });

    // C++ asserts the sorted deque order:
    // keys[2], keys[1], keys[3], keys[0], keys[5], keys[4]
    assert_eq!(order, vec![2, 1, 3, 0, 5, 4]);
}