// DHT Message Tracker Entry - migrated from aria2 DHTMessageTrackerEntry.h/.cc

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::dht::message_callback::DHTMessageCallback;
use crate::dht::node::DHTNode;

/// Tracks a single DHT message in flight.
///
/// Mirrors the C++ `DHTMessageTrackerEntry`: records the target node, the
/// transaction ID, the message type, the dispatch time and the timeout, and
/// can match an incoming message against the outgoing one.
pub struct DHTMessageTrackerEntry {
    target_node: Arc<DHTNode>,
    transaction_id: String,
    message_type: String,
    callback: Option<Box<dyn DHTMessageCallback>>,
    dispatched: Instant,
    timeout: Duration,
}

impl DHTMessageTrackerEntry {
    /// Create a new tracker entry.
    pub fn new(
        target_node: Arc<DHTNode>,
        transaction_id: String,
        message_type: String,
        timeout: Duration,
        callback: Option<Box<dyn DHTMessageCallback>>,
    ) -> Self {
        DHTMessageTrackerEntry {
            target_node,
            transaction_id,
            message_type,
            callback,
            dispatched: Instant::now(),
            timeout,
        }
    }

    /// Check if this entry has timed out.
    ///
    /// Mirrors the C++ `isTimeout`: elapsed time since dispatch is at least
    /// the timeout.
    pub fn is_timeout(&self) -> bool {
        self.dispatched.elapsed() >= self.timeout
    }

    /// Get the time elapsed since this entry was dispatched.
    pub fn get_elapsed(&self) -> Duration {
        self.dispatched.elapsed()
    }

    /// Extend the timeout.
    ///
    /// The C++ original is a no-op; kept for API symmetry.
    pub fn extend_timeout(&mut self) {}

    /// Check if this entry matches the given transaction ID, IP, and port.
    ///
    /// Mirrors the C++ `match`: transaction ID and port must be equal; the IP
    /// must be equal, or one must be the IPv4-mapped IPv6 form
    /// (`::ffff:<ipv4>`) of the other.
    pub fn match_entry(&self, transaction_id: &str, ipaddr: &str, port: u16) -> bool {
        if self.transaction_id != transaction_id || self.target_node.get_port() != port {
            return false;
        }
        let target_ip = self.target_node.get_ip_address();
        if target_ip == ipaddr {
            return true;
        }
        if target_ip.ends_with(ipaddr) {
            return target_ip == format!("::ffff:{}", ipaddr);
        }
        if ipaddr.ends_with(target_ip) {
            return ipaddr == format!("::ffff:{}", target_ip);
        }
        false
    }

    /// Get the target node.
    pub fn get_target_node(&self) -> &Arc<DHTNode> {
        &self.target_node
    }

    /// Get the transaction ID.
    pub fn get_transaction_id(&self) -> &str {
        &self.transaction_id
    }

    /// Get the message type.
    pub fn get_message_type(&self) -> &str {
        &self.message_type
    }

    /// Get the callback.
    pub fn get_callback(&self) -> Option<&dyn DHTMessageCallback> {
        self.callback.as_deref()
    }

    /// Pop the callback.
    pub fn pop_callback(&mut self) -> Option<Box<dyn DHTMessageCallback>> {
        self.callback.take()
    }
}
