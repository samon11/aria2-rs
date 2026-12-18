//! Migrated from aria2 `Request.h` / `Request.cc`.
//!
//! A `Request` represents a single download request for one URI. It tracks
//! the original URI, the currently-effective URI (which changes on
//! redirection), the parsed URI components, the referer and various
//! connection-related hints.
//!
//! The C++ class also carries a `PeerStat`, a wallclock `Timer` wake time
//! and connected-address info; the wake time is kept here as a plain
//! `i64` and the peer-stat integration is out of scope for this module.

use crate::uri::{self, UriStruct};

/// Removes the fragment (everything from the first `#`) from `uri`.
/// Mirrors the anonymous-namespace `removeFragment` in Request.cc.
fn remove_fragment(uri: &str) -> String {
    match uri.find('#') {
        Some(i) => uri[..i].to_string(),
        None => uri.to_string(),
    }
}

/// A download request for a single URI.
#[derive(Debug, Clone)]
pub struct Request {
    us: UriStruct,
    uri: String,
    current_uri: String,
    /// URI used as Referer header field.
    referer: String,
    method: String,
    connected_hostname: String,
    connected_addr: String,
    try_count: i32,
    redirect_count: i32,
    /// Whether the server supports persistent connections.
    supports_persistent_connection: bool,
    /// Enable keep-alive if possible.
    keep_alive_hint: bool,
    /// Enable pipelining if possible.
    pipelining_hint: bool,
    /// Maximum number of pipelined requests.
    max_pipelined_request: i32,
    removal_requested: bool,
    connected_port: u16,
    wake_time: i64,
}

impl Request {
    /// HTTP method used by default.
    pub const METHOD_GET: &'static str = "GET";
    /// HTTP method used for HEAD requests.
    pub const METHOD_HEAD: &'static str = "HEAD";
    /// Maximum number of redirects.
    pub const MAX_REDIRECT: i32 = 20;
    /// Default file name.
    pub const DEFAULT_FILE: &'static str = "index.html";

    /// Mirrors the C++ `Request::Request` constructor.
    pub fn new() -> Self {
        Self {
            us: UriStruct::new(),
            uri: String::new(),
            current_uri: String::new(),
            referer: String::new(),
            method: Self::METHOD_GET.to_string(),
            connected_hostname: String::new(),
            connected_addr: String::new(),
            try_count: 0,
            redirect_count: 0,
            supports_persistent_connection: true,
            keep_alive_hint: false,
            pipelining_hint: false,
            max_pipelined_request: 1,
            removal_requested: false,
            connected_port: 0,
            wake_time: 0,
        }
    }

    /// Sets `uri` to `uri` and parses the URI. Returns true if parsing
    /// succeeds, otherwise false. (C++ `setUri`.)
    pub fn set_uri(&mut self, uri: &str) -> bool {
        self.supports_persistent_connection = true;
        self.uri = uri.to_string();
        self.parse_uri(uri)
    }

