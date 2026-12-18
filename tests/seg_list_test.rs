// Migrated from aria2 test/SegListTest.cc
//
// One #[test] fn per registered CPPUNIT_TEST method (4 total).

use aria2_rs::seg_list::SegList;

/// Mirrors SegListTest::testNext.
#[test]
fn test_next() {
    let mut sgl = SegList::<i32>::new_i32();

    // Add segments in random order
    sgl.add_i32(-500, -498);
    sgl.add_i32(5, 10);
    sgl.add_i32(1, 5);

    // Test iteration through segments
    for i in -500..-498 {
        assert!(sgl.has_next());
        assert_eq!(i, sgl.next_i32());
    }

    for i in 5..10 {
        assert!(sgl.has_next());
        assert_eq!(i, sgl.next_i32());
    }

    for i in 1..5 {
        assert!(sgl.has_next());
        assert_eq!(i, sgl.next_i32());
    }

    assert!(!sgl.has_next());
    assert_eq!(0, sgl.next_i32());
}

/// Mirrors SegListTest::testPeek.
#[test]
fn test_peek() {
    let mut sgl = SegList::<i32>::new_i32();
    sgl.add_i32(1, 3);
    sgl.add_i32(4, 5);

    // Peek should not advance the position
    assert_eq!(1, sgl.peek());
    assert_eq!(1, sgl.peek());

    // Next should advance the position
    assert_eq!(1, sgl.next_i32());
    assert_eq!(2, sgl.peek());
    assert_eq!(2, sgl.next_i32());

    assert_eq!(4, sgl.peek());
    assert_eq!(4, sgl.next_i32());
    assert!(!sgl.has_next());
}

/// Mirrors SegListTest::testClear.
#[test]
fn test_clear() {
    let mut sgl = SegList::<i32>::new_i32();
    sgl.add_i32(1, 3);
    assert_eq!(1, sgl.next_i32());

    // Clear should reset the state
    sgl.clear();
    assert!(!sgl.has_next());

    // Should be able to add new segments after clear
    sgl.add_i32(2, 3);
    assert_eq!(2, sgl.next_i32());
}

/// Mirrors SegListTest::testNormalize.
#[test]
fn test_normalize() {
    let mut sgl = SegList::<i32>::new_i32();

    // Add segments that overlap and need normalization
    sgl.add_i32(10, 15);
    sgl.add_i32(0, 1);
    sgl.add_i32(1, 5);
    sgl.add_i32(14, 16);
    sgl.add_i32(2, 4);
    sgl.add_i32(20, 21);

    sgl.normalize_i32();

    // After normalization, segments should be sorted and merged
    // Expected: [0, 5), [10, 16), [20, 21)

    for i in 0..5 {
        assert!(sgl.has_next());
        assert_eq!(i, sgl.next_i32());
    }

    for i in 10..16 {
        assert!(sgl.has_next());
        assert_eq!(i, sgl.next_i32());
    }

    assert!(sgl.has_next());
    assert_eq!(20, sgl.next_i32());
    assert!(!sgl.has_next());
}
