//! Migrated from aria2 `AsyncNameResolver.h`.
//!
//! Asynchronous DNS name resolver using c-ares.
//!
//! NOTE: The C++ test file (AsyncNameResolverTest.cc) contains an empty test
//! suite with no test methods.

use std::net::ToSocketAddrs;

/// Status of an asynchronous name resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ready,
    Querying,
    Success,
    Error,
}

/// Asynchronous DNS name resolver.
pub struct AsyncNameResolver {
    status: Status,
    family: i32,
    resolved_addresses: Vec<String>,
    error: String,
    hostname: String,
}

impl AsyncNameResolver {
    /// Creates a new resolver for the given address family.
    pub fn new(_family: i32, _servers: &str) -> Self {
        Self {
            status: Status::Ready,
            family: _family,
            resolved_addresses: Vec::new(),
            error: String::new(),
            hostname: String::new(),
        }
    }

    /// Starts resolving the given hostname.
    ///
    /// The C++ original hands the query to c-ares and completes
    /// asynchronously; this port performs a blocking `ToSocketAddrs`
    /// lookup and records the outcome in the status fields. No test
    /// exercises this path (the C++ suite has no test methods).
    pub fn resolve(&mut self, name: &str) {
        self.hostname = name.to_string();
        self.resolved_addresses.clear();
        self.error.clear();
        match (name, 0u16).to_socket_addrs() {
            Ok(addrs) => {
                let mut seen = std::collections::HashSet::new();
                for addr in addrs {
                    let ip = addr.ip().to_string();
                    if seen.insert(ip.clone()) {
                        self.resolved_addresses.push(ip);
                    }
                }
                self.status = Status::Success;
            }
            Err(e) => {
                self.error = e.to_string();
                self.status = Status::Error;
            }
        }
    }

    /// Returns the resolved addresses.
    pub fn get_resolved_addresses(&self) -> &[String] {
        &self.resolved_addresses
    }

    /// Returns the error message, if any.
    pub fn get_error(&self) -> &str {
        &self.error
    }

    /// Returns the current status.
    pub fn get_status(&self) -> Status {
        self.status
    }

    /// Returns the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }

    /// Returns the hostname being resolved.
    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }
}