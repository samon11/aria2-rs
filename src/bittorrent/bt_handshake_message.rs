//! Migrated from aria2 `BtHandshakeMessage.h` / `BtHandshakeMessage.cc`.
//!
//! The handshake message is the first message exchanged between two peers.
//!
//! Message format:
//! ```text
//! pstrlen  --- 19, 1byte
//! pstr     --- "BitTorrent protocol", 19bytes
//! reserved --- 8bytes of reserved bits
//! info_hash --- 20bytes
//! peer_id    --- 20bytes
//! ```

use std::fmt;

/// BitTorrent handshake message.
///
/// Mirrors the C++ `BtHandshakeMessage`. The C++ message id is
/// `INT8_MAX`; this module exposes it as `ID = 127`.
pub struct BtHandshakeMessage {
    pstrlen: u8,
    pstr: [u8; Self::PSTR_LENGTH],
    reserved: [u8; Self::RESERVED_LENGTH],
    info_hash: [u8; Self::INFO_HASH_LENGTH],
    peer_id: [u8; Self::PEER_ID_LENGTH],
}

impl BtHandshakeMessage {
    /// Length of the pstr field.
    pub const PSTR_LENGTH: usize = 19;
    /// Length of the reserved field.
    pub const RESERVED_LENGTH: usize = 8;
    /// Length of the info hash field.
    pub const INFO_HASH_LENGTH: usize = 20;
    /// Length of the peer id field.
    pub const PEER_ID_LENGTH: usize = 20;
    /// Total message length.
    pub const MESSAGE_LENGTH: usize = 68;
    /// The message id (C++ `INT8_MAX`).
    pub const ID: u8 = 127;

    /// The pstr value.
    pub const BT_PSTR: [u8; Self::PSTR_LENGTH] = *b"BitTorrent protocol";

    fn init(&mut self) {
        self.pstrlen = Self::PSTR_LENGTH as u8;
        self.pstr = Self::BT_PSTR;
        self.reserved = [0u8; Self::RESERVED_LENGTH];
        // fast extension
        self.reserved[7] |= 0x04u8;
        // extended messaging
        self.reserved[5] |= 0x10u8;
        self.info_hash = [0u8; Self::INFO_HASH_LENGTH];
        self.peer_id = [0u8; Self::PEER_ID_LENGTH];
    }

    /// Creates a new handshake message with default reserved bits.
    pub fn new() -> Self {
        let mut msg = Self {
            pstrlen: 0,
            pstr: [0u8; Self::PSTR_LENGTH],
            reserved: [0u8; Self::RESERVED_LENGTH],
            info_hash: [0u8; Self::INFO_HASH_LENGTH],
            peer_id: [0u8; Self::PEER_ID_LENGTH],
        };
        msg.init();
        msg
    }

    /// Creates a handshake message from raw data of `data_length` bytes.
    ///
    /// Mirrors the C++ `BtHandshakeMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, String> {
        if data_length < Self::MESSAGE_LENGTH {
            return Err(format!(
                "data length must be at least {} but {}",
                Self::MESSAGE_LENGTH,
                data_length
            ));
        }
        let mut msg = Self::new();
        msg.pstrlen = data[0];
        msg.pstr[..Self::PSTR_LENGTH].copy_from_slice(&data[1..1 + Self::PSTR_LENGTH]);
        msg.reserved[..Self::RESERVED_LENGTH]
            .copy_from_slice(&data[20..20 + Self::RESERVED_LENGTH]);
        msg.info_hash[..Self::INFO_HASH_LENGTH]
            .copy_from_slice(&data[28..28 + Self::INFO_HASH_LENGTH]);
        msg.peer_id[..Self::PEER_ID_LENGTH]
            .copy_from_slice(&data[48..48 + Self::PEER_ID_LENGTH]);
        Ok(msg)
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        Self::ID
    }

    /// Returns the pstrlen field.
    pub fn get_pstrlen(&self) -> u8 {
        self.pstrlen
    }

    /// Returns the pstr field.
    pub fn get_pstr(&self) -> &[u8] {
        &self.pstr
    }

    /// Returns the reserved field.
    pub fn get_reserved(&self) -> [u8; Self::RESERVED_LENGTH] {
        self.reserved
    }

    /// Returns the info hash.
    pub fn get_info_hash(&self) -> [u8; Self::INFO_HASH_LENGTH] {
        self.info_hash
    }

    /// Returns the peer id.
    pub fn get_peer_id(&self) -> [u8; Self::PEER_ID_LENGTH] {
        self.peer_id
    }

    /// Sets the info hash. Must be 20 bytes.
    pub fn set_info_hash(&mut self, info_hash: &[u8; Self::INFO_HASH_LENGTH]) {
        self.info_hash = *info_hash;
    }

    /// Sets the peer id. Must be 20 bytes.
    pub fn set_peer_id(&mut self, peer_id: &[u8; Self::PEER_ID_LENGTH]) {
        self.peer_id = *peer_id;
    }

    /// Returns true if the fast extension is supported.
    pub fn is_fast_extension_supported(&self) -> bool {
        self.reserved[7] & 0x04u8 != 0
    }

    /// Returns true if extended messaging is enabled.
    pub fn is_extended_messaging_enabled(&self) -> bool {
        self.reserved[5] & 0x10u8 != 0
    }

    /// Returns true if DHT is enabled (reserved bit 7, bit 0).
    pub fn is_dht_enabled(&self) -> bool {
        self.reserved[7] & 0x01u8 != 0
    }

    /// Enables or disables DHT (reserved bit 7, bit 0).
    pub fn set_dht_enabled(&mut self, enabled: bool) {
        if enabled {
            self.reserved[7] |= 0x01u8;
        } else {
            self.reserved[7] &= !0x01u8;
        }
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0] = self.pstrlen;
        msg[1..1 + Self::PSTR_LENGTH].copy_from_slice(&self.pstr);
        msg[20..20 + Self::RESERVED_LENGTH].copy_from_slice(&self.reserved);
        msg[28..28 + Self::INFO_HASH_LENGTH].copy_from_slice(&self.info_hash);
        msg[48..48 + Self::PEER_ID_LENGTH].copy_from_slice(&self.peer_id);
        msg
    }
}

impl fmt::Display for BtHandshakeMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "handshake peerId={}, reserved={}",
            percent_encode(&self.peer_id),
            to_hex(&self.reserved)
        )
    }
}

/// Percent-encodes bytes that are not RFC 3986 unreserved characters.
///
/// Mirrors the C++ `util::percentEncode(const unsigned char*, size_t)`.
fn percent_encode(bytes: &[u8]) -> String {
    let mut dest = String::new();
    for &b in bytes {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'_' || b == b'~' {
            dest.push(b as char);
        } else {
            dest.push_str(&format!("%{:02X}", b));
        }
    }
    dest
}

/// Converts bytes to a lowercase hex string.
///
/// Mirrors the C++ `util::toHex(const unsigned char*, size_t)`.
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}