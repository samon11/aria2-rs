//! Migrated from aria2 `BtSuggestPieceMessage.h` / `BtSuggestPieceMessage.cc`.
//!
//! The suggest piece message is used in the fast extension. It suggests a
//! piece index to the remote peer.
//!
//! Message format:
//! ```text
//! len   --- 5, 4bytes
//! id    --- 13, 1byte
//! index --- piece index, 4bytes
//! ```

use std::fmt;

/// BitTorrent suggest piece message (id=13).
pub struct BtSuggestPieceMessage {
    id: u8,
    index: u32,
}

impl BtSuggestPieceMessage {
    /// The message id of the suggest piece message.
    pub const ID: u8 = 13;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 9;

    /// Creates a new suggest piece message with the given index (defaults to 0).
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
        }
    }

    /// Creates a suggest piece message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 5). Mirrors the C++
    /// `BtSuggestPieceMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, String> {
        if data_length != 5 {
            return Err("Length must be equal to 5".to_string());
        }
        if data[0] != Self::ID {
            return Err(format!(
                "id must be {} but {}",
                Self::ID,
                data[0]
            ));
        }
        let index = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
        Ok(Self {
            id: Self::ID,
            index,
        })
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        self.id
    }

    /// Returns the piece index.
    pub fn get_index(&self) -> u32 {
        self.index
    }

    /// Sets the piece index.
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&5u32.to_be_bytes());
        msg[4] = Self::ID;
        msg[5..9].copy_from_slice(&self.index.to_be_bytes());
        msg
    }
}

impl fmt::Display for BtSuggestPieceMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "suggest piece index={}", self.index)
    }
}