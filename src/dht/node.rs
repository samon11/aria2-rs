// DHT Node - migrated from aria2 DHTNode.h/DHTNode.cc

use std::fmt;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use rand::RngCore;

use crate::dht::constants::{DHT_ID_LENGTH, DHT_NODE_CONTACT_INTERVAL};

/// Condition value that marks a node as bad.
/// Mirrors the C++ `BAD_CONDITION` constant.
const BAD_CONDITION: i32 = 5;

/// Represents a DHT node with an ID, IP address, and port.
///
/// The mutable "health" state (`condition`) uses an `AtomicI32` so a node
/// shared via `Arc` can be marked bad/good through a shared reference while
/// remaining `Sync` (required by the `DHTMessage: Send` trait), mirroring the
/// C++ `shared_ptr<DHTNode>` semantics where `markBad()` mutates state
/// visible to every holder.
pub struct DHTNode {
    id: [u8; DHT_ID_LENGTH],
    ipaddr: String,
    port: u16,
    rtt: Duration,
    condition: AtomicI32,
    last_contact: Option<Instant>,
}

impl DHTNode {
    /// Create a new DHTNode with a random ID.
    ///
    /// Mirrors the C++ default constructor, which calls `generateID()`.
    pub fn new() -> Self {
        let mut id = [0u8; DHT_ID_LENGTH];
        rand::thread_rng().fill_bytes(&mut id);
        DHTNode {
            id,
            ipaddr: String::new(),
            port: 0,
            rtt: Duration::from_millis(0),
            condition: AtomicI32::new(0),
            last_contact: Some(Instant::now()),
        }
    }

    /// Create a new DHTNode with a specific ID.
    ///
    /// Mirrors the C++ `DHTNode(const unsigned char* id)` constructor, which
    /// initializes the condition to 1.
    pub fn new_with_id(id: [u8; DHT_ID_LENGTH]) -> Self {
        DHTNode {
            id,
            ipaddr: String::new(),
            port: 0,
            rtt: Duration::from_millis(0),
            condition: AtomicI32::new(1),
            last_contact: Some(Instant::now()),
        }
    }

    /// Get the node ID.
    pub fn get_id(&self) -> &[u8; DHT_ID_LENGTH] {
        &self.id
    }

    /// Update RTT.
    pub fn update_rtt(&mut self, t: Duration) {
        self.rtt = t;
    }

    /// Get the RTT.
    pub fn get_rtt(&self) -> Duration {
        self.rtt
    }

    /// Get the IP address.
    pub fn get_ip_address(&self) -> &str {
        &self.ipaddr
    }

    /// Set the IP address.
    pub fn set_ip_address(&mut self, ipaddr: &str) {
        self.ipaddr = ipaddr.to_string();
    }

    /// Set the ID.
    pub fn set_id(&mut self, id: [u8; DHT_ID_LENGTH]) {
        self.id = id;
    }

    /// Get the port.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Set the port.
    pub fn set_port(&mut self, port: u16) {
        self.port = port;
    }

    /// Check if node is good.
    ///
    /// A node is good when it is neither bad nor questionable.
    pub fn is_good(&self) -> bool {
        !self.is_bad() && !self.is_questionable()
    }

    /// Check if node is bad.
    pub fn is_bad(&self) -> bool {
        self.condition.load(Ordering::SeqCst) >= BAD_CONDITION
    }

    /// Check if node is questionable.
    ///
    /// A node is questionable when it is not bad and has not been contacted
    /// for at least `DHT_NODE_CONTACT_INTERVAL` seconds.
    pub fn is_questionable(&self) -> bool {
        if self.is_bad() {
            return false;
        }
        match self.last_contact {
            Some(t) => t.elapsed() >= Duration::from_secs(DHT_NODE_CONTACT_INTERVAL),
            None => false,
        }
    }

    /// Update last contact time.
    pub fn update_last_contact(&mut self) {
        self.last_contact = Some(Instant::now());
    }

    /// Mark node as good.
    pub fn mark_good(&self) {
        self.condition.store(0, Ordering::SeqCst);
    }

    /// Mark node as bad.
    pub fn mark_bad(&self) {
        self.condition.store(BAD_CONDITION, Ordering::SeqCst);
    }

    /// Handle timeout.
    pub fn timeout(&self) {
        self.condition.fetch_add(1, Ordering::SeqCst);
    }

    /// Get the condition counter.
    pub fn get_condition(&self) -> i32 {
        self.condition.load(Ordering::SeqCst)
    }

    /// Generate a random ID.
    pub fn generate_id(&mut self) {
        rand::thread_rng().fill_bytes(&mut self.id);
    }

    /// Convert to string representation.
    pub fn to_string_repr(&self) -> String {
        let id_hex: String = self.id.iter().map(|b| format!("{:02x}", b)).collect();
        format!(
            "DHTNode ID={}, Host={}({}), Condition={}, RTT={}",
            id_hex,
            self.ipaddr,
            self.port,
            self.condition.load(Ordering::SeqCst),
            self.rtt.as_secs()
        )
    }
}

impl Default for DHTNode {
    fn default() -> Self {
        DHTNode::new()
    }
}

impl PartialEq for DHTNode {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl fmt::Debug for DHTNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DHTNode(id={:?})", self.id)
    }
}