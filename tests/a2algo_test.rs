// Migrated from aria2 test/a2algoTest.cc

use aria2_rs::a2algo::max_sequence;

#[test]
fn test_select() {
    let a: [usize; 15] = [1, 2, 3, 4, 7, 10, 11, 12, 13, 14, 15, 100, 112, 113, 114];

    // The C++ original returns a (pointer, length) pair pointing at the
    // longest run of consecutive integers; the Rust port returns the
    // equivalent (start_index, length) pair. The longest run here is
    // {10, 11, 12, 13, 14, 15}, starting at index 5.
    assert_eq!(max_sequence(&a), (5, 6));

    // Empty range.
    assert_eq!(max_sequence(&a[0..0]), (0, 0));

    // First four elements {1, 2, 3, 4} form a consecutive run.
    assert_eq!(max_sequence(&a[0..4]), (0, 4));
}