//! HTTP request construction, migrated from aria2 `HttpRequest.h` /
//! `HttpRequest.cc` and the request model of `Request.h` / `Request.cc`.

use super::header::Range;
use crate::auth_config::AuthConfig;
use crate::auth_config_factory::AuthConfigFactory;
use crate::base64;
use crate::cookie_storage::CookieStorage;
use crate::option::Options;
use crate::uri;
use std::time::{SystemTime, UNIX_EPOCH};

/// Mirrors aria2's `HttpRequest` class. Builds HTTP request strings.
#[derive(Default)]
pub struct HttpRequest {
    /// The download request (URI, method, etc.)
    pub request: Option<DownloadRequest>,
    pub file_entry: Option<FileEntryData>,
    pub segment: Option<SegmentData>,
    pub proxy_request: Option<DownloadRequest>,
    pub auth_config: Option<AuthConfig>,
    pub cookie_storage: Option<CookieStorage>,
    pub auth_config_factory: Option<AuthConfigFactory>,
    pub option: Option<Options>,
    pub end_offset_override: i64,
    pub headers: Vec<String>,
    pub user_agent: String,
    pub if_modified_since_header: String,
    pub content_encoding_enabled: bool,
    pub accept_metalink: bool,
    pub no_cache: bool,
    pub accept_gzip: bool,
    pub no_want_digest: bool,
}

/// Simplified file entry data for HTTP request construction.
#[derive(Debug, Clone, Default)]
pub struct FileEntryData {
    pub path: String,
    pub length: u64,
}

/// Simplified segment data for HTTP request construction.
#[derive(Debug, Clone, Default)]
pub struct SegmentData {
    pub position: i64,
    pub length: i64,
    pub written_length: i64,
}

/// Simplified download request for HTTP request construction. Mirrors the
/// parts of aria2's `Request` class that `HttpRequest` depends on.
#[derive(Debug, Clone, Default)]
pub struct DownloadRequest {
    /// The original URI (C++ `uri_`).
    pub uri: String,
    /// The current URI after any redirects, with the fragment removed
    /// (C++ `currentUri_`).
    pub current_uri: String,
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub dir: String,
    pub file: String,
    pub query: String,
    pub username: String,
    pub password: String,
    pub has_password: bool,
    pub ipv6_literal_address: bool,
    pub method: String,
    pub referer: String,
    pub supports_persistent_connection: bool,
    pub pipelining_enabled: bool,
    pub keep_alive_enabled: bool,
}

/// Removes the fragment (starting at '#') from `uri`. Mirrors the anonymous
/// namespace helper in `Request.cc`.
fn remove_fragment(uri: &str) -> &str {
    match uri.find('#') {
        Some(idx) => &uri[..idx],
        None => uri,
    }
}

impl DownloadRequest {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the URI and parses it into components. Mirrors C++
    /// `Request::setUri`.
    pub fn set_uri(&mut self, uri: &str) -> bool {
        self.supports_persistent_connection = true;
        self.uri = uri.to_string();
        self.parse_uri(uri)
    }

    /// Resets the URI to the original one. Mirrors C++ `Request::resetUri`.
    pub fn reset_uri(&mut self) -> bool {
        self.supports_persistent_connection = true;
        let uri = self.uri.clone();
        self.parse_uri(&uri)
    }

    /// Parses `src_uri` into the components. Mirrors C++
    /// `Request::parseUri`: `current_uri` is always updated (fragment
    /// stripped), but the parsed components are only replaced on success.
    fn parse_uri(&mut self, src_uri: &str) -> bool {
        self.current_uri = remove_fragment(src_uri).to_string();
        let mut us = uri::UriStruct::new();
        if uri::parse(&mut us, &self.current_uri) {
            self.protocol = us.protocol;
            self.host = us.host;
            self.port = us.port;
            self.dir = us.dir;
            self.file = us.file;
            self.query = us.query;
            self.username = us.username;
            self.password = us.password;
            self.has_password = us.has_password;
            self.ipv6_literal_address = us.ipv6_literal_address;
            true
        } else {
            false
        }
    }

