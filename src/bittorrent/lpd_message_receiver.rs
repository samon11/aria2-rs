//! Local Peer Discovery multicast receiver.

use crate::bittorrent::lpd_message::{from_hex, DatagramTransport, LpdMessage};
use crate::bittorrent::peer::Peer;

/// Receives Local Peer Discovery requests from a multicast group.
pub struct LpdMessageReceiver {
    multicast_address: String,
    multicast_port: u16,
    transport: Option<Box<dyn DatagramTransport>>,
}

impl LpdMessageReceiver {
    /// Creates a receiver for the given multicast group.
    pub fn new(multicast_address: &str, multicast_port: u16) -> Self {
        Self {
            multicast_address: multicast_address.to_string(),
            multicast_port,
            transport: None,
        }
    }

    /// Initializes the receiver with an injected transport.
    pub fn init(&mut self, transport: Box<dyn DatagramTransport>) -> bool {
        self.transport = Some(transport);
        true
    }

    /// Returns the multicast address.
    pub fn multicast_address(&self) -> &str {
        &self.multicast_address
    }

    /// Returns the multicast port.
    pub fn multicast_port(&self) -> u16 {
        self.multicast_port
    }

    /// Receives and parses the next valid LPD request.
    ///
    /// Invalid requests are discarded and receiving continues, matching the C++
    /// loop. `None` means the transport currently has no datagram.
    pub fn receive_message(&mut self) -> Option<LpdMessage> {
        let Some(transport) = self.transport.as_mut() else {
            return None;
        };
        loop {
            let (address, data) = transport.receive()?;
            match parse_lpd_request(&data) {
                Some((port, info_hash)) => {
                    return Some(LpdMessage::new(
                        Peer::new(&address, port),
                        info_hash,
                    ));
                }
                None => continue,
            }
        }
    }
}

/// Parses the small BT-SEARCH header block used by LPD.
fn parse_lpd_request(data: &[u8]) -> Option<(u16, Vec<u8>)> {
    let text = std::str::from_utf8(data).ok()?;
    let mut lines = text.split("\r\n");
    if lines.next()? != "BT-SEARCH * HTTP/1.1" {
        return None;
    }

    let mut port = None;
    let mut info_hash = None;
    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        match name.trim().to_ascii_lowercase().as_str() {
            "port" => {
                let parsed: u32 = value.trim().parse().ok()?;
                if parsed == 0 || parsed > u64::from(u16::MAX) as u32 {
                    return None;
                }
                port = Some(parsed as u16);
            }
            "infohash" => {
                let parsed = from_hex(value.trim())?;
                if parsed.len() != 20 {
                    return None;
                }
                info_hash = Some(parsed);
            }
            _ => {}
        }
    }
    Some((port?, info_hash?))
}
