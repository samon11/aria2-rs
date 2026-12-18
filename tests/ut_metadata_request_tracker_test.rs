// Migrated from aria2 test/UTMetadataRequestTrackerTest.cc

use aria2_rs::bittorrent::ut_metadata_request_tracker::UTMetadataRequestTracker;

/// Mirrors UTMetadataRequestTrackerTest::testAdd.
///
/// Creates a UTMetadataRequestTracker. Adds index 1. Asserts that
/// tracks(1) returns true.
#[test]
fn test_add() {
    let mut tr = UTMetadataRequestTracker::new();
    tr.add(1);
    assert!(tr.tracks(1));
}

/// Mirrors UTMetadataRequestTrackerTest::testRemove.
///
/// Creates a UTMetadataRequestTracker. Adds index 1, then removes it.
/// Asserts that tracks(1) returns false.
#[test]
fn test_remove() {
    let mut tr = UTMetadataRequestTracker::new();
    tr.add(1);
    tr.remove(1);
    assert!(!tr.tracks(1));
}

/// Mirrors UTMetadataRequestTrackerTest::testGetAllTrackedIndex.
///
/// Creates a UTMetadataRequestTracker. Adds indexes 1 and 2. Calls
/// get_all_tracked_index(). Asserts the returned vector has 2 elements:
/// [1, 2].
#[test]
fn test_get_all_tracked_index() {
    let mut tr = UTMetadataRequestTracker::new();
    tr.add(1);
    tr.add(2);

    let indexes = tr.get_all_tracked_index();
    assert_eq!(indexes.len(), 2);
    assert_eq!(indexes[0], 1);
    assert_eq!(indexes[1], 2);
}

/// Mirrors UTMetadataRequestTrackerTest::testCount.
///
/// Creates a UTMetadataRequestTracker. Adds indexes 1 and 2. Asserts
/// that count() returns 2.
#[test]
fn test_count() {
    let mut tr = UTMetadataRequestTracker::new();
    tr.add(1);
    tr.add(2);
    assert_eq!(tr.count(), 2);
}

/// Mirrors UTMetadataRequestTrackerTest::testAvail.
///
/// Creates a UTMetadataRequestTracker. Asserts that avail() returns 1
/// (initially one slot is available). Adds index 1; asserts avail()
/// returns 0. Adds index 2; asserts avail() still returns 0.
#[test]
fn test_avail() {
    let mut tr = UTMetadataRequestTracker::new();
    assert_eq!(tr.avail(), 1);
    tr.add(1);
    assert_eq!(tr.avail(), 0);
    tr.add(2);
    assert_eq!(tr.avail(), 0);
}