//! HTTP header and Range types, migrated from aria2 `HttpHeader.h` / `HttpHeader.cc`
//! and `Range.h` / `Range.cc`.

use std::collections::BTreeMap;

/// A byte range, mirroring aria2's `Range` struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    pub start_byte: i64,
    pub end_byte: i64,
    pub entity_length: i64,
}

impl Range {
    pub fn new(start_byte: i64, end_byte: i64, entity_length: i64) -> Self {
        Self {
            start_byte,
            end_byte,
            entity_length,
        }
    }

    /// Returns the content length implied by this range.
    pub fn get_content_length(&self) -> i64 {
        if self.entity_length == 0 {
            0
        } else {
            self.end_byte - self.start_byte + 1
        }
    }
}

/// The interesting header field identifiers, mirroring aria2's
/// `HttpHeader::InterestingHeader` enum. The integer values are stable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum HdKey {
    AcceptEncoding = 0,
    AccessControlRequestHeaders = 1,
    AccessControlRequestMethod = 2,
    Authorization = 3,
    Connection = 4,
    ContentDisposition = 5,
    ContentEncoding = 6,
    ContentLength = 7,
    ContentRange = 8,
    ContentType = 9,
    Digest = 10,
    Infohash = 11,
    LastModified = 12,
    Link = 13,
    Location = 14,
    Origin = 15,
    Port = 16,
    RetryAfter = 17,
    SecWebSocketKey = 18,
    SecWebSocketVersion = 19,
    SetCookie = 20,
    TransferEncoding = 21,
    Upgrade = 22,
}

impl HdKey {
    pub const MAX: i32 = 23; // MAX_INTERESTING_HEADER

    /// All interesting header names, in alphabetical order (sorted for
    /// binary search in `id_interesting_header`).
    const NAMES: &'static [&'static str] = &[
        "accept-encoding",
        "access-control-request-headers",
        "access-control-request-method",
        "authorization",
        "connection",
        "content-disposition",
        "content-encoding",
        "content-length",
        "content-range",
        "content-type",
        "digest",
        "infohash",
        "last-modified",
        "link",
        "location",
        "origin",
        "port",
        "retry-after",
        "sec-websocket-key",
        "sec-websocket-version",
        "set-cookie",
        "transfer-encoding",
        "upgrade",
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "accept-encoding" => Some(Self::AcceptEncoding),
            "access-control-request-headers" => Some(Self::AccessControlRequestHeaders),
            "access-control-request-method" => Some(Self::AccessControlRequestMethod),
            "authorization" => Some(Self::Authorization),
            "connection" => Some(Self::Connection),
            "content-disposition" => Some(Self::ContentDisposition),
            "content-encoding" => Some(Self::ContentEncoding),
            "content-length" => Some(Self::ContentLength),
            "content-range" => Some(Self::ContentRange),
            "content-type" => Some(Self::ContentType),
            "digest" => Some(Self::Digest),
            "infohash" => Some(Self::Infohash),
            "last-modified" => Some(Self::LastModified),
            "link" => Some(Self::Link),
            "location" => Some(Self::Location),
            "origin" => Some(Self::Origin),
            "port" => Some(Self::Port),
            "retry-after" => Some(Self::RetryAfter),
            "sec-websocket-key" => Some(Self::SecWebSocketKey),
            "sec-websocket-version" => Some(Self::SecWebSocketVersion),
            "set-cookie" => Some(Self::SetCookie),
            "transfer-encoding" => Some(Self::TransferEncoding),
            "upgrade" => Some(Self::Upgrade),
            _ => None,
        }
    }
}

/// Returns the interesting-header id for `hd_name`, or `HdKey::MAX` if not
/// interesting. Mirrors C++ `idInterestingHeader`.
pub fn id_interesting_header(hd_name: &str) -> i32 {
    let lower = hd_name.to_ascii_lowercase();
    // Binary search in sorted array
    let mut lo = 0isize;
    let mut hi = HdKey::NAMES.len() as isize - 1;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        let name: &str = HdKey::NAMES[mid as usize];
        match lower.as_str().cmp(name) {
            std::cmp::Ordering::Less => hi = mid - 1,
            std::cmp::Ordering::Greater => lo = mid + 1,
            std::cmp::Ordering::Equal => return mid as i32,
        }
    }
    HdKey::MAX
}

/// HTTP header, mirroring aria2's `HttpHeader` class.
#[derive(Debug, Clone)]
pub struct HttpHeader {
    table: BTreeMap<i32, Vec<String>>,
    status_code: i32,
    reason_phrase: String,
    version: String,
    method: String,
    request_path: String,
}

impl Default for HttpHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpHeader {
    pub fn new() -> Self {
        Self {
            table: BTreeMap::new(),
            status_code: 0,
            reason_phrase: String::new(),
            version: String::new(),
            method: String::new(),
            request_path: String::new(),
        }
    }

    /// Stores `value` for the given header key. Multiple values per key
    /// are supported (mirrors C++ `std::multimap`).
    pub fn put(&mut self, hd_key: i32, value: &str) {
        self.table
            .entry(hd_key)
            .or_default()
            .push(value.to_string());
    }

    /// Returns `true` if any value is stored for `hd_key`.
    pub fn defined(&self, hd_key: i32) -> bool {
        self.table.contains_key(&hd_key)
    }

    /// Returns the first value for `hd_key`, or an empty string.
    pub fn find(&self, hd_key: i32) -> &str {
        self.table
            .get(&hd_key)
            .and_then(|v| v.first())
            .map(|s| s.as_str())
            .unwrap_or("")
    }

