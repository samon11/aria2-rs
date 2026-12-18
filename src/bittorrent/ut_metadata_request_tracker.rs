//! ut_metadata request tracker.
//!
//! Migrated from aria2 `UTMetadataRequestTracker.h` /
//! `UTMetadataRequestTracker.cc`.
//!
//! Tracks the metadata piece indexes that have been requested but not yet
//! fully received, so duplicate requests are not issued and timed-out
//! requests can be re-queued.

use std::time::{Duration, Instant};

/// How long a dispatched request may remain outstanding before it is
/// considered timed out (C++ `TIMEOUT = 20_s`).
const TIMEOUT: Duration = Duration::from_secs(20);

/// Maximum number of concurrently outstanding metadata requests
/// (C++ `MAX_OUTSTANDING_REQUEST = 1`).
const MAX_OUTSTANDING_REQUEST: usize = 1;

/// One tracked request: the metadata piece index and the time it was
/// dispatched.
#[derive(Debug, Clone)]
pub struct RequestEntry {
    index: usize,
    dispatched_time: Instant,
}

impl RequestEntry {
    /// Creates an entry for `index`, dispatched now.
    pub fn new(index: usize) -> Self {
        Self {
            index,
            dispatched_time: Instant::now(),
        }
    }

    /// Returns the tracked piece index.
    pub fn get_index(&self) -> usize {
        self.index
    }

    /// Returns true when at least `t` elapsed since this request was
    /// dispatched.
    pub fn elapsed(&self, t: Duration) -> bool {
        self.dispatched_time.elapsed() >= t
    }
}

impl PartialEq for RequestEntry {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

/// Tracks outstanding ut_metadata piece requests.
#[derive(Debug, Default)]
pub struct UTMetadataRequestTracker {
    tracked_requests: Vec<RequestEntry>,
}

impl UTMetadataRequestTracker {
    /// Creates an empty tracker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a request index to the tracking list.
    ///
    /// Mirrors the C++ `add`.
    pub fn add(&mut self, index: usize) {
        self.tracked_requests.push(RequestEntry::new(index));
    }

    /// Returns true when `index` is tracked.
    ///
    /// Mirrors the C++ `tracks`.
    pub fn tracks(&self, index: usize) -> bool {
        self.tracked_requests
            .iter()
            .any(|entry| entry.index == index)
    }

    /// Removes `index` from the tracking list (no-op when absent).
    ///
    /// Mirrors the C++ `remove`.
    pub fn remove(&mut self, index: usize) {
        if let Some(pos) = self.tracked_requests.iter().position(|e| e.index == index) {
            self.tracked_requests.remove(pos);
        }
    }

    /// Returns all tracked indexes in insertion order.
    ///
    /// Mirrors the C++ `getAllTrackedIndex`.
    pub fn get_all_tracked_index(&self) -> Vec<usize> {
        self.tracked_requests.iter().map(|e| e.index).collect()
    }

    /// Removes requests that timed out and returns their indexes.
    ///
    /// Mirrors the C++ `removeTimeoutEntry`.
    pub fn remove_timeout_entry(&mut self) -> Vec<usize> {
        let mut indexes = Vec::new();
        self.tracked_requests.retain(|entry| {
            if entry.elapsed(TIMEOUT) {
                indexes.push(entry.index);
                false
            } else {
                true
            }
        });
        indexes
    }

    /// Returns the number of tracked requests.
    ///
    /// Mirrors the C++ `count`.
    pub fn count(&self) -> usize {
        self.tracked_requests.len()
    }

    /// Returns how many additional requests this tracker can take.
    ///
    /// Mirrors the C++ `avail`.
    pub fn avail(&self) -> usize {
        if MAX_OUTSTANDING_REQUEST > self.count() {
            MAX_OUTSTANDING_REQUEST - self.count()
        } else {
            0
        }
    }
}