    /// Handles a redirect by updating the URI. Mirrors C++
    /// `Request::redirectUri`.
    pub fn redirect_uri(&mut self, uri: &str) -> bool {
        self.supports_persistent_connection = true;
        if uri.is_empty() {
            return false;
        }
        let redirected_uri;
        if uri.starts_with("//") {
            // Network-path reference (according to RFC 3986, Section 4.2)
            // Just complement current protocol.
            redirected_uri = format!("{}:{}", self.protocol, uri);
        } else {
            let abs_uri = match uri.find("://") {
                None => false,
                Some(scheme_end) => {
                    // Check that scheme is acceptable one.
                    uri[..scheme_end]
                        .bytes()
                        .all(|c| c.is_ascii_alphabetic() || c.is_ascii_digit() || c == b'+' || c == b'-' || c == b'.')
                }
            };
            if abs_uri {
                redirected_uri = uri.to_string();
            } else {
                // rfc2616 requires absolute URI should be provided by Location
                // header field, but some servers don't obey this rule.
                redirected_uri = uri::join_uri(&self.current_uri, uri);
            }
        }
        self.parse_uri(&redirected_uri)
    }

    /// Sets the HTTP method.
    pub fn set_method(&mut self, method: &str) {
        self.method = method.to_string();
    }

    /// Returns the HTTP method (default: GET).
    pub fn get_method(&self) -> &str {
        if self.method.is_empty() {
            "GET"
        } else {
            &self.method
        }
    }

    /// Returns the current URI.
    pub fn get_current_uri(&self) -> &str {
        &self.current_uri
    }

    /// Returns the protocol.
    pub fn get_protocol(&self) -> &str {
        &self.protocol
    }

    /// Returns the host.
    pub fn get_host(&self) -> &str {
        &self.host
    }

    /// Returns the port.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns the directory path.
    pub fn get_dir(&self) -> &str {
        &self.dir
    }

    /// Returns the file name.
    pub fn get_file(&self) -> &str {
        &self.file
    }

    /// Returns the query string (including '?').
    pub fn get_query(&self) -> &str {
        &self.query
    }

    /// Returns the username.
    pub fn get_username(&self) -> &str {
        &self.username
    }

    /// Returns the password.
    pub fn get_password(&self) -> &str {
        &self.password
    }

    /// Returns the referer.
    pub fn get_referer(&self) -> &str {
        &self.referer
    }

    /// Sets the referer, stripping the fragment (C++ `Request::setReferer`).
    pub fn set_referer(&mut self, referer: &str) {
        self.referer = remove_fragment(referer).to_string();
    }

    /// Returns the URI host for the Host header.
    /// For IPv6 literals, wraps in brackets. Mirrors C++
    /// `Request::getURIHost`.
    pub fn get_uri_host(&self) -> String {
        if self.ipv6_literal_address {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        }
    }

    /// Returns `true` if persistent connections are supported.
    pub fn supports_persistent_connection(&self) -> bool {
        self.supports_persistent_connection
    }

    /// Enables/disables persistent connection support.
    pub fn set_supports_persistent_connection(&mut self, enabled: bool) {
        self.supports_persistent_connection = enabled;
    }

    /// Returns `true` if pipelining is enabled. Mirrors C++
    /// `Request::isPipeliningEnabled` (hint AND persistent support).
    pub fn is_pipelining_enabled(&self) -> bool {
        self.supports_persistent_connection && self.pipelining_enabled
    }

    /// Enables/disables pipelining.
    pub fn set_pipelining_hint(&mut self, enabled: bool) {
        self.pipelining_enabled = enabled;
    }

    /// Returns `true` if keep-alive is enabled. Mirrors C++
    /// `Request::isKeepAliveEnabled` (hint AND persistent support).
    pub fn is_keep_alive_enabled(&self) -> bool {
        self.supports_persistent_connection && self.keep_alive_enabled
    }

    /// Enables/disables keep-alive.
    pub fn set_keep_alive_hint(&mut self, enabled: bool) {
        self.keep_alive_enabled = enabled;
    }
}

impl HttpRequest {
    pub fn new() -> Self {
        Self {
            user_agent: "aria2".to_string(),
            content_encoding_enabled: true,
            no_cache: true,
            ..Default::default()
        }
    }

    /// Returns the start byte for the range request. Mirrors C++
    /// `HttpRequest::getStartByte`.
    pub fn get_start_byte(&self) -> i64 {
        match &self.segment {
            Some(seg) => seg.position + seg.written_length,
            None => 0,
        }
    }

