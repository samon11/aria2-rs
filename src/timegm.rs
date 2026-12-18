//! Migrated from aria2 `timegm.h`.
//!
//! Converts a broken-down UTC time to a Unix timestamp (seconds since
//! 1970-01-01 00:00:00 UTC). This is the opposite of `gmtime_r`.

/// A simplified broken-down time struct for UTC time conversion.
#[derive(Debug, Clone, Default)]
pub struct Tm {
    /// Years since 1900 (C convention: `tm_year`).
    pub tm_year: i32,
    /// Months since January (0-11, C convention: `tm_mon`).
    pub tm_mon: i32,
    /// Day of the month (1-31).
    pub tm_mday: i32,
    /// Hour (0-23).
    pub tm_hour: i32,
    /// Minute (0-59).
    pub tm_min: i32,
    /// Second (0-60).
    pub tm_sec: i32,
}

/// Converts a broken-down UTC time to a Unix timestamp.
///
/// Returns `-1` on error (e.g. month out of range, or overflow on 32-bit
/// platforms for dates beyond 2038-01-19).
///
/// # Arguments
///
/// * `tm` - The broken-down time to convert.
///
/// # Returns
///
/// The Unix timestamp, or `-1` on error.
pub fn timegm(tm: &Tm) -> i64 {
    // Validate the month (0-11). Month 13 (tm_mon == 12) is out of range.
    if tm.tm_mon < 0 || tm.tm_mon > 11 {
        return -1;
    }
    let year = tm.tm_year + 1900;
    let days = days_from_civil(year, tm.tm_mon as u32 + 1, tm.tm_mday);
    days * 86400 + (tm.tm_hour as i64) * 3600 + (tm.tm_min as i64) * 60
        + tm.tm_sec as i64
}

/// Howard Hinnant's `days_from_civil` algorithm: number of days since
/// 1970-01-01 (may be negative for earlier dates). `m` is 1-12.
fn days_from_civil(y: i32, m: u32, d: i32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as i64; // [0, 399]
    let mp = (if m > 2 { m - 3 } else { m + 9 }) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era as i64 * 146097 + doe - 719468
}