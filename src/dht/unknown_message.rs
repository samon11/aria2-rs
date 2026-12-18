// DHT Unknown Message - migrated from aria2 DHTUnknownMessage.h/DHTUnknownMessage.cc

use std::sync::Arc;

use crate::dht::node::DHTNode;

/// Represents a DHT message that could not be parsed. It stores the raw
/// payload and the sender's address so it can be logged.
///
/// Mirrors aria2's `DHTUnknownMessage`. The remote node is always null in the
/// C++ original; here it is represented by an empty IP/port pair instead.
pub struct DHTUnknownMessage {
    local_node: Arc<DHTNode>,
    data: Vec<u8>,
    ipaddr: String,
    port: u16,
}

impl DHTUnknownMessage {
    /// Creates a new unknown message from the raw payload and sender address.
    pub fn new(
        local_node: Arc<DHTNode>,
        data: &[u8],
        ipaddr: &str,
        port: u16,
    ) -> Self {
        DHTUnknownMessage {
            local_node,
            data: data.to_vec(),
            ipaddr: ipaddr.to_string(),
            port,
        }
    }

    /// Returns the raw payload.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Returns the length of the raw payload.
    pub fn get_length(&self) -> usize {
        self.data.len()
    }

    /// Returns the local node.
    pub fn get_local_node(&self) -> &Arc<DHTNode> {
        &self.local_node
    }

    /// Message type string, mirroring the C++ `UNKNOWN` constant.
    pub fn get_message_type(&self) -> &'static str {
        "unknown"
    }

    /// Returns true: unknown messages are never replies.
    pub fn is_reply(&self) -> bool {
        false
    }

    /// Formats a string representation mirroring the C++ `toString`:
    /// `dht unknown Remote:<ip>(<port>) length=<len>, first 8 bytes(hex)=<hex>`
    /// where `<hex>` is the lower-case hex of the first min(8, len) bytes.
    pub fn to_string_repr(&self) -> String {
        let sample_length = std::cmp::min(8, self.data.len());
        let hex: String = self.data[..sample_length]
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();
        format!(
            "dht unknown Remote:{}({}) length={}, first 8 bytes(hex)={}",
            self.ipaddr,
            self.port,
            self.data.len(),
            hex
        )
    }
}