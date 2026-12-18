//! Cookie helpers, migrated from aria2 `cookie_helper.h` / `cookie_helper.cc`.

use crate::cookie::Cookie;
use chrono::{NaiveDate, TimeZone, Utc};
use std::net::{Ipv4Addr, Ipv6Addr};

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn is_delimiter(c: u8) -> bool {
    c == 0x09 || (0x20..=0x2f).contains(&c) || (0x3b..=0x40).contains(&c) || (0x5b..=0x60).contains(&c) || (0x7b..=0x7e).contains(&c)
}

fn leading_digits(token: &str) -> Option<(i64, usize)> {
    let mut value = 0_i64;
    let mut len = 0;
    for (idx, c) in token.bytes().enumerate() {
        if !c.is_ascii_digit() {
            break;
        }
        value = value * 10 + i64::from(c - b'0');
        len = idx + 1;
    }
    if len == 0 {
        None
    } else {
        Some((value, len))
    }
}

fn integer_token(token: &str, max_len: usize) -> Option<i64> {
    let (value, len) = leading_digits(token)?;
    if len <= max_len {
        Some(value)
    } else {
        None
    }
}

/// Parses an HTTP date using the token algorithm from RFC 6265 section 5.1.1.
pub fn parse_date(input: &str) -> Option<i64> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if is_delimiter(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && !is_delimiter(bytes[i]) {
            i += 1;
        }
        tokens.push(&input[start..i]);
    }

    let mut day_of_month = 0;
    let mut found_day_of_month = false;
    let mut month = 0;
    let mut found_month = false;
    let mut year = 0;
    let mut found_year = false;
    let mut hour = 0;
    let mut minute = 0;
    let mut second = 0;
    let mut found_time = false;

    for token in tokens {
        if !found_time {
            let token_bytes = token.as_bytes();
            let mut end = 0;
            while end < token_bytes.len() && token_bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > 0
                && end <= 2
                && end < token_bytes.len()
                && token_bytes[end] == b':'
            {
                let mut m_end = end + 1;
                while m_end < token_bytes.len() && token_bytes[m_end].is_ascii_digit() {
                    m_end += 1;
                }
                if m_end - (end + 1) > 0
                    && m_end - (end + 1) <= 2
                    && m_end < token_bytes.len()
                    && token_bytes[m_end] == b':'
                {
                    let mut s_end = m_end + 1;
                    while s_end < token_bytes.len() && token_bytes[s_end].is_ascii_digit() {
                        s_end += 1;
                    }
                    if s_end - (m_end + 1) > 0 && s_end - (m_end + 1) <= 2 {
                        found_time = true;
                        hour = token[0..end].parse().ok()?;
                        minute = token[end + 1..m_end].parse().ok()?;
                        second = token[m_end + 1..s_end].parse().ok()?;
                        continue;
                    }
                }
            }
        }

        if !found_day_of_month {
            if let Some(value) = integer_token(token, 2) {
                found_day_of_month = true;
                day_of_month = value;
                continue;
            }
        }
        if !found_month {
            if token.len() >= 3 {
                let prefix = token[..3].to_ascii_lowercase();
                if let Some(index) = MONTHS.iter().position(|m| *m == prefix) {
                    found_month = true;
                    month = index as i64 + 1;
                    continue;
                }
            }
        }
        if !found_year {
            if let Some(value) = integer_token(token, 4) {
                found_year = true;
                year = value;
                continue;
            }
        }
    }

    if (70..=99).contains(&year) {
        year += 1900;
    } else if (0..=69).contains(&year) {
        year += 2000;
    }
    if !found_day_of_month
        || !found_month
        || !found_year
        || !found_time
        || !(1..=31).contains(&day_of_month)
        || year < 1601
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    if [4, 6, 9, 11].contains(&month) && day_of_month > 30 {
        return None;
    }
    if month == 2 {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let max_day = if leap { 29 } else { 28 };
        if day_of_month > max_day {
            return None;
        }
    }

    let date = NaiveDate::from_ymd_opt(year as i32, month as u32, day_of_month as u32)?;
    let date_time = date.and_hms_opt(hour as u32, minute as u32, second as u32)?;
    Utc.from_utc_datetime(&date_time).timestamp().try_into().ok()
}

/// Mirrors C++ `cookie::domainMatch`.
pub fn domain_match(request_host: &str, domain: &str) -> bool {
    if request_host == domain {
        return true;
    }
    if is_numeric_host(request_host) || domain.is_empty() {
        return false;
    }
    let Some(prefix_len) = request_host.len().checked_sub(domain.len()) else {
        return false;
    };
    request_host.ends_with(domain)
        && prefix_len > 0
        && request_host.as_bytes()[prefix_len - 1] == b'.'
}

/// Mirrors C++ `cookie::pathMatch`.
pub fn path_match(request_path: &str, path: &str) -> bool {
    if request_path == path {
        return true;
    }
    if !request_path.starts_with(path) {
        return false;
    }
    path.ends_with('/')
        || request_path
            .as_bytes()
            .get(path.len())
            .copied()
            .is_some_and(|c| c == b'/')
}

