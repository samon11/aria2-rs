//! HTTP server for RPC, migrated from aria2 `HttpServer.h` / `HttpServer.cc`.
//!
//! This is a minimal implementation sufficient for the HTTP Basic Auth
//! test. The full RPC stack is not included.

use super::header::{HdKey, HttpHeader};
use super::header_processor::{HttpHeaderProcessor, ParserKind};
use crate::base64;

/// Mirrors aria2's `HttpServer` class (minimal surface).
#[derive(Debug)]
pub struct HttpServer {
    header_processor: HttpHeaderProcessor,
    last_request_header: Option<HttpHeader>,
    username: Option<Vec<u8>>,
    password: Option<Vec<u8>>,
}

impl HttpServer {
    /// Creates a new server that parses from the given raw bytes.
    /// In the real C++ code this takes a SocketCore; here we accept
    /// raw bytes for testability.
    pub fn new() -> Self {
        Self {
            header_processor: HttpHeaderProcessor::new(ParserKind::ServerParser),
            last_request_header: None,
            username: None,
            password: None,
        }
    }

    /// Feeds raw request bytes into the server and parses the header.
    /// Returns `true` when the header is complete.
    pub fn receive_request(&mut self, data: &[u8]) -> Result<bool, String> {
        let complete = self.header_processor.parse(data)?;
        if complete {
            self.last_request_header = Some(self.header_processor.get_result());
        }
        Ok(complete)
    }

    /// Convenience: feed a string request.
    pub fn receive_request_str(&mut self, data: &str) -> Result<bool, String> {
        self.receive_request(data.as_bytes())
    }

    /// Sets the username and password for HTTP Basic authentication.
    /// Mirrors C++ `HttpServer::setUsernamePassword`.
    pub fn set_username_password(&mut self, username: &str, password: &str) {
        if username.is_empty() {
            self.username = None;
        } else {
            self.username = Some(username.as_bytes().to_vec());
        }

        if password.is_empty() {
            self.password = None;
        } else {
            self.password = Some(password.as_bytes().to_vec());
        }
    }

    /// Authenticates the request using HTTP Basic authentication.
    /// Mirrors C++ `HttpServer::authenticate`.
    pub fn authenticate(&self) -> bool {
        // If no username is configured, always return true (no auth required)
        let username = match &self.username {
            Some(u) => u,
            None => return true,
        };

        let header = match &self.last_request_header {
            Some(h) => h,
            None => return false,
        };

        let auth_header = header.find(HdKey::Authorization as i32);
        if auth_header.is_empty() {
            return false;
        }

        // Parse "Basic <base64>"
        let mut parts = auth_header.splitn(2, ' ');
        let scheme = parts.next().unwrap_or("");
        let credentials = parts.next().unwrap_or("");

        if scheme != "Basic" {
            return false;
        }

        // Decode base64 credentials
        let decoded = match base64::decode(credentials) {
            Some(d) => d,
            None => return false,
        };

        // Split on first ':' (mirrors util::divide(userpass, ':', false):
        // when no colon is present, the whole string is the username and
        // the password is empty).
        let (req_username, req_password) =
            match decoded.iter().position(|&b| b == b':') {
                Some(p) => (&decoded[..p], &decoded[p + 1..]),
                None => (&decoded[..], &decoded[..0]),
            };

        // Compare username
        if req_username != username.as_slice() {
            return false;
        }

        // Compare password (if configured)
        if let Some(ref password) = self.password {
            if req_password != password.as_slice() {
                return false;
            }
        }

        true
    }

    /// Returns the method from the last parsed request.
    pub fn get_method(&self) -> &str {
        self.last_request_header
            .as_ref()
            .map(|h| h.get_method())
            .unwrap_or("")
    }

    /// Returns the request path from the last parsed request.
    pub fn get_request_path(&self) -> &str {
        self.last_request_header
            .as_ref()
            .map(|h| h.get_request_path())
            .unwrap_or("")
    }

    /// Returns the parsed request header.
    pub fn get_request_header(&self) -> Option<&HttpHeader> {
        self.last_request_header.as_ref()
    }
}