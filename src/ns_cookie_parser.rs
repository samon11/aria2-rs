//! Netscape cookie file parser, migrated from aria2 `NsCookieParser.cc`.

use crate::cookie::Cookie;
use crate::cookie_helper::is_numeric_host;
use std::fs;

#[derive(Debug)]
pub struct NsCookieParser {
    _private: (),
}

impl Default for NsCookieParser {
    fn default() -> Self {
        Self::new()
    }
}

impl NsCookieParser {
    pub fn new() -> Self {
        Self { _private: () }
    }

    pub fn parse(&self, filename: &str, creation_time: i64) -> Result<Vec<Cookie>, String> {
        let contents = fs::read_to_string(filename)
            .map_err(|e| format!("Failed to open file {}: {}", filename, e))?;
        Ok(self.parse_str(&contents, creation_time))
    }

    pub fn parse_str(&self, contents: &str, creation_time: i64) -> Vec<Cookie> {
        let mut cookies = Vec::new();
        for line in contents.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(cookie) = parse_ns_cookie(line, creation_time) {
                cookies.push(cookie);
            }
        }
        cookies
    }
}

fn parse_ns_cookie(line: &str, creation_time: i64) -> Option<Cookie> {
    let mut fields = line.split('\t');
    let mut domain = fields.next()?.trim_start_matches('.').to_string();
    let include_field = fields.next()?.to_string();
    let path = fields.next()?.to_string();
    let secure_field = fields.next()?.to_string();
    let expiry_field = fields.next()?.to_string();
    let name = fields.next()?.to_string();
    if domain.is_empty() || name.is_empty() || !path.starts_with('/') {
        return None;
    }
    let value = fields.next().unwrap_or("").to_string();
    if fields.next().is_some() {
        // The C++ parser accepts extra fields, but Netscape records have at
        // most seven tab-separated fields.
        // Keep accepting them to preserve the permissive behavior.
    }

    let expiry_double: f64 = expiry_field.parse().ok()?;
    let mut expiry_time = expiry_double as i64;
    if expiry_time > i64::MAX {
        expiry_time = i64::MAX;
    } else if expiry_time < i64::MIN {
        expiry_time = i64::MIN;
    }
    if expiry_time == 0 {
        expiry_time = i64::MAX;
    }

    let mut cookie = Cookie::default();
    cookie.set_name(&name);
    cookie.set_value(&value);
    cookie.set_expiry_time(expiry_time);
    cookie.set_persistent(expiry_field.parse::<f64>().map(|v| v as i64 != 0).unwrap_or(false));
    cookie.set_domain(&domain);
    cookie.set_host_only(is_numeric_host(&domain) || include_field != "TRUE");
    cookie.set_path(&path);
    cookie.set_secure(secure_field == "TRUE");
    cookie.set_creation_time(creation_time);
    cookie.set_last_access_time(creation_time);
    Some(cookie)
}

