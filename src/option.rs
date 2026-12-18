//! Option module - handles download options/preferences.
//!
//! Migrated from aria2 C++ `Option` class (src/Option.h, src/Option.cc).
//! Supports a parent hierarchy: options can be looked up in a parent
//! `Options` instance when not defined locally.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Preference key constants.
pub const PREF_AUTO_FILE_RENAMING: &str = "auto-file-renaming";
pub const PREF_PIECE_LENGTH: &str = "piece-length";
pub const PREF_ENABLE_RPC: &str = "enable-rpc";
pub const PREF_DIR: &str = "dir";
pub const PREF_MAX_CONNECTION_PER_SERVER: &str = "max-connection-per-server";
pub const PREF_BT_TRACKER: &str = "bt-tracker";
pub const PREF_BT_EXCLUDE_TRACKER: &str = "bt-exclude-tracker";
pub const A2_V_TRUE: &str = "true";
pub const A2_V_FALSE: &str = "false";
pub const PREF_NO_NETRC: &str = "no-netrc";
pub const PREF_HTTP_AUTH_CHALLENGE: &str = "http-auth-challenge";
pub const PREF_HTTP_USER: &str = "http-user";
pub const PREF_HTTP_PASSWD: &str = "http-passwd";
pub const PREF_FTP_USER: &str = "ftp-user";
pub const PREF_FTP_PASSWD: &str = "ftp-passwd";
pub const PREF_TIMEOUT: &str = "timeout";
pub const PREF_DAEMON: &str = "daemon";
pub const PREF_OUT: &str = "out";
pub const PREF_LOG: &str = "log";
pub const PREF_HTTP_PROXY: &str = "http-proxy";
pub const PREF_OPTIMIZE_CONCURRENT_DOWNLOADS: &str = "optimize-concurrent-downloads";
pub const PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFA: &str = "optimize-concurrent-downloads-coeffA";
pub const PREF_OPTIMIZE_CONCURRENT_DOWNLOADS_COEFFB: &str = "optimize-concurrent-downloads-coeffB";

/// Represents a set of download options.
///
/// Supports an optional parent hierarchy. When a key is not found locally,
/// the parent is consulted. This mirrors the C++ `Option::parent_` mechanism.
#[derive(Clone)]
pub struct Options {
    prefs: HashMap<String, String>,
    parent: Option<Rc<RefCell<Options>>>,
}

impl Options {
    pub fn new() -> Self {
        Self {
            prefs: HashMap::new(),
            parent: None,
        }
    }

    /// Store a value for the given key in this option set.
    pub fn put(&mut self, key: &str, value: &str) {
        self.prefs.insert(key.to_string(), value.to_string());
    }

    /// Return the local value for the given key, or `None` if not defined locally.
    ///
    /// Note: this does **not** consult the parent. Use [`get_str`] for
    /// parent-aware lookup that returns an owned `String`.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.prefs.get(key).map(|s| s.as_str())
    }

    /// Return the value for the given key, consulting the parent hierarchy.
    /// Returns an empty `String` if the key is not defined anywhere.
    pub fn get_str(&self, key: &str) -> String {
        if let Some(value) = self.prefs.get(key) {
            value.clone()
        } else if let Some(parent) = &self.parent {
            parent.borrow().get_str(key)
        } else {
            String::new()
        }
    }

    /// Return `true` if the key is defined in this option set or any ancestor.
    pub fn defined(&self, key: &str) -> bool {
        if self.prefs.contains_key(key) {
            return true;
        }
        if let Some(parent) = &self.parent {
            return parent.borrow().defined(key);
        }
        false
    }

    /// Return `true` if the key is defined in this option set only
    /// (does not consult the parent).
    pub fn defined_local(&self, key: &str) -> bool {
        self.prefs.contains_key(key)
    }

    /// Return `true` if the key is not defined or its value is an empty string.
    ///
    /// Mirrors C++ `Option::blank`: if locally defined, returns whether the
    /// value is empty; otherwise delegates to the parent (or returns `true`
    /// if there is no parent).
    pub fn blank(&self, key: &str) -> bool {
        if let Some(value) = self.prefs.get(key) {
            value.is_empty()
        } else if let Some(parent) = &self.parent {
            parent.borrow().blank(key)
        } else {
            true
        }
    }

    /// Parse the value for the given key as an `i32`.
    /// Returns `0` if the key is not defined or the value is empty.
    pub fn get_as_int(&self, key: &str) -> i32 {
        let value = self.get_str(key);
        if value.is_empty() {
            0
        } else {
            value.parse().unwrap_or(0)
        }
    }

    /// Parse the value for the given key as an `i64`.
    /// Returns `0` if the key is not defined or the value is empty.
    pub fn get_as_llint(&self, key: &str) -> i64 {
        let value = self.get_str(key);
        if value.is_empty() {
            0
        } else {
            value.parse().unwrap_or(0)
        }
    }

    /// Parse the value for the given key as an `f64`.
    /// Returns `0.0` if the key is not defined or the value is empty.
    pub fn get_as_double(&self, key: &str) -> f64 {
        let value = self.get_str(key);
        if value.is_empty() {
            0.0
        } else {
            value.parse().unwrap_or(0.0)
        }
    }

    /// Return `true` if the value for the given key is `"true"`.
    pub fn get_as_bool(&self, key: &str) -> bool {
        self.get_str(key) == A2_V_TRUE
    }

    /// Return the value as `i64`, parsing it. Returns an error if the key
    /// is not defined or the value cannot be parsed.
    pub fn get_i64(&self, key: &str) -> Result<i64, String> {
        self.get_str(key)
            .parse()
            .map_err(|_| format!("Invalid value for {}", key))
    }

    /// Return the value as `bool` (legacy alias for [`get_as_bool`]).
    pub fn get_bool(&self, key: &str) -> bool {
        self.get_as_bool(key)
    }

    /// Remove the key from this option set only (does not modify the parent).
    pub fn remove_local(&mut self, key: &str) {
        self.prefs.remove(key);
    }

    /// Remove the key from this option set and all ancestors.
    pub fn remove(&mut self, key: &str) {
        self.prefs.remove(key);
        if let Some(parent) = &self.parent {
            parent.borrow_mut().remove(key);
        }
    }

    /// Remove all locally stored options.
    pub fn clear(&mut self) {
        self.prefs.clear();
    }

    /// Copy all locally defined options from `other` into this option set.
    /// The parent of this option set is left unmodified.
    pub fn merge(&mut self, other: &Options) {
        for (key, value) in &other.prefs {
            self.prefs.insert(key.clone(), value.clone());
        }
    }

    /// Set the parent option set for this option set.
    pub fn set_parent(&mut self, parent: Rc<RefCell<Options>>) {
        self.parent = Some(parent);
    }

    /// Return a clone of the parent `Rc`, if any.
    pub fn get_parent(&self) -> Option<Rc<RefCell<Options>>> {
        self.parent.clone()
    }

    /// Return `true` if no options are stored locally.
    pub fn empty_local(&self) -> bool {
        self.prefs.is_empty()
    }

    /// Return the number of locally stored options.
    pub fn len(&self) -> usize {
        self.prefs.len()
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}