//! Migrated from aria2 `BtHaveAllMessage.h` / `BtHaveAllMessage.cc`.
//!
//! The have_all message tells the remote peer that it has every piece of
//! the torrent (fast extension).
//!
//! Message format:
//! ```text
//! len --- 1, 4bytes
//! id  --- 14, 1byte
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;

/// BitTorrent have_all message (id=14).
pub struct BtHaveAllMessage {
    id: u8,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
}

impl BtHaveAllMessage {
    /// The message id of the have_all message.
    pub const ID: u8 = 14;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 5;

    /// Creates a new have_all message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            peer: None,
            piece_storage: None,
        }
    }

    /// Creates a have_all message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 1). Mirrors the C++
    /// `BtHaveAllMessage::create`.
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

    /// Handles the received have_all message.
    ///
    /// Mirrors the C++ `doReceivedAction`: requires the fast extension,
    /// marks the peer as owning every piece and aborts with
    /// [`BtMessageError::GoodByeSeeder`] when the peer is a seeder while
    /// the local download has finished.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            let fast_extension_enabled = peer.borrow().fast_extension_enabled();
            if !fast_extension_enabled {
                return Err(BtMessageError::FastExtensionDisabled);
            }
            peer.borrow_mut().set_all_bitfield();
            if peer.borrow().is_seeder() {
                if let Some(piece_storage) = &self.piece_storage {
                    if piece_storage.borrow().download_finished() {
                        return Err(BtMessageError::GoodByeSeeder);
                    }
                }
            }
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        "have all".to_string()
    }
}
