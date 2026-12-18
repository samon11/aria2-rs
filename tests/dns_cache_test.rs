// Migrated from aria2 DNSCacheTest.cc

use aria2_rs::dns_cache::DnsCache;

/// Helper to create a cache pre-populated with the test entries,
/// matching the C++ setUp() method.
fn setup_cache() -> DnsCache {
    let mut cache = DnsCache::new();
    cache.put("www", "192.168.0.1", 80);
    cache.put("www", "::1", 80);
    cache.put("ftp", "192.168.0.1", 21);
    cache.put("proxy", "192.168.1.2", 8080);
    cache
}

#[test]
fn test_find() {
    let cache = setup_cache();
    assert_eq!(cache.find("www", 80), "192.168.0.1");
    assert_eq!(cache.find("ftp", 21), "192.168.0.1");
    assert_eq!(cache.find("proxy", 8080), "192.168.1.2");
    assert_eq!(cache.find("www", 8080), "");
    assert_eq!(cache.find("another", 80), "");
}

#[test]
fn test_mark_bad() {
    let mut cache = setup_cache();
    cache.mark_bad("www", "192.168.0.1", 80);
    // After marking the first address bad, the next one should be returned
    assert_eq!(cache.find("www", 80), "::1");
}

#[test]
fn test_put_bad_addr() {
    let mut cache = setup_cache();
    cache.mark_bad("www", "192.168.0.1", 80);
    // Putting a bad address back should not make it available again
    cache.put("www", "192.168.0.1", 80);
    assert_eq!(cache.find("www", 80), "::1");
}

#[test]
fn test_remove() {
    let mut cache = setup_cache();
    cache.remove("www", 80);
    assert_eq!(cache.find("www", 80), "");
}