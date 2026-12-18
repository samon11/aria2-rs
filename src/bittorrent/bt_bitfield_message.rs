//! Migrated from aria2 `BtBitfieldMessage.h` / `BtBitfieldMessage.cc`.
//!
//! The bitfield message conveys the list of pieces the sender has to the
//! receiver.
//!
//! Message format:
//! ```text
//! len       --- 1+bitfieldLength, 4bytes
//! id        --- 5, 1byte
//! bitfield  --- bitfield, bitfieldLength bytes
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;

/// BitTorrent bitfield message (id=5).
pub struct BtBitfieldMessage {
    id: u8,
    bitfield: Vec<u8>,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
}

impl BtBitfieldMessage {
    /// The message id of the bitfield message.
    pub const ID: u8 = 5;

    /// Creates a new empty bitfield message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            bitfield: Vec::new(),
            peer: None,
            piece_storage: None,
        }
    }

    /// Creates a bitfield message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (must be greater than 1). Mirrors the C++
    /// `BtBitfieldMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, String> {
        if data_length <= 1 {
            return Err("Length must be greater than 1".to_string());
        }
        if data[0] != Self::ID {
            return Err(format!(
                "id must be {} but {}",
                Self::ID,
                data[0]
            ));
        }
        Ok(Self {
            id: Self::ID,
            bitfield: data[1..data_length].to_vec(),
            peer: None,
            piece_storage: None,
        })
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        self.id
    }

    /// Returns the bitfield bytes.
    pub fn get_bitfield(&self) -> &[u8] {
        &self.bitfield
    }

    /// Returns the bitfield length in bytes.
    pub fn get_bitfield_length(&self) -> usize {
        self.bitfield.len()
    }

    /// Sets the bitfield.
    pub fn set_bitfield(&mut self, bitfield: &[u8]) {
        self.bitfield = bitfield.to_vec();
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

    /// Handles the received bitfield message.
    ///
    /// Mirrors the C++ `doReceivedAction`: updates the piece statistics,
    /// copies the bitfield into the peer, and aborts with
    /// [`BtMessageError::GoodByeSeeder`] when the peer is a seeder while the
    /// local download has finished.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let (Some(peer), Some(piece_storage)) = (&self.peer, &self.piece_storage) {
            let old_bitfield = peer.borrow().get_bitfield();
            piece_storage
                .borrow_mut()
                .update_piece_stats(&self.bitfield, &old_bitfield);
        }
        if let Some(peer) = &self.peer {
            peer.borrow_mut().set_bitfield(&self.bitfield);
            let is_seeder = peer.borrow().is_seeder();
            let download_finished = self
                .piece_storage
                .as_ref()
                .map_or(false, |ps| ps.borrow().download_finished());
            if is_seeder && download_finished {
                return Err(BtMessageError::GoodByeSeeder);
            }
        }
        Ok(())
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; 5 + self.bitfield.len()];
        let message_length = (1 + self.bitfield.len()) as u32;
        msg[0..4].copy_from_slice(&message_length.to_be_bytes());
        msg[4] = Self::ID;
        msg[5..].copy_from_slice(&self.bitfield);
        msg
    }
}

impl fmt::Display for BtBitfieldMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = String::from("bitfield ");
        for b in &self.bitfield {
            s.push_str(&format!("{:02x}", b));
        }
        write!(f, "{}", s)
    }
}