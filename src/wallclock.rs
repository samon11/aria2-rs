//! Migrated from aria2 `wallclock.h`.
//!
//! A monotonically controllable wall clock used as the time source for
//! timeouts and seed-criteria evaluation.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// A controllable wall clock.
///
/// In normal operation the clock measures elapsed time since it was created.
/// Tests can reset and advance it to simulate the passage of time
/// deterministically.
#[derive(Debug)]
pub struct Wallclock {
    start: Instant,
    simulated_offset: std::sync::atomic::AtomicU64,
    simulated: std::sync::atomic::AtomicBool,
}

impl Default for Wallclock {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            simulated_offset: std::sync::atomic::AtomicU64::new(0),
            simulated: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl Wallclock {
    /// Resets the clock to zero.
    pub fn reset(&self) {
        self.simulated.store(true, std::sync::atomic::Ordering::SeqCst);
        self.simulated_offset
            .store(0, std::sync::atomic::Ordering::SeqCst);
    }

    /// Advances the clock by `duration`.
    pub fn advance(&self, duration: Duration) {
        self.simulated.store(true, std::sync::atomic::Ordering::SeqCst);
        let current = self
            .simulated_offset
            .load(std::sync::atomic::Ordering::SeqCst);
        self.simulated_offset
            .store(current + duration.as_secs(), std::sync::atomic::Ordering::SeqCst);
    }

    /// Returns the current elapsed time since the last [`Wallclock::reset`].
    pub fn elapsed(&self) -> Duration {
        if self.simulated.load(std::sync::atomic::Ordering::SeqCst) {
            Duration::from_secs(
                self.simulated_offset
                    .load(std::sync::atomic::Ordering::SeqCst),
            )
        } else {
            self.start.elapsed()
        }
    }
}

/// Returns the process-wide wall clock (aria2's `global::wallclock()`).
pub fn wallclock() -> &'static Wallclock {
    static WALLCLOCK: OnceLock<Wallclock> = OnceLock::new();
    WALLCLOCK.get_or_init(Wallclock::default)
}
