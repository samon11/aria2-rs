// Timer - migrated from aria2 TimerA2.h (Timer class)
// Stub implementation - tests will fail until real implementation is provided.
//
// NOTE: Timer is a general-purpose utility, but it is placed under the dht
// module for now because its only current consumers (PeerAddrEntry,
// DHTPeerAnnounceEntry) are migrated as part of the DHT module.

use std::time::Duration;

/// A simple timer that records when it was started and can report elapsed
/// time. The zero state represents "never started".
#[derive(Debug, Clone)]
pub struct Timer {
    start: Option<std::time::Instant>,
}

impl Timer {
    /// Creates a timer that is started at the current time.
    pub fn new() -> Self {
        Timer {
            start: Some(std::time::Instant::now()),
        }
    }

    /// Returns a timer in the zero state (time value is zero).
    pub fn zero() -> Self {
        Timer { start: None }
    }

    /// Returns true if this timer's time value is zero.
    pub fn is_zero(&self) -> bool {
        self.start.is_none()
    }

    /// Returns the time elapsed since the timer was started.
    /// Returns a zero duration if the timer is in the zero state.
    pub fn time(&self) -> Duration {
        match self.start {
            Some(start) => start.elapsed(),
            None => Duration::from_secs(0),
        }
    }

    /// Returns true if at least `duration` has elapsed since the timer was
    /// started. Timers in the zero state always report true (infinitely
    /// stale), matching the C++ semantics used by
    /// DHTPeerAnnounceEntry::removeStalePeerAddrEntry.
    pub fn is_stale(&self, duration: Duration) -> bool {
        match self.start {
            Some(start) => start.elapsed() >= duration,
            None => true,
        }
    }

    /// Resets the timer to the zero state.
    pub fn reset(&mut self) {
        self.start = None;
    }

    /// (Re)starts the timer at the current time.
    pub fn start(&mut self) {
        self.start = Some(std::time::Instant::now());
    }
}

impl Default for Timer {
    fn default() -> Self {
        Timer::new()
    }
}