//! Migrated from aria2 `BtInterestedMessage.h` / `BtInterestedMessage.cc`.
//!
//! The interested message tells the remote peer that localhost is
//! interested in downloading from it.
//!
//! Message format:
//! ```text
//! len --- 1, 4bytes
//! id  --- 2, 1byte
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::BtMessageError;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::peer_storage::{MockPeerStorage, PeerStorage};

/// BitTorrent interested message (id=2).
pub struct BtInterestedMessage {
    id: u8,
    peer: Option<Rc<RefCell<Peer>>>,
    peer_storage: Option<Rc<RefCell<MockPeerStorage>>>,
}

impl BtInterestedMessage {
    /// The message id of the interested message.
    pub const ID: u8 = 2;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 5;

    /// Creates a new interested message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            peer: None,
            peer_storage: None,
        }
    }

    /// Creates an interested message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 1). Mirrors the C++
    /// `BtInterestedMessage::create`.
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
            peer_storage: None,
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

    /// Sets the peer storage used to execute the choke action.
    ///
    /// Mirrors the C++ `setPeerStorage(PeerStorage* peerStorage)`.
    pub fn set_peer_storage(&mut self, peer_storage: Rc<RefCell<MockPeerStorage>>) {
        self.peer_storage = Some(peer_storage);
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&1u32.to_be_bytes());
        msg[4] = Self::ID;
        msg
    }

    /// Handles the received interested message.
    ///
    /// Mirrors the C++ `doReceivedAction`: marks the peer as interested in
    /// localhost and, when localhost is choking the peer, executes the
    /// choke action.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            let mut peer = peer.borrow_mut();
            peer.peer_interested_set(true);
            if peer.am_choking() {
                if let Some(peer_storage) = &self.peer_storage {
                    peer_storage.borrow_mut().execute_choke();
                }
            }
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        "interested".to_string()
    }
}
