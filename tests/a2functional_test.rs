// Migrated from aria2 test/a2functionalTest.cc

use aria2_rs::a2functional::{strjoin, LastAccessTime, LeastRecentAccess};

#[test]
fn test_strjoin() {
    let mut v: Vec<String> = Vec::new();
    assert_eq!(strjoin(&v, " "), "");

    v.push("A".to_string());
    assert_eq!(strjoin(&v, " "), "A");

    v.push("hero".to_string());
    v.push("is".to_string());
    v.push("lonely".to_string());

    assert_eq!(strjoin(&v, " "), "A hero is lonely");
}

/// Mirror of the C++ test helper struct `LastAccess`.
struct LastAccess {
    last_access: i64,
}

impl LastAccessTime for LastAccess {
    fn get_last_access_time(&self) -> i64 {
        self.last_access
    }
}

#[test]
fn test_least_recent_access() {
    // Push entries in descending order (99 down to 0), like the C++ test.
    let mut v: Vec<LastAccess> = Vec::new();
    for i in (0..100).rev() {
        v.push(LastAccess { last_access: i });
    }
    // Sorting with LeastRecentAccess orders by ascending last-access time.
    v.sort_by(|a, b| LeastRecentAccess::compare(a, b));
    for (i, item) in v.iter().enumerate() {
        assert_eq!(item.get_last_access_time(), i as i64);
    }
}