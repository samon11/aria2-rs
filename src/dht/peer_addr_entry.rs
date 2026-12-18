// Peer address entry - migrated from aria2 PeerAddrEntry.h/PeerAddrEntry.cc
// Stub implementation - tests will fail until real implementation is provided.
//
// NOTE: PeerAddrEntry is a general-purpose utility, but it is placed under
// the dht module for now because its only current consumers
// (DHTPeerAnnounceEntry) are migrated as part of the DHT module.

use crate::dht::timer::Timer;

/// A peer IP address/port pair with a "last updated" timestamp.
#[derive(Debug, Clone)]
pub struct PeerAddrEntry {
    ipaddr: String,
    port: u16,
    last_updated: Timer,
}

impl PeerAddrEntry {
    /// Creates a new entry whose last-updated timer starts now.
    pub fn new(ipaddr: &str, port: u16) -> Self {
        PeerAddrEntry {
            ipaddr: ipaddr.to_string(),
            port,
            last_updated: Timer::new(),
        }
    }

    /// Creates a new entry with an explicit last-updated timer.
    pub fn new_with_last_updated(ipaddr: &str, port: u16, last_updated: Timer) -> Self {
        PeerAddrEntry {
            ipaddr: ipaddr.to_string(),
            port,
            last_updated,
        }
    }

    /// Returns the peer IP address.
    pub fn get_ip_address(&self) -> &str {
        &self.ipaddr
    }

    /// Returns the peer port.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns the last-updated timer.
    pub fn get_last_updated(&self) -> &Timer {
        &self.last_updated
    }

    /// Updates the last-updated timer to the current time.
    pub fn notify_update(&mut self) {
        self.last_updated = Timer::new();
    }
}

impl PartialEq for PeerAddrEntry {
    fn eq(&self, other: &Self) -> bool {
        self.ipaddr == other.ipaddr && self.port == other.port
    }
}