//! Migrated from aria2 `BtHaveMessage.h` / `BtHaveMessage.cc`.
//!
//! The have message tells the remote peer which piece it has.
//!
//! Message format:
//! ```text
//! len   --- 5, 4bytes
//! id    --- 4, 1byte
//! index --- piece index, 4bytes
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;

/// BitTorrent have message (id=4).
pub struct BtHaveMessage {
    id: u8,
    index: u32,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
}

impl BtHaveMessage {
    /// The message id of the have message.
    pub const ID: u8 = 4;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 9;

    /// Creates a new have message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
            peer: None,
            piece_storage: None,
        }
    }

    /// Creates a have message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 5). Mirrors the C++
    /// `BtHaveMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, BtMessageError> {
        if data_length != 5 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        if data.is_empty() || data[0] != Self::ID {
            return Err(BtMessageError::InvalidId);
        }
        if data.len() < 5 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        let index = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
        Ok(Self {
            id: Self::ID,
            index,
            peer: None,
            piece_storage: None,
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
        msg[0..4].copy_from_slice(&5u32.to_be_bytes());
        msg[4] = Self::ID;
        msg[5..9].copy_from_slice(&self.index.to_be_bytes());
        msg
    }

    /// Handles the received have message.
    ///
    /// Mirrors the C++ `doReceivedAction`: when the peer does not have the
    /// piece yet, marks it as owned and aborts with
    /// [`BtMessageError::GoodByeSeeder`] when the peer is a seeder while
    /// the local download has finished.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            let mut peer = peer.borrow_mut();
            let index = self.index;
            if !peer.has_piece(index) {
                peer.update_bitfield(index, 1);
                if let Some(piece_storage) = &self.piece_storage {
                    piece_storage.borrow_mut().add_piece_stats(index);
                }
                if peer.is_seeder() {
                    if let Some(piece_storage) = &self.piece_storage {
                        if piece_storage.borrow().download_finished() {
                            return Err(BtMessageError::GoodByeSeeder);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        format!("have index={}", self.index)
    }
}