    /// Returns the end byte for the range request. Mirrors C++
    /// `HttpRequest::getEndByte`.
    pub fn get_end_byte(&self) -> i64 {
        let (seg, req) = match (&self.segment, &self.request) {
            (Some(seg), Some(req)) => (seg, req),
            _ => return 0,
        };
        if req.is_pipelining_enabled() {
            let end_byte = seg.position + seg.length - 1;
            match &self.file_entry {
                Some(fe) => std::cmp::min(end_byte, fe.length as i64 - 1),
                None => end_byte,
            }
        } else if self.end_offset_override > 0 {
            self.end_offset_override - 1
        } else {
            0
        }
    }

    /// Returns the entity length.
    pub fn get_entity_length(&self) -> i64 {
        self.file_entry.as_ref().map(|fe| fe.length as i64).unwrap_or(0)
    }

    /// Returns the range for this request. Mirrors C++
    /// `HttpRequest::getRange`.
    pub fn get_range(&self) -> Range {
        // content-length is always 0
        match &self.segment {
            Some(_) => Range::new(
                self.get_start_byte(),
                self.get_end_byte(),
                self.get_entity_length(),
            ),
            None => Range::default(),
        }
    }

    /// Checks if the response range satisfies the request range. Mirrors
    /// C++ `HttpRequest::isRangeSatisfied`.
    pub fn is_range_satisfied(&self, range: &Range) -> bool {
        if self.segment.is_none() {
            return true;
        }
        self.get_start_byte() == range.start_byte
            && (self.get_end_byte() == 0 || self.get_end_byte() == range.end_byte)
            && (self.get_entity_length() == 0 || self.get_entity_length() == range.entity_length)
    }

    /// Returns `true` if this is a conditional request. Mirrors C++
    /// `HttpRequest::conditionalRequest`.
    pub fn conditional_request(&self) -> bool {
        if !self.if_modified_since_header.is_empty() {
            return true;
        }
        for h in &self.headers {
            let lower = h.to_ascii_lowercase();
            if lower.starts_with("if-modified-since") || lower.starts_with("if-none-match") {
                return true;
            }
        }
        false
    }

