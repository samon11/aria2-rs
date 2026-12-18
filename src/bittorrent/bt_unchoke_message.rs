//! Migrated from aria2 `BtUnchokeMessage.h` / `BtUnchokeMessage.cc`.
//!
//! The unchoke message tells the remote peer that localhost is unchoking it.
//!
//! Message format:
//! ```text
//! len --- 1, 4bytes
//! id  --- 1, 1byte
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;

/// BitTorrent unchoke message (id=1).
pub struct BtUnchokeMessage {
    id: u8,
    peer: Option<Rc<RefCell<Peer>>>,
}

impl BtUnchokeMessage {
    /// The message id of the unchoke message.
    pub const ID: u8 = 1;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 5;

    /// Creates a new unchoke message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            peer: None,
        }
    }

    /// Creates an unchoke message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 1). Mirrors the C++
    /// `BtUnchokeMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, BtMessageError> {
        if data_length != 1 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        if data.is_empty() || data[0] != Self::ID {
            return Err(BtMessageError::InvalidId);
        }
        Ok(Self {
            id: Self::ID,
            peer: None,
        })
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        self.id
    }

    /// Sets the peer this message belongs to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&1u32.to_be_bytes());
        msg[4] = Self::ID;
        msg
    }

    /// Handles the received unchoke message.
    ///
    /// Mirrors the C++ `doReceivedAction`: marks the peer as not choking
    /// localhost.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            peer.borrow_mut().peer_choking_set(false);
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        "unchoke".to_string()
    }
}
