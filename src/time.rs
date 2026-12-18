//! Migrated from aria2 `TimeA2.h` / `TimeA2.cc`.
//!
//! A lightweight timestamp wrapper providing HTTP-date parsing (RFC 1123,
//! RFC 850, extended RFC 850, asctime) and formatting. Parsing is done
//! manually (rather than via `strptime`) so that it tolerates the lenient
//! weekday names and space-padded day-of-month that the C original accepts.

use chrono::{TimeZone, Utc};

use crate::timegm::{timegm, Tm};

/// A point in time, optionally "bad" (failed to parse).
#[derive(Debug, Clone, Copy)]
pub struct Time {
    epoch: i64,
    good: bool,
}

impl Time {
    /// The current system time.
    pub fn now() -> Self {
        let epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Time { epoch, good: true }
    }

    /// Constructs a `Time` from a Unix epoch value.
    pub fn from_epoch(sec: i64) -> Self {
        Time { epoch: sec, good: true }
    }

    /// A "null" time: epoch 0 and marked bad.
    pub fn null() -> Self {
        Time { epoch: 0, good: false }
    }

    /// True if this time was successfully established.
    pub fn good(&self) -> bool {
        self.good
    }

    /// True if this time is bad (failed to parse).
    pub fn bad(&self) -> bool {
        !self.good
    }

    /// The Unix epoch value.
    pub fn get_time_from_epoch(&self) -> i64 {
        self.epoch
    }

    /// Sets the time from a Unix epoch value, marking it good.
    pub fn set_time_from_epoch(&mut self, sec: i64) {
        self.epoch = sec;
        self.good = true;
    }

    /// Formats as an RFC 1123 HTTP date, e.g.
    /// `"Sat, 06 Sep 2008 15:26:33 GMT"`.
    pub fn to_http_date(&self) -> String {
        match Utc.timestamp_opt(self.epoch, 0).single() {
            Some(dt) => dt.format("%a, %d %b %Y %H:%M:%S GMT").to_string(),
            None => String::new(),
        }
    }

    /// Parses an RFC 1123 date: `"Sat, 06 Sep 2008 15:26:33 GMT"`.
    pub fn parse_rfc1123(datetime: &str) -> Self {
        parse_comma_date(datetime, "GMT")
    }

    /// Like [`Time::parse_rfc1123`] but with a trailing `"+0000"` instead of
    /// `"GMT"`.
    pub fn parse_rfc1123_alt(datetime: &str) -> Self {
        parse_comma_date(datetime, "+0000")
    }

    /// Parses an RFC 850 date with a 2-digit year:
    /// `"Saturday, 06-Sep-08 15:26:33 GMT"`.
    pub fn parse_rfc850(datetime: &str) -> Self {
        parse_dash_date(datetime, 2)
    }

    /// Parses an extended RFC 850 date with a 4-digit year:
    /// `"Saturday, 06-Sep-2008 15:26:33 GMT"`.
    pub fn parse_rfc850_ext(datetime: &str) -> Self {
        parse_dash_date(datetime, 4)
    }

    /// Parses an ANSI C asctime date: `"Sun Sep  6 15:26:33 2008"`.
    pub fn parse_ascctime(datetime: &str) -> Self {
        let toks: Vec<&str> = datetime.split_whitespace().collect();
        if toks.len() != 5 {
            return Time::null();
        }
        // [weekday, Mon, DD, HH:MM:SS, YYYY]
        let mon = match month_index(toks[1]) {
            Some(m) => m,
            None => return Time::null(),
        };
        let day: i32 = match toks[2].parse() {
            Ok(d) => d,
            Err(_) => return Time::null(),
        };
        let (h, m, s) = match parse_hms(toks[3]) {
            Some(t) => t,
            None => return Time::null(),
        };
        let year: i32 = match toks[4].parse() {
            Ok(y) => y,
            Err(_) => return Time::null(),
        };
        match make_time(year, mon, day, h, m, s) {
            Some(epoch) => Time { epoch, good: true },
            None => Time::null(),
        }
    }

    /// Tries RFC 1123, RFC 1123-alt, RFC 850, asctime and extended RFC 850 in
    /// turn, returning the first successfully parsed time.
    pub fn parse_http_date(datetime: &str) -> Self {
        for f in [
            Time::parse_rfc1123,
            Time::parse_rfc1123_alt,
            Time::parse_rfc850,
            Time::parse_ascctime,
            Time::parse_rfc850_ext,
        ] {
            let t = f(datetime);
            if t.good() {
                return t;
            }
        }
        Time::null()
    }
}

