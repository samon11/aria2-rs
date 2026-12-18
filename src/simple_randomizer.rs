//! Migrated from aria2 `SimpleRandomizer.h` / `SimpleRandomizer.cc`.
//!
//! A small wrapper around a cryptographically-strong-ish random byte source.
//! The C++ original uses platform facilities (`CryptGenRandom` on MinGW,
//! `getentropy`/`RAND_bytes` elsewhere); here we delegate to the `rand` crate,
//! which provides an OS-backed CSPRNG on every platform.

use std::sync::OnceLock;

use rand::Rng;
use rand::RngCore;

/// A singleton random-number / random-byte source.
#[derive(Debug, Default)]
pub struct SimpleRandomizer;

impl SimpleRandomizer {
    /// Returns the process-wide singleton instance, creating it on first use.
    pub fn get_instance() -> &'static SimpleRandomizer {
        static INSTANCE: OnceLock<SimpleRandomizer> = OnceLock::new();
        INSTANCE.get_or_init(|| SimpleRandomizer)
    }

    /// Fills `buf` with random bytes.
    pub fn get_random_bytes(&self, buf: &mut [u8]) {
        rand::thread_rng().fill_bytes(buf);
    }

    /// Returns a random number in `[0, to)`. Panics if `to <= 0`.
    pub fn get_random_number(&self, to: i64) -> i64 {
        assert!(to > 0, "SimpleRandomizer::get_random_number: to must be > 0");
        rand::thread_rng().gen_range(0..to)
    }
}

/// Convenience free function mirroring the singleton usage in the C++ tests.
pub fn get_random_bytes(buf: &mut [u8]) {
    SimpleRandomizer::get_instance().get_random_bytes(buf);
}