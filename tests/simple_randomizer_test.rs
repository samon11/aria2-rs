// Migrated from aria2 test/SimpleRandomizerTest.cc

//! Test-first migration of the C++ SimpleRandomizer test.

use aria2_rs::simple_randomizer::SimpleRandomizer;

/// Verifies that the singleton `SimpleRandomizer` produces distinct random
/// buffers: it draws 5000 buffers of 257 random bytes each and asserts that
/// all 5000 buffers are unique.
#[test]
fn test_get_random_bytes() {
    let rd = SimpleRandomizer::get_instance();
    let mut seen: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    for _ in 0..5000 {
        let mut buf = vec![0u8; 257];
        rd.get_random_bytes(&mut buf);
        seen.insert(buf);
    }
    assert_eq!(seen.len(), 5000);
}