impl PartialEq for Time {
    fn eq(&self, other: &Self) -> bool {
        self.epoch == other.epoch
    }
}
impl Eq for Time {}
impl PartialOrd for Time {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Time {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.epoch.cmp(&other.epoch)
    }
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn make_time(year: i32, mon: u32, day: i32, h: i32, m: i32, s: i32) -> Option<i64> {
    if !(0..=11).contains(&mon) {
        return None;
    }
    let tm = Tm {
        tm_year: year - 1900,
        tm_mon: mon as i32,
        tm_mday: day,
        tm_hour: h,
        tm_min: m,
        tm_sec: s,
        ..Default::default()
    };
    let ts = timegm(&tm);
    if ts == -1 {
        None
    } else {
        Some(ts)
    }
}

fn month_index(name: &str) -> Option<u32> {
    if name.len() < 3 {
        return None;
    }
    let p = &name[..3].to_ascii_lowercase();
    let months = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    months.iter().position(|&m| m == p).map(|i| i as u32)
}

fn parse_hms(s: &str) -> Option<(i32, i32, i32)> {
    let mut it = s.split(':');
    let h: i32 = it.next()?.parse().ok()?;
    let m: i32 = it.next()?.parse().ok()?;
    let sec: i32 = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None; // trailing garbage
    }
    Some((h, m, sec))
}

/// Parses `"<weekday>, DD Mon YYYY HH:MM:SS <tz>"` where `tz` is the expected
/// trailing timezone token (`"GMT"` or `"+0000"`).
fn parse_comma_date(datetime: &str, tz: &str) -> Time {
    let comma = match datetime.find(',') {
        Some(c) => c,
        None => return Time::null(),
    };
    let rest = datetime[comma + 1..].trim_start();
    let toks: Vec<&str> = rest.split_whitespace().collect();
    if toks.len() != 5 {
        return Time::null();
    }
    if toks[4] != tz {
        return Time::null();
    }
    // [DD, Mon, YYYY, HH:MM:SS, tz]
    let day: i32 = match toks[0].parse() {
        Ok(d) => d,
        Err(_) => return Time::null(),
    };
    let mon = match month_index(toks[1]) {
        Some(m) => m,
        None => return Time::null(),
    };
    let year: i32 = match toks[2].parse() {
        Ok(y) => y,
        Err(_) => return Time::null(),
    };
    let (h, m, s) = match parse_hms(toks[3]) {
        Some(t) => t,
        None => return Time::null(),
    };
    match make_time(year, mon, day, h, m, s) {
        Some(epoch) => Time { epoch, good: true },
        None => Time::null(),
    }
}

/// Parses `"<weekday>, DD-Mon-YYYY HH:MM:SS GMT"` where the year has exactly
/// `year_digits` digits (2 for RFC 850, 4 for extended RFC 850).
fn parse_dash_date(datetime: &str, year_digits: usize) -> Time {
    let comma = match datetime.find(',') {
        Some(c) => c,
        None => return Time::null(),
    };
    let rest = datetime[comma + 1..].trim_start();
    let toks: Vec<&str> = rest.split_whitespace().collect();
    if toks.len() != 3 {
        return Time::null();
    }
    if toks[2] != "GMT" {
        return Time::null();
    }
    // [DD-Mon-YY(YYYY), HH:MM:SS, GMT]
    let dmy: Vec<&str> = toks[0].split('-').collect();
    if dmy.len() != 3 {
        return Time::null();
    }
    let day: i32 = match dmy[0].parse() {
        Ok(d) => d,
        Err(_) => return Time::null(),
    };
    let mon = match month_index(dmy[1]) {
        Some(m) => m,
        None => return Time::null(),
    };
    let year_str = dmy[2];
    if year_str.len() != year_digits || !year_str.bytes().all(|b| b.is_ascii_digit()) {
        return Time::null();
    }
    let year: i32 = match year_str.parse() {
        Ok(y) => y,
        Err(_) => return Time::null(),
    };
    let year = if year_digits == 2 {
        // %y semantics: 00-68 -> 2000-2068, 69-99 -> 1969-1999
        let n = year % 100;
        if n <= 68 {
            2000 + n
        } else {
            1900 + n
        }
    } else {
        year
    };
    let (h, m, s) = match parse_hms(toks[1]) {
        Some(t) => t,
        None => return Time::null(),
    };
    match make_time(year, mon, day, h, m, s) {
        Some(epoch) => Time { epoch, good: true },
        None => Time::null(),
    }
}