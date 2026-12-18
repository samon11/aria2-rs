//! Local Peer Discovery multicast dispatcher.

use std::time::{Duration, Instant};

use crate::bittorrent::lpd_message::{to_hex, DatagramTransport};

/// Creates the BT-SEARCH HTTP-like request used by Local Peer Discovery.
pub fn create_lpd_request(
    multicast_address: &str,
    multicast_port: u16,
    info_hash: &[u8],
    port: u16,
) -> String {
    format!(
        "BT-SEARCH * HTTP/1.1\r\nHost: {}:{}\r\nPort: {}\r\nInfohash: {}\r\n\r\n\r\n",
        multicast_address,
        multicast_port,
        port,
        to_hex(info_hash)
    )
}

/// Sends Local Peer Discovery requests to a multicast group.
pub struct LpdMessageDispatcher {
    info_hash: Vec<u8>,
    port: u16,
    multicast_address: String,
    multicast_port: u16,
    request: String,
    transport: Option<Box<dyn DatagramTransport>>,
    last_announce: Instant,
    interval: Duration,
}

impl LpdMessageDispatcher {
    /// Creates a dispatcher and pre-computes its request.
    pub fn new(
        info_hash: Vec<u8>,
        port: u16,
        multicast_address: &str,
        multicast_port: u16,
    ) -> Self {
        let request = create_lpd_request(
            multicast_address,
            multicast_port,
            &info_hash,
            port,
        );
        Self {
            info_hash,
            port,
            multicast_address: multicast_address.to_string(),
            multicast_port,
            request,
            transport: None,
            last_announce: Instant::now(),
            interval: Duration::from_secs(0),
        }
    }

    /// Initializes the dispatcher with an injected transport.
    ///
    /// The C++ implementation creates a UDP socket here. Injection keeps the
    /// behavior testable without external multicast side effects.
    pub fn init(&mut self, transport: Box<dyn DatagramTransport>) -> bool {
        self.transport = Some(transport);
        true
    }

    /// Sends the cached BT-SEARCH request.
    pub fn send_message(&mut self) -> bool {
        let Some(transport) = self.transport.as_mut() else {
            return false;
        };
        match transport.send_to(
            self.request.as_bytes(),
            &self.multicast_address,
            self.multicast_port,
        ) {
            Ok(length) => {
                self.last_announce = Instant::now();
                length == self.request.len()
            }
            Err(_) => false,
        }
    }

    /// Returns the local port advertised in the request.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Returns the raw info hash.
    pub fn get_info_hash(&self) -> &[u8] {
        &self.info_hash
    }

    /// Returns the pre-computed request.
    pub fn get_request(&self) -> &str {
        &self.request
    }

    /// Returns true when the announce interval has elapsed.
    pub fn is_announce_ready(&self) -> bool {
        self.last_announce.elapsed() >= self.interval
    }

    /// Resets the announce timer.
    pub fn reset_announce_timer(&mut self) {
        self.last_announce = Instant::now();
    }

    /// Sets the minimum interval between announcements.
    pub fn set_interval(&mut self, interval: Duration) {
        self.interval = interval;
    }
}