    /// Parses the URI, redirecting to `uri`. The `uri` field is not altered
    /// by this method. Returns true if parsing succeeds, otherwise false.
    /// (C++ `redirectUri`.)
    pub fn redirect_uri(&mut self, uri: &str) -> bool {
        self.supports_persistent_connection = true;
        self.redirect_count += 1;
        if uri.is_empty() {
            return false;
        }
        let redirected_uri;
        if uri.starts_with("//") {
            // Network-path reference (according to RFC 3986, Section 4.2)
            // Just complement current protocol.
            redirected_uri = format!("{}:{}", self.us.protocol, uri);
        } else {
            let scheme_end = uri.find("://");
            let abs_uri = match scheme_end {
                None => false,
                Some(scheme_end) => {
                    // Check that scheme is acceptable one.
                    uri[..scheme_end]
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'-' || c == b'.')
                }
            };
            if abs_uri {
                redirected_uri = uri.to_string();
            } else {
                // rfc2616 requires absolute URI should be provided by Location
                // header field, but some servers don't obey this rule.
                // UPDATE: draft-ietf-httpbis-p2-semantics-18 now allows this.
                redirected_uri = uri::join_uri(&self.current_uri, uri);
            }
        }
        self.parse_uri(&redirected_uri)
    }

    /// Parses the original URI again. The `uri` field is not altered.
    /// Returns true if parsing succeeds, otherwise false. (C++ `resetUri`.)
    pub fn reset_uri(&mut self) -> bool {
        self.supports_persistent_connection = true;
        self.set_connected_addr_info("", "", 0);
        let uri = self.uri.clone();
        self.parse_uri(&uri)
    }

    /// Parses `src_uri`: strips the fragment into `current_uri` and parses
    /// it. On parse failure the previously parsed URI struct is kept.
    /// (C++ `parseUri`.)
    fn parse_uri(&mut self, src_uri: &str) -> bool {
        self.current_uri = remove_fragment(src_uri);
        let mut us = UriStruct::new();
        if uri::parse(&mut us, &self.current_uri) {
            std::mem::swap(&mut self.us, &mut us);
            true
        } else {
            false
        }
    }

    /// Sets the referer, stripping any fragment. (C++ `setReferer`.)
    pub fn set_referer(&mut self, uri: &str) {
        self.referer = remove_fragment(uri);
    }

    /// Resets the redirect count. (C++ `resetRedirectCount`.)
    pub fn reset_redirect_count(&mut self) {
        self.redirect_count = 0;
    }

    /// Sets the maximum number of pipelined requests.
    /// (C++ `setMaxPipelinedRequest`.)
    pub fn set_max_pipelined_request(&mut self, num: i32) {
        self.max_pipelined_request = num;
    }

    /// Returns the host and protocol of the original URI.
    /// (C++ `initPeerStat`; the peer-stat object itself is not migrated.)
    pub fn init_peer_stat(&self) -> (String, String) {
        use crate::uri_split::{uri_split, UriField};
        match uri_split(&self.uri) {
            Ok(res) => (
                res.field_str(UriField::Host, &self.uri).to_string(),
                res.field_str(UriField::Scheme, &self.uri).to_string(),
            ),
            Err(()) => (String::new(), String::new()),
        }
    }

    /// Returns the URI host. Same as `get_host`, but for IPv6 literal
    /// addresses, encloses them with square brackets. (C++ `getURIHost`.)
    pub fn get_uri_host(&self) -> String {
        if self.is_ipv6_literal_address() {
            format!("[{}]", self.get_host())
        } else {
            self.get_host().to_string()
        }
    }

    /// Sets the HTTP method. (C++ `setMethod`.)
    pub fn set_method(&mut self, method: &str) {
        self.method = method.to_string();
    }

    /// Sets the connected address info. (C++ `setConnectedAddrInfo`.)
    pub fn set_connected_addr_info(&mut self, hostname: &str, addr: &str, port: u16) {
        self.connected_hostname = hostname.to_string();
        self.connected_addr = addr.to_string();
        self.connected_port = port;
    }

    /// Sets the wake time. (C++ `setWakeTime`.)
    pub fn set_wake_time(&mut self, wake_time: i64) {
        self.wake_time = wake_time;
    }

    /// Resets the try count. (C++ `resetTryCount`.)
    pub fn reset_try_count(&mut self) {
        self.try_count = 0;
    }

    /// Increments the try count. (C++ `addTryCount`.)
    pub fn add_try_count(&mut self) {
        self.try_count += 1;
    }

    /// Returns the try count. (C++ `getTryCount`.)
    pub fn get_try_count(&self) -> i32 {
        self.try_count
    }

    /// Returns the redirect count. (C++ `getRedirectCount`.)
    pub fn get_redirect_count(&self) -> i32 {
        self.redirect_count
    }

    /// Returns the URI passed to `set_uri`. (C++ `getUri`.)
    pub fn get_uri(&self) -> &str {
        &self.uri
    }

    /// Returns the current (possibly redirected) URI without fragment.
    /// (C++ `getCurrentUri`.)
    pub fn get_current_uri(&self) -> &str {
        &self.current_uri
    }

    /// Returns the referer. (C++ `getReferer`.)
    pub fn get_referer(&self) -> &str {
        &self.referer
    }

    /// Returns the protocol scheme. (C++ `getProtocol`.)
    pub fn get_protocol(&self) -> &str {
        &self.us.protocol
    }

    /// Returns the host. (C++ `getHost`.)
    pub fn get_host(&self) -> &str {
        &self.us.host
    }

    /// Returns the port. (C++ `getPort`.)
    pub fn get_port(&self) -> u16 {
        self.us.port
    }

    /// Returns the directory part of the URI path. (C++ `getDir`.)
    pub fn get_dir(&self) -> &str {
        &self.us.dir
    }

    /// Returns the file name part of the URI path. (C++ `getFile`.)
    pub fn get_file(&self) -> &str {
        &self.us.file
    }

    /// Returns the query string (including the leading `?`), if any.
    /// (C++ `getQuery`.)
    pub fn get_query(&self) -> &str {
        &self.us.query
    }

    /// Returns true if the current URI is an IPv6 literal address.
    /// (C++ `isIPv6LiteralAddress`.)
    pub fn is_ipv6_literal_address(&self) -> bool {
        self.us.ipv6_literal_address
    }

    /// Returns the username. (C++ `getUsername`.)
    pub fn get_username(&self) -> &str {
        &self.us.username
    }

    /// Returns the password. (C++ `getPassword`.)
    pub fn get_password(&self) -> &str {
        &self.us.password
    }

    /// Returns true if the current URI has an embedded password.
    /// (C++ `hasPassword`.)
    pub fn has_password(&self) -> bool {
        self.us.has_password
    }

    /// Returns the HTTP method. (C++ `getMethod`.)
    pub fn get_method(&self) -> &str {
        &self.method
    }

    /// Returns the maximum number of pipelined requests.
    /// (C++ `getMaxPipelinedRequest`.)
    pub fn get_max_pipelined_request(&self) -> i32 {
        self.max_pipelined_request
    }

    /// Returns the connected hostname. (C++ `getConnectedHostname`.)
    pub fn get_connected_hostname(&self) -> &str {
        &self.connected_hostname
    }

    /// Returns the connected address. (C++ `getConnectedAddr`.)
    pub fn get_connected_addr(&self) -> &str {
        &self.connected_addr
    }

    /// Returns the connected port. (C++ `getConnectedPort`.)
    pub fn get_connected_port(&self) -> u16 {
        self.connected_port
    }

    /// Returns the wake time. (C++ `getWakeTime`.)
    pub fn get_wake_time(&self) -> i64 {
        self.wake_time
    }

    /// Marks the request for removal. (C++ `requestRemoval`.)
    pub fn request_removal(&mut self) {
        self.removal_requested = true;
    }

    /// Returns true if removal was requested. (C++ `removalRequested`.)
    pub fn removal_requested(&self) -> bool {
        self.removal_requested
    }

    /// Sets the persistent-connection flag. (C++ `supportsPersistentConnection(bool)`.)
    pub fn set_supports_persistent_connection(&mut self, f: bool) {
        self.supports_persistent_connection = f;
    }

    /// Returns whether the server supports persistent connections.
    /// (C++ `supportsPersistentConnection()`.)
    pub fn supports_persistent_connection(&self) -> bool {
        self.supports_persistent_connection
    }

    /// Returns true if keep-alive is enabled. (C++ `isKeepAliveEnabled`.)
    pub fn is_keep_alive_enabled(&self) -> bool {
        self.supports_persistent_connection && self.keep_alive_hint
    }

    /// Sets the keep-alive hint. (C++ `setKeepAliveHint`.)
    pub fn set_keep_alive_hint(&mut self, keep_alive_hint: bool) {
        self.keep_alive_hint = keep_alive_hint;
    }

    /// Returns true if pipelining is enabled. (C++ `isPipeliningEnabled`.)
    pub fn is_pipelining_enabled(&self) -> bool {
        self.supports_persistent_connection && self.pipelining_hint
    }

    /// Sets the pipelining hint. (C++ `setPipeliningHint`.)
    pub fn set_pipelining_hint(&mut self, pipelining_hint: bool) {
        self.pipelining_hint = pipelining_hint;
    }

    /// Returns the pipelining hint. (C++ `isPipeliningHint`.)
    pub fn is_pipelining_hint(&self) -> bool {
        self.pipelining_hint
    }
}

impl Default for Request {
    fn default() -> Self {
        Self::new()
    }
}