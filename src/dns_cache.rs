//! Migrated from aria2 `DNSCache.h` / `DNSCache.cc`.
//!
//! Caches resolved host names and remembers addresses that have been reported
//! as bad so they are skipped on subsequent lookups.

use std::collections::HashMap;

/// One resolved address and whether it is still considered good.
#[derive(Debug, Clone)]
struct AddrEntry {
    addr: String,
    good: bool,
}

/// All addresses cached for one `(hostname, port)` pair.
#[derive(Debug, Clone, Default)]
struct CacheEntry {
    addr_entries: Vec<AddrEntry>,
}

impl CacheEntry {
    /// Adds `addr` unless it is already cached. Returns `true` when the
    /// address was newly added (mirrors C++ `CacheEntry::add`).
    fn add(&mut self, addr: &str) -> bool {
        if self.addr_entries.iter().any(|e| e.addr == addr) {
            return false;
        }
        self.addr_entries.push(AddrEntry {
            addr: addr.to_string(),
            good: true,
        });
        true
    }

    /// Returns the first address that is still good, or an empty string
    /// (mirrors C++ `CacheEntry::getGoodAddr`).
    fn get_good_addr(&self) -> String {
        for elem in &self.addr_entries {
            if elem.good {
                return elem.addr.clone();
            }
        }
        String::new()
    }

    /// Marks `addr` as bad if present (mirrors C++ `CacheEntry::markBad`).
    fn mark_bad(&mut self, addr: &str) {
        if let Some(entry) = self.addr_entries.iter_mut().find(|e| e.addr == addr) {
            entry.good = false;
        }
    }
}

/// A simple in-memory DNS cache keyed by `(host, port)`.
#[derive(Debug, Clone, Default)]
pub struct DnsCache {
    entries: HashMap<(String, u16), CacheEntry>,
}

impl DnsCache {
    /// Creates an empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores `addr` for `host`:`port`.
    pub fn put(&mut self, host: &str, addr: &str, port: u16) {
        self.entries
            .entry((host.to_string(), port))
            .or_default()
            .add(addr);
    }

    /// Returns the cached address for `host`:`port`, or an empty string if
    /// nothing usable is cached.
    pub fn find(&self, host: &str, port: u16) -> String {
        match self.entries.get(&(host.to_string(), port)) {
            Some(entry) => entry.get_good_addr(),
            None => String::new(),
        }
    }

    /// Marks `addr` for `host`:`port` as bad so [`DnsCache::find`] will skip
    /// it.
    pub fn mark_bad(&mut self, host: &str, addr: &str, port: u16) {
        if let Some(entry) = self.entries.get_mut(&(host.to_string(), port)) {
            entry.mark_bad(addr);
        }
    }

    /// Removes all cached addresses for `host`:`port`.
    pub fn remove(&mut self, host: &str, port: u16) {
        self.entries.remove(&(host.to_string(), port));
    }
}