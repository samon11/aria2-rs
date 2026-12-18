//! Migrated from aria2 `BtHaveNoneMessage.h` / `BtHaveNoneMessage.cc`.
//!
//! The have_none message tells the remote peer that it has no piece of the
//! torrent (fast extension).
//!
//! Message format:
//! ```text
//! len --- 1, 4bytes
//! id  --- 15, 1byte
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;

/// BitTorrent have_none message (id=15).
pub struct BtHaveNoneMessage {
    id: u8,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
}

impl BtHaveNoneMessage {
    /// The message id of the have_none message.
    pub const ID: u8 = 15;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 5;

    /// Creates a new have_none message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            peer: None,
            piece_storage: None,
        }
    }

    /// Creates a have_none message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 1). Mirrors the C++
    /// `BtHaveNoneMessage::create`.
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
            piece_storage: None,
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

    /// Sets the piece storage used for piece statistics and download
    /// state.
    ///
    /// Mirrors the C++ `setPieceStorage(PieceStorage* pieceStorage)`.
    pub fn set_piece_storage(&mut self, piece_storage: Rc<RefCell<MockPieceStorage>>) {
        self.piece_storage = Some(piece_storage);
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&1u32.to_be_bytes());
        msg[4] = Self::ID;
        msg
    }

    /// Handles the received have_none message.
    ///
    /// Mirrors the C++ `doReceivedAction`: requires the fast extension.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            let fast_extension_enabled = peer.borrow().fast_extension_enabled();
            if !fast_extension_enabled {
                return Err(BtMessageError::FastExtensionDisabled);
            }
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        "have none".to_string()
    }
}
