//! Migrated from aria2 `SpeedCalc.h` / `SpeedCalc.cc`.
//!
//! Tracks transferred bytes over a sliding window and derives the current,
//! newest and average transfer speeds from them.

use std::collections::VecDeque;
use std::time::Duration;

use crate::timer::Timer;

/// C++ `constexpr auto WINDOW_TIME = 10_s;`
const WINDOW_TIME: Duration = Duration::from_secs(10);

/// Calculates transfer speeds from a sliding window of transferred bytes.
///
/// Mirrors the C++ `SpeedCalc`.
///
/// The C++ class reads `global::wallclock()`; this port uses [`Timer::new`]
/// because the migrated [`Timer`] carries its own monotonic origin, while the
/// migrated [`Wallclock`](crate::wallclock::Wallclock) is not a `Timer` and
/// mixing the two would make every time slot look stale immediately.
pub struct SpeedCalc {
    time_slots: VecDeque<(Timer, i64)>,
    start: Timer,
    accumulated_length: i64,
    bytes_window: i64,
    max_speed: i32,
}

impl SpeedCalc {
    /// Creates a speed calculator (C++ `SpeedCalc()`).
    pub fn new() -> Self {
        Self {
            time_slots: VecDeque::new(),
            start: Timer::new(),
            accumulated_length: 0,
            bytes_window: 0,
            max_speed: 0,
        }
    }

    /// Drops every time slot that fell out of the 10 second window
    /// (C++ `removeStaleTimeSlot`).
    fn remove_stale_time_slot(&mut self, now: &Timer) {
        while let Some(slot) = self.time_slots.front() {
            if slot.0.difference(now) <= WINDOW_TIME {
                break;
            }
            self.bytes_window -= slot.1;
            self.time_slots.pop_front();
        }
    }

    /// Returns the download/upload speed in bytes per second.
    pub fn calculate_speed(&mut self) -> i32 {
        let now = Timer::new();
        self.remove_stale_time_slot(&now);
        if self.time_slots.is_empty() {
            return 0;
        }
        let elapsed = self.time_slots[0].0.difference(&now).as_millis();
        // If the elapsed time is too small, the speed would be rubbish.
        let elapsed = if elapsed == 0 { 1 } else { elapsed as i64 };
        let speed = self.bytes_window.saturating_mul(1000) / elapsed;
        self.max_speed = std::cmp::max(speed, self.max_speed as i64) as i32;
        speed as i32
    }

    /// Returns the speed over the last `seconds` seconds.
    pub fn calculate_newest_speed(&mut self, seconds: i32) -> i32 {
        let now = Timer::new();
        self.remove_stale_time_slot(&now);
        let limit = Duration::from_secs(seconds.max(0) as u64);
        let mut bytes_count: i64 = 0;
        let mut consumed = 0usize;
        for slot in self.time_slots.iter().rev() {
            if slot.0.difference(&now) > limit {
                break;
            }
            bytes_count += slot.1;
            consumed += 1;
        }
        if consumed == 0 {
            return 0;
        }
        // C++ steps the reverse iterator back to the oldest slot it consumed.
        let oldest = &self.time_slots[self.time_slots.len() - consumed];
        let elapsed = oldest.0.difference(&now).as_millis();
        let elapsed = if elapsed == 0 { 1 } else { elapsed as i64 };
        (bytes_count.saturating_mul(1000) / elapsed) as i32
    }

    /// Returns the highest speed seen so far (C++ `getMaxSpeed`).
    pub fn get_max_speed(&self) -> i32 {
        self.max_speed
    }

    /// Returns the average speed since the calculator was (re)started.
    pub fn calculate_avg_speed(&self) -> i32 {
        let now = Timer::new();
        let milli_elapsed = self.start.difference(&now).as_millis();
        // If milliElapsed is too small, the average speed is rubbish, better
        // return 0.
        if milli_elapsed > 4 {
            (self.accumulated_length.saturating_mul(1000) / milli_elapsed as i64) as i32
        } else {
            0
        }
    }

    /// Records `bytes` transferred right now.
    pub fn update(&mut self, bytes: usize) {
        let now = Timer::new();
        self.remove_stale_time_slot(&now);
        let push_new_slot = match self.time_slots.back() {
            None => true,
            Some(slot) => slot.0.difference(&now) >= Duration::from_secs(1),
        };
        if push_new_slot {
            self.time_slots.push_back((now, bytes as i64));
        } else if let Some(slot) = self.time_slots.back_mut() {
            slot.1 += bytes as i64;
        }
        self.bytes_window += bytes as i64;
        self.accumulated_length += bytes as i64;
    }

    /// Forgets every recorded slot and restarts the average-speed clock.
    pub fn reset(&mut self) {
        self.time_slots.clear();
        self.start = Timer::new();
        self.accumulated_length = 0;
        self.bytes_window = 0;
        self.max_speed = 0;
    }
}

impl Default for SpeedCalc {
    fn default() -> Self {
        Self::new()
    }
}
