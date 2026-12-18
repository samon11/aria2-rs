//! Migrated from aria2 `TimerA2.h` / `TimerA2.cc`.
//!
//! A point-in-time value on the (process-wide) steady clock, used for
//! have-entry registration times, bad-peer expiries and drop start times.
//! The C++ `Timer` wraps a `std::chrono::steady_clock::time_point`; this
//! port stores signed milliseconds relative to a process-wide origin
//! [`Instant`], preserving the ordering and difference semantics the
//! migrated code relies on.
//!
//! `Timer::new` corresponds to the C++ default constructor (current time,
//! with the 24h offset applied), `Timer::from_duration` / `Timer::from_secs`
//! to `Timer(duration)` (epoch-relative), and `Timer::zero` to
//! `Timer::zero()`.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// C++ TimerA2.cc: `constexpr auto OFFSET = 24_h;` is added to the current
/// time so that a zero time value can be treated as a special case.
const OFFSET_MS: i64 = 24 * 3600 * 1000;

fn origin() -> &'static Instant {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now)
}

fn duration_to_ms(duration: Duration) -> i64 {
    duration.as_millis().min(i64::MAX as u128) as i64
}

fn ms_to_duration(ms: i64) -> Duration {
    if ms <= 0 {
        Duration::ZERO
    } else {
        Duration::from_millis(ms as u64)
    }
}

/// A point in time on the steady clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timer {
    tp_ms: i64,
}

impl Timer {
    /// Current time (C++ `Timer()`).
    pub fn new() -> Self {
        Timer {
            tp_ms: duration_to_ms(origin().elapsed()) + OFFSET_MS,
        }
    }

    /// The time value zero (C++ `Timer::zero()`).
    pub fn zero() -> Self {
        Timer { tp_ms: 0 }
    }

    /// The time point `duration` after epoch zero (C++ `Timer(duration)`).
    pub fn from_duration(duration: Duration) -> Self {
        Timer {
            tp_ms: duration_to_ms(duration),
        }
    }

    /// The time point `secs` seconds after epoch zero. Convenience for the
    /// C++ chrono literals such as `Timer(10_s)`.
    pub fn from_secs(secs: i64) -> Self {
        Timer {
            tp_ms: secs.saturating_mul(1000),
        }
    }

    /// Returns true if this timer's time value is zero (C++ `Timer::isZero`).
    pub fn is_zero(&self) -> bool {
        self.tp_ms == 0
    }

    /// Advances the time point by `duration` (C++ `Timer::advance`).
    pub fn advance(&mut self, duration: Duration) {
        self.tp_ms = self.tp_ms.saturating_add(duration_to_ms(duration));
    }

    fn now_ms() -> i64 {
        duration_to_ms(origin().elapsed()) + OFFSET_MS
    }

    /// The time elapsed since this time point, clamped to zero
    /// (C++ `Timer::difference()`).
    pub fn elapsed(&self) -> Duration {
        let now = Self::now_ms();
        if now < self.tp_ms {
            Duration::ZERO
        } else {
            ms_to_duration(now - self.tp_ms)
        }
    }

    /// `other - self`, clamped to zero
    /// (C++ `Timer::difference(const Timer& timer)`).
    pub fn difference(&self, other: &Timer) -> Duration {
        if other.tp_ms < self.tp_ms {
            Duration::ZERO
        } else {
            ms_to_duration(other.tp_ms - self.tp_ms)
        }
    }
}

impl Default for Timer {
    fn default() -> Self {
        Timer::new()
    }
}