    /// Returns all values for `hd_key`.
    pub fn find_all(&self, hd_key: i32) -> Vec<String> {
        self.table
            .get(&hd_key)
            .map(|v| v.clone())
            .unwrap_or_default()
    }

    /// Returns a reference to the values for `hd_key`, or an empty slice.
    pub fn equal_range(&self, hd_key: i32) -> &[String] {
        self.table
            .get(&hd_key)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Removes all values for `hd_key`.
    pub fn remove(&mut self, hd_key: i32) {
        self.table.remove(&hd_key);
    }

    /// Clears all header fields. Status code, version, method, and
    /// request path are unchanged.
    pub fn clear_field(&mut self) {
        self.table.clear();
    }

    /// Parses the Content-Range (or Content-Length) header and returns a
    /// [`Range`]. Mirrors C++ `HttpHeader::getRange`.
    pub fn get_range(&self) -> Result<Range, String> {
        let range_str = self.find(HdKey::ContentRange as i32);
        if range_str.is_empty() {
            let clen_str = self.find(HdKey::ContentLength as i32);
            if clen_str.is_empty() {
                return Ok(Range::default());
            }
            let content_length: i64 = clen_str
                .parse()
                .map_err(|_| "Content-Length must be positive integer".to_string())?;
            if content_length < 0 {
                return Err("Content-Length must be positive integer".to_string());
            }
            if content_length == 0 {
                return Ok(Range::default());
            }
            return Ok(Range::new(0, content_length - 1, content_length));
        }

        // Parse Content-Range: "bytes start-end/entityLength"
        // Also handle non-compliant: "bytes=start-end/entityLength"
        // and "start-end/entityLength" (no bytes-unit specifier)
        let bytes = range_str.as_bytes();

        // Find the first space
        let mut space_pos = None;
        for (i, &b) in bytes.iter().enumerate() {
            if b == b' ' {
                space_pos = Some(i);
                break;
            }
        }

        let byte_range_start;
        if let Some(sp) = space_pos {
            // Skip whitespace/tabs after space
            let mut j = sp + 1;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            byte_range_start = j;
        } else {
            // No space found - check for '=' (bytes=0-1023/1024)
            if let Some(eq) = bytes.iter().position(|&b| b == b'=') {
                byte_range_start = eq + 1;
            } else {
                // Assume bytes-unit specifier omitted
                byte_range_start = 0;
            }
        }

        let range_part = &range_str[byte_range_start..];

        // Find '/'
        let slash_pos = range_part.find('/');
        let (range_spec, instance_len) = match slash_pos {
            Some(sp) => (&range_part[..sp], &range_part[sp + 1..]),
            None => return Ok(Range::default()),
        };

        // Check for '*' in range_spec or instance_len
        if range_spec.is_empty()
            || instance_len.is_empty()
            || (range_spec.len() == 1 && range_spec.as_bytes()[0] == b'*')
            || (instance_len.len() == 1 && instance_len.as_bytes()[0] == b'*')
        {
            return Ok(Range::default());
        }

        // Find '-' in range_spec
        let minus_pos = range_spec.find('-');
        let minus_pos = match minus_pos {
            Some(p) => p,
            None => return Ok(Range::default()),
        };

        let start_str = &range_spec[..minus_pos];
        let end_str = &range_spec[minus_pos + 1..];

        let start_byte: i64 = start_str
            .parse()
            .map_err(|_| "byte-range-spec must be positive".to_string())?;
        let end_byte: i64 = end_str
            .parse()
            .map_err(|_| "byte-range-spec must be positive".to_string())?;
        let entity_length: i64 = instance_len
            .parse()
            .map_err(|_| "byte-range-spec must be positive".to_string())?;

        if start_byte < 0 || end_byte < 0 || entity_length < 0 {
            return Err("byte-range-spec must be positive".to_string());
        }

        Ok(Range::new(start_byte, end_byte, entity_length))
    }

    /// Returns `true` if the header field `hd_key` contains `value`
    /// (comma-delimited, case-insensitive). Mirrors C++
    /// `HttpHeader::fieldContains`.
    pub fn field_contains(&self, hd_key: i32, value: &str) -> bool {
        for hdr_val in self.equal_range(hd_key) {
            for part in hdr_val.split(',') {
                let trimmed = part.trim();
                if trimmed.eq_ignore_ascii_case(value) {
                    return true;
                }
            }
        }
        false
    }

    /// Returns `true` if the headers indicate the remote endpoint keeps
    /// the connection open. Mirrors C++ `HttpHeader::isKeepAlive`.
    pub fn is_keep_alive(&self) -> bool {
        let connection = self.find(HdKey::Connection as i32);
        !connection.eq_ignore_ascii_case("close")
            && (self.version == "HTTP/1.1" || connection.eq_ignore_ascii_case("keep-alive"))
    }

    // --- Accessors ---

    pub fn get_status_code(&self) -> i32 {
        self.status_code
    }

    pub fn set_status_code(&mut self, code: i32) {
        self.status_code = code;
    }

    pub fn get_reason_phrase(&self) -> &str {
        &self.reason_phrase
    }

    pub fn set_reason_phrase(&mut self, reason_phrase: &str) {
        self.reason_phrase = reason_phrase.to_string();
    }

    pub fn get_version(&self) -> &str {
        &self.version
    }

    pub fn set_version(&mut self, version: &str) {
        self.version = version.to_string();
    }

    pub fn get_method(&self) -> &str {
        &self.method
    }

    pub fn set_method(&mut self, method: &str) {
        self.method = method.to_string();
    }

    pub fn get_request_path(&self) -> &str {
        &self.request_path
    }

    pub fn set_request_path(&mut self, request_path: &str) {
        self.request_path = request_path.to_string();
    }
}