    /// Creates the HTTP request string. Mirrors C++
    /// `HttpRequest::createRequest`.
    pub fn create_request(&mut self) -> String {
        let req = match &self.request {
            Some(r) => r.clone(),
            None => return String::new(),
        };

        // authConfig_ = authConfigFactory_->createAuthConfig(request_, option_);
        if let (Some(factory), Some(option)) =
            (self.auth_config_factory.as_mut(), self.option.as_ref())
        {
            let mut factory_req = crate::auth_config_factory::Request::new();
            factory_req.set_uri(&req.current_uri);
            self.auth_config = factory.create_auth_config(&factory_req, option);
        }

        let mut request_line = String::new();
        request_line.push_str(req.get_method());
        request_line.push(' ');
        if self.proxy_request.is_some() {
            if req.get_protocol() == "ftp" && req.get_username().is_empty() && self.auth_config.is_some() {
                // Insert user into URI, like ftp://USER@host/
                let uri = req.get_current_uri();
                debug_assert!(uri.len() >= 6);
                if uri.len() >= 6 {
                    let user = uri::percent_encode(
                        self.auth_config.as_ref().unwrap().get_user(),
                    );
                    request_line.push_str(&uri[..6]);
                    request_line.push_str(&user);
                    request_line.push('@');
                    request_line.push_str(&uri[6..]);
                } else {
                    request_line.push_str(uri);
                }
            } else {
                request_line.push_str(req.get_current_uri());
            }
        } else {
            request_line.push_str(req.get_dir());
            request_line.push_str(req.get_file());
            request_line.push_str(req.get_query());
        }
        request_line.push_str(" HTTP/1.1\r\n");

        let mut builtin_headers: Vec<(String, String)> = Vec::new();
        builtin_headers.push(("User-Agent:".to_string(), self.user_agent.clone()));

        let mut accept_types = "*/*".to_string();
        if self.accept_metalink {
            // The mime types of Metalink are used for "transparent metalink".
            accept_types.push_str(",application/metalink4+xml,application/metalink+xml");
        }
        builtin_headers.push(("Accept:".to_string(), accept_types));

        if self.content_encoding_enabled && self.accept_gzip {
            builtin_headers.push(("Accept-Encoding:".to_string(), "deflate, gzip".to_string()));
        }

        let host_text = get_host_text(&req.get_uri_host(), req.get_port());
        builtin_headers.push(("Host:".to_string(), host_text));

        if self.no_cache {
            builtin_headers.push(("Pragma:".to_string(), "no-cache".to_string()));
            builtin_headers.push(("Cache-Control:".to_string(), "no-cache".to_string()));
        }

        if !req.is_keep_alive_enabled() && !req.is_pipelining_enabled() {
            builtin_headers.push(("Connection:".to_string(), "close".to_string()));
        }

        if let Some(ref seg) = self.segment {
            if seg.length > 0
                && (req.is_pipelining_enabled() || self.get_start_byte() > 0 || self.get_end_byte() > 0)
            {
                let mut range_header = format!("bytes={}", self.get_start_byte());
                range_header.push('-');
                if req.is_pipelining_enabled() || self.get_end_byte() > 0 {
                    // FTP via http proxy does not support endbytes, but in
                    // that case, pipelining is false and endByte is 0.
                    range_header.push_str(&self.get_end_byte().to_string());
                }
                builtin_headers.push(("Range:".to_string(), range_header));
            }
        }

        if self.proxy_request.is_some()
            && (req.is_keep_alive_enabled() || req.is_pipelining_enabled())
        {
            builtin_headers.push(("Connection:".to_string(), "Keep-Alive".to_string()));
        }

        if let Some(ref proxy_req) = self.proxy_request {
            if !proxy_req.get_username().is_empty() {
                builtin_headers.push(self.get_proxy_auth_string());
            }
        }

        if let Some(ref auth_config) = self.auth_config {
            let auth_text = auth_config.get_auth_text();
            let val = format!("Basic {}", base64::encode(auth_text.as_bytes()));
            builtin_headers.push(("Authorization:".to_string(), val));
        }

        if !req.get_referer().is_empty() {
            builtin_headers.push(("Referer:".to_string(), req.get_referer().to_string()));
        }

        if let Some(ref mut cookie_storage) = self.cookie_storage {
            let path = format!("{}{}", req.get_dir(), req.get_file());
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let cookies = cookie_storage.criteria_find(
                req.get_host(),
                &path,
                now,
                req.get_protocol() == "https",
            );
            let mut cookies_value = String::new();
            for c in cookies {
                cookies_value.push_str(&c.to_string());
                cookies_value.push(';');
            }
            if !cookies_value.is_empty() {
                builtin_headers.push(("Cookie:".to_string(), cookies_value));
            }
        }

        if !self.if_modified_since_header.is_empty() {
            builtin_headers.push((
                "If-Modified-Since:".to_string(),
                self.if_modified_since_header.clone(),
            ));
        }

        if !self.no_want_digest {
            // Send Want-Digest header field with only limited hash algorithms:
            // SHA-512, SHA-256, and SHA-1.
            let mut want_digest = String::new();
            if crate::message_digest::MessageDigest::supports("sha-512") {
                want_digest.push_str("SHA-512;q=1, ");
            }
            if crate::message_digest::MessageDigest::supports("sha-256") {
                want_digest.push_str("SHA-256;q=1, ");
            }
            if crate::message_digest::MessageDigest::supports("sha-1") {
                want_digest.push_str("SHA;q=0.1, ");
            }
            if !want_digest.is_empty() {
                want_digest.truncate(want_digest.len() - 2);
                builtin_headers.push(("Want-Digest:".to_string(), want_digest));
            }
        }

        // Append builtin headers, skipping those already present in the
        // user-provided headers (case-insensitive prefix match).
        for (name, value) in &builtin_headers {
            let already_present = self.headers.iter().any(|h| {
                h.to_ascii_lowercase().starts_with(&name.to_ascii_lowercase())
            });
            if !already_present {
                request_line.push_str(name);
                request_line.push(' ');
                request_line.push_str(value);
                request_line.push_str("\r\n");
            }
        }

        // Append additional headers given by user.
        for hd in &self.headers {
            request_line.push_str(hd);
            request_line.push_str("\r\n");
        }

        request_line.push_str("\r\n");
        request_line
    }