/// Returns true for numeric IPv4/IPv6 hosts.
pub fn is_numeric_host(host: &str) -> bool {
    host.parse::<Ipv4Addr>().is_ok() || host.parse::<Ipv6Addr>().is_ok()
}

fn good_path(path: &str) -> bool {
    path.starts_with('/')
}

fn canonicalize_host(host: &str) -> String {
    host.to_ascii_lowercase()
}

fn strip(input: &str) -> &str {
    input.trim_matches(|c: char| c == ' ' || c == '\t' || c == '\r' || c == '\n')
}

fn parse_max_age(value: &str, creation_time: i64) -> Option<i64> {
    if value.is_empty() {
        return None;
    }
    let mut chars = value.chars();
    let first = chars.next()?;
    if first != '-' && !first.is_ascii_digit() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_digit()) {
        return None;
    }
    let delta: i64 = value.parse().ok()?;
    if delta <= 0 {
        Some(0)
    } else if creation_time > i64::MAX - delta {
        Some(i64::MAX)
    } else {
        let n = creation_time + delta;
        if n < 0 || n > i64::MAX {
            Some(i64::MAX)
        } else {
            Some(n)
        }
    }
}

/// Parses a Set-Cookie header value, mirroring C++ `cookie::parse`.
pub fn parse(
    cookie_str: &str,
    request_host: &str,
    default_path: &str,
    creation_time: i64,
) -> Option<Cookie> {
    let nv_end = cookie_str.find(';').unwrap_or(cookie_str.len());
    let name_part = &cookie_str[..nv_end];
    let eq = name_part.find('=')?;
    let cookie_name = strip(&name_part[..eq]);
    if cookie_name.is_empty() {
        return None;
    }
    let mut cookie_value = strip(&name_part[eq + 1..]);
    cookie_value = cookie_value.trim_matches('"');

    let mut expiry_time = 0;
    let mut found_expires = false;
    let mut persistent = false;
    let mut max_age = 0;
    let mut found_max_age = false;
    let mut cookie_domain = String::new();
    let mut cookie_path = String::new();
    let mut secure = false;
    let mut http_only = false;

    let mut i = nv_end;
    if i < cookie_str.len() {
        i += 1;
    }
    while i < cookie_str.len() {
        let attr_end = cookie_str[i..].find(';').map(|p| i + p).unwrap_or(cookie_str.len());
        let attribute = &cookie_str[i..attr_end];
        let (name, value) = match attribute.find('=') {
            Some(eq) => (strip(&attribute[..eq]), strip(&attribute[eq + 1..])),
            None => (strip(attribute), ""),
        };

        if name.eq_ignore_ascii_case("expires") {
            expiry_time = parse_date(value)?;
            found_expires = true;
        } else if name.eq_ignore_ascii_case("max-age") {
            max_age = parse_max_age(value, creation_time)?;
            found_max_age = true;
        } else if name.eq_ignore_ascii_case("domain") {
            if value.is_empty() {
                return None;
            }
            cookie_domain = value.trim_start_matches('.').to_string();
            if cookie_domain.is_empty() {
                return None;
            }
        } else if name.eq_ignore_ascii_case("path") {
            if good_path(value) {
                cookie_path = value.to_string();
            } else {
                cookie_path = default_path.to_string();
            }
        } else if name.eq_ignore_ascii_case("secure") {
            secure = true;
        } else if name.eq_ignore_ascii_case("httponly") {
            http_only = true;
        }

        i = attr_end;
        if i < cookie_str.len() {
            i += 1;
        }
    }

    if found_max_age {
        expiry_time = max_age;
        persistent = true;
    } else if found_expires {
        persistent = true;
    } else {
        expiry_time = i64::MAX;
        persistent = false;
    }

    let canonicalized_host = canonicalize_host(request_host);
    let mut host_only = false;
    if cookie_domain.is_empty() {
        host_only = true;
        cookie_domain = canonicalized_host;
    } else if domain_match(&canonicalized_host, &cookie_domain) {
        host_only = is_numeric_host(&canonicalized_host);
    } else {
        return None;
    }
    if cookie_path.is_empty() {
        cookie_path = default_path.to_string();
    }

    let mut cookie = Cookie::default();
    cookie.set_name(cookie_name);
    cookie.set_value(cookie_value);
    cookie.set_expiry_time(expiry_time);
    cookie.set_persistent(persistent);
    cookie.set_domain(&cookie_domain);
    cookie.set_host_only(host_only);
    cookie.set_path(&cookie_path);
    cookie.set_secure(secure);
    cookie.set_http_only(http_only);
    cookie.set_creation_time(creation_time);
    cookie.set_last_access_time(creation_time);
    Some(cookie)
}

/// Mirrors C++ `cookie::reverseDomainLevel`.
pub fn reverse_domain_level(domain: &str) -> String {
    if domain.is_empty() {
        return String::new();
    }
    let trimmed = domain.trim_end_matches('.');
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .split('.')
        .rev()
        .collect::<Vec<_>>()
        .join(".")
}
