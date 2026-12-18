//! Local Peer Discovery message helpers.
//!
//! The transport abstraction makes LPD tests deterministic: an in-memory
//! multicast loop can be injected instead of depending on an external network.

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex};

use crate::bittorrent::peer::Peer;

/// A decoded Local Peer Discovery request.
pub struct LpdMessage {
    /// Peer extracted from the packet's source address and Port header.
    pub peer: Peer,
    /// Raw 20-byte BitTorrent info hash.
    pub info_hash: Vec<u8>,
}

impl LpdMessage {
    /// Creates an LPD message.
    pub fn new(peer: Peer, info_hash: Vec<u8>) -> Self {
        Self { peer, info_hash }
    }

    /// Returns the info hash as lowercase hexadecimal.
    pub fn info_hash_hex(&self) -> String {
        self.info_hash.iter().map(|byte| format!("{:02x}", byte)).collect()
    }
}

/// Minimal datagram transport used by LPD dispatcher and receiver.
///
/// [`MemoryDatagramTransport`] provides a deterministic in-process
/// implementation. Production code can supply a UDP implementation without
/// changing either LPD class.
pub trait DatagramTransport: Send + Sync {
    /// Sends `data` to the multicast address.
    fn send_to(&self, data: &[u8], address: &str, port: u16) -> io::Result<usize>;
    /// Removes and returns the next datagram, including its source address.
    fn receive(&self) -> Option<(String, Vec<u8>)>;
}

/// Deterministic in-memory multicast loop for tests and local execution.
#[derive(Clone, Default)]
pub struct MemoryDatagramTransport {
    datagrams: Arc<Mutex<VecDeque<(String, Vec<u8>)>>>,
}

impl MemoryDatagramTransport {
    /// Creates an empty transport.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of queued datagrams.
    pub fn len(&self) -> usize {
        self.datagrams.lock().unwrap().len()
    }

    /// Returns true when no datagram is queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Directly queues a datagram as though it arrived on the multicast group.
    pub fn enqueue(&self, address: impl Into<String>, data: Vec<u8>) {
        self.datagrams.lock().unwrap().push_back((address.into(), data));
    }
}

impl DatagramTransport for MemoryDatagramTransport {
    fn send_to(&self, data: &[u8], address: &str, _port: u16) -> io::Result<usize> {
        self.datagrams
            .lock()
            .unwrap()
            .push_back((address.to_string(), data.to_vec()));
        Ok(data.len())
    }

    fn receive(&self) -> Option<(String, Vec<u8>)> {
        self.datagrams.lock().unwrap().pop_front()
    }
}

/// Parses a hex string into bytes, returning `None` for invalid or odd-length
/// input.
pub fn from_hex(input: &str) -> Option<Vec<u8>> {
    if input.len() % 2 != 0 {
        return None;
    }
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let pair_bytes = [bytes[index], bytes[index + 1]];
        let pair = std::str::from_utf8(&pair_bytes).ok()?;
        output.push(u8::from_str_radix(pair, 16).ok()?);
        index += 2;
    }
    Some(output)
}

/// Encodes bytes as lowercase hexadecimal.
pub fn to_hex(input: &[u8]) -> String {
    input.iter().map(|byte| format!("{:02x}", byte)).collect()
}