    /// Creates an HTTP CONNECT proxy request. Mirrors C++
    /// `HttpRequest::createProxyRequest`.
    pub fn create_proxy_request(&self) -> String {
        let req = match &self.request {
            Some(r) => r,
            None => return String::new(),
        };

        let host_port = format!("{}:{}", req.get_uri_host(), req.get_port());
        let mut request_line = format!(
            "CONNECT {} HTTP/1.1\r\nUser-Agent: {}\r\nHost: {}\r\n",
            host_port, self.user_agent, host_port
        );

        if let Some(ref proxy_req) = self.proxy_request {
            if !proxy_req.get_username().is_empty() {
                let (name, value) = self.get_proxy_auth_string();
                request_line.push_str(&name);
                request_line.push(' ');
                request_line.push_str(&value);
                request_line.push_str("\r\n");
            }
        }

        request_line.push_str("\r\n");
        request_line
    }

    fn get_proxy_auth_string(&self) -> (String, String) {
        let proxy_req = self.proxy_request.as_ref().unwrap();
        let auth_text = format!("{}:{}", proxy_req.get_username(), proxy_req.get_password());
        let val = format!("Basic {}", base64::encode(auth_text.as_bytes()));
        ("Proxy-Authorization:".to_string(), val)
    }

    // --- Setters ---

    pub fn set_request(&mut self, request: DownloadRequest) {
        self.request = Some(request);
    }

    pub fn set_file_entry(&mut self, file_entry: FileEntryData) {
        self.file_entry = Some(file_entry);
    }

    pub fn set_segment(&mut self, segment: SegmentData) {
        self.segment = Some(segment);
    }

    pub fn set_proxy_request(&mut self, proxy_request: DownloadRequest) {
        self.proxy_request = Some(proxy_request);
    }

    pub fn set_user_agent(&mut self, user_agent: &str) {
        self.user_agent = user_agent.to_string();
    }

    pub fn set_end_offset_override(&mut self, offset: i64) {
        self.end_offset_override = offset;
    }

    pub fn set_if_modified_since_header(&mut self, value: &str) {
        self.if_modified_since_header = value.to_string();
    }

    pub fn set_no_want_digest(&mut self, no_want_digest: bool) {
        self.no_want_digest = no_want_digest;
    }

    pub fn set_accept_metalink(&mut self, accept_metalink: bool) {
        self.accept_metalink = accept_metalink;
    }

    pub fn enable_content_encoding(&mut self) {
        self.content_encoding_enabled = true;
    }

    pub fn disable_content_encoding(&mut self) {
        self.content_encoding_enabled = false;
    }

    pub fn enable_accept_gzip(&mut self) {
        self.accept_gzip = true;
    }

    pub fn add_header(&mut self, headers: &str) {
        for line in headers.split('\n') {
            let trimmed = line.trim_matches(|c: char| c == '\r' || c == '\n' || c == '\t' || c == ' ');
            if !trimmed.is_empty() {
                self.headers.push(trimmed.to_string());
            }
        }
    }

    pub fn clear_header(&mut self) {
        self.headers.clear();
    }

    pub fn set_cookie_storage(&mut self, cookie_storage: CookieStorage) {
        self.cookie_storage = Some(cookie_storage);
    }

    pub fn set_auth_config_factory(&mut self, factory: AuthConfigFactory) {
        self.auth_config_factory = Some(factory);
    }

    pub fn set_option(&mut self, option: Options) {
        self.option = Some(option);
    }

    pub fn is_proxy_request_set(&self) -> bool {
        self.proxy_request.is_some()
    }

    pub fn authentication_used(&self) -> bool {
        self.auth_config.is_some()
    }

    // --- Delegation methods to DownloadRequest ---

    /// Returns the file name from the request.
    pub fn get_file(&self) -> &str {
        self.request.as_ref().map(|r| r.get_file()).unwrap_or("")
    }

    /// Returns the host from the request.
    pub fn get_host(&self) -> &str {
        self.request.as_ref().map(|r| r.get_host()).unwrap_or("")
    }

    /// Returns the directory from the request.
    pub fn get_dir(&self) -> &str {
        self.request.as_ref().map(|r| r.get_dir()).unwrap_or("")
    }

    /// Returns the query from the request.
    pub fn get_query(&self) -> &str {
        self.request.as_ref().map(|r| r.get_query()).unwrap_or("")
    }

    /// Returns the protocol from the request.
    pub fn get_protocol(&self) -> &str {
        self.request.as_ref().map(|r| r.get_protocol()).unwrap_or("")
    }
}

fn get_host_text(host: &str, port: u16) -> String {
    let mut host_text = host.to_string();
    if !(port == 80 || port == 443) {
        host_text.push(':');
        host_text.push_str(&port.to_string());
    }
    host_text
}