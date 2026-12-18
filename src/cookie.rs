//! HTTP cookie handling, migrated from aria2 `Cookie.h` / `Cookie.cc`.

use crate::cookie_helper::{domain_match, path_match};

/// Represents an HTTP cookie.
#[derive(Debug, Clone)]
pub struct Cookie {
    name: String,
    value: String,
    path: String,
    domain: String,
    expiry_time: i64,
    persistent: bool,
    host_only: bool,
    secure: bool,
    http_only: bool,
    creation_time: i64,
    last_access_time: i64,
}

impl Default for Cookie {
    fn default() -> Self {
        Self {
            name: String::new(),
            value: String::new(),
            path: String::new(),
            domain: String::new(),
            expiry_time: 0,
            persistent: false,
            host_only: false,
            secure: false,
            http_only: false,
            creation_time: 0,
            last_access_time: 0,
        }
    }
}

impl Cookie {
    /// Creates a cookie, mirroring the C++ parameterized constructor.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        value: &str,
        expiry_time: i64,
        persistent: bool,
        domain: &str,
        host_only: bool,
        path: &str,
        secure: bool,
        http_only: bool,
        creation_time: i64,
    ) -> Self {
        Self {
            name: name.to_string(),
            value: value.to_string(),
            path: path.to_string(),
            domain: domain.to_string(),
            expiry_time,
            persistent,
            host_only,
            secure,
            http_only,
            creation_time,
            last_access_time: creation_time,
        }
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: &str) {
        self.value = value.to_string();
    }

    pub fn get_expiry_time(&self) -> i64 {
        self.expiry_time
    }

    pub fn set_expiry_time(&mut self, expiry_time: i64) {
        self.expiry_time = expiry_time;
    }

    pub fn get_persistent(&self) -> bool {
        self.persistent
    }

    pub fn set_persistent(&mut self, persistent: bool) {
        self.persistent = persistent;
    }

    pub fn get_domain(&self) -> &str {
        &self.domain
    }

    pub fn set_domain(&mut self, domain: &str) {
        self.domain = domain.to_string();
    }

    pub fn get_host_only(&self) -> bool {
        self.host_only
    }

    pub fn set_host_only(&mut self, host_only: bool) {
        self.host_only = host_only;
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    pub fn set_path(&mut self, path: &str) {
        self.path = path.to_string();
    }

    pub fn get_secure(&self) -> bool {
        self.secure
    }

    pub fn set_secure(&mut self, secure: bool) {
        self.secure = secure;
    }

    pub fn get_http_only(&self) -> bool {
        self.http_only
    }

    pub fn set_http_only(&mut self, http_only: bool) {
        self.http_only = http_only;
    }

    pub fn get_creation_time(&self) -> i64 {
        self.creation_time
    }

    pub fn set_creation_time(&mut self, creation_time: i64) {
        self.creation_time = creation_time;
    }

    pub fn get_last_access_time(&self) -> i64 {
        self.last_access_time
    }

    pub fn set_last_access_time(&mut self, last_access_time: i64) {
        self.last_access_time = last_access_time;
    }

    /// Returns the cookie in `name=value` form.
    pub fn to_string(&self) -> String {
        let mut s = self.name.clone();
        s.push('=');
        s.push_str(&self.value);
        s
    }

    /// Mirrors C++ `Cookie::match`.
    pub fn match_request(
        &self,
        request_host: &str,
        request_path: &str,
        date: i64,
        secure: bool,
    ) -> bool {
        if (self.secure && !secure) || self.is_expired(date) || !path_match(request_path, &self.path)
        {
            return false;
        }
        if self.host_only {
            request_host == self.domain
        } else {
            domain_match(request_host, &self.domain)
        }
    }

    /// Mirrors C++ `Cookie::isExpired`.
    pub fn is_expired(&self, base: i64) -> bool {
        self.persistent && base > self.expiry_time
    }

    /// Mirrors C++ `Cookie::toNsCookieFormat`.
    pub fn to_ns_cookie_format(&self) -> String {
        let mut s = String::new();
        if !self.host_only {
            s.push('.');
        }
        s.push_str(&self.domain);
        s.push('\t');
        s.push_str(if self.host_only { "FALSE" } else { "TRUE" });
        s.push('\t');
        s.push_str(&self.path);
        s.push('\t');
        s.push_str(if self.secure { "TRUE" } else { "FALSE" });
        s.push('\t');
        let expiry_text = if self.persistent {
            self.expiry_time.to_string()
        } else {
            "0".to_string()
        };
        s.push_str(&expiry_text);
        s.push('\t');
        s.push_str(&self.name);
        s.push('\t');
        s.push_str(&self.value);
        s
    }
}

/// C++ `Cookie::operator==` compares only domain, path and name.
impl PartialEq for Cookie {
    fn eq(&self, other: &Self) -> bool {
        self.domain == other.domain && self.path == other.path && self.name == other.name
    }
}

impl Eq for Cookie {}
