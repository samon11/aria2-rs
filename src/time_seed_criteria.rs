//! Migrated from aria2 `TimeSeedCriteria.h`.
//!
//! [`TimeSeedCriteria`] decides whether a torrent should be seeded based on
//! how much time has elapsed since seeding started.

use std::time::Duration;

use crate::wallclock::wallclock;

/// Seed criteria based on elapsed seeding time.
///
/// The C++ original holds a [`Timer`](crate) `watch_` captured at construction
/// (and refreshed by [`TimeSeedCriteria::reset`]); [`evaluate`] compares the
/// wallclock delta against the configured duration. The Rust port records the
/// wallclock elapsed value at construction/reset as `start`.
#[derive(Debug, Clone)]
pub struct TimeSeedCriteria {
    duration: Duration,
    start: Duration,
}

impl TimeSeedCriteria {
    /// Creates criteria that consider seeding complete after `duration` has
    /// elapsed since the last reset (or construction).
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            start: wallclock().elapsed(),
        }
    }

    /// Returns `true` if at least the configured duration has elapsed since
    /// the last [`TimeSeedCriteria::reset`] (or construction).
    pub fn evaluate(&self) -> bool {
        wallclock().elapsed().saturating_sub(self.start) >= self.duration
    }

    /// Restarts the elapsed-time counter.
    pub fn reset(&mut self) {
        self.start = wallclock().elapsed();
    }

    /// Updates the required seeding duration.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
    }

    /// Returns the required seeding duration.
    pub fn get_duration(&self) -> Duration {
        self.duration
    }
}