//! Migrated from aria2 `BtAllowedFastMessage.h` / `BtAllowedFastMessage.cc`.
//!
//! The allowed fast message is used in the fast extension. It informs the
//! receiving side that the sender has the piece at the given index.
//!
//! Message format:
//! ```text
//! len --- 5, 4bytes
//! id  --- 17, 1byte
//! index --- piece index, 4bytes
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::bittorrent::message::{BtMessageError, ProgressUpdate};
use crate::bittorrent::peer::Peer;

/// BitTorrent allowed fast message (id=17).
pub struct BtAllowedFastMessage {
    id: u8,
    index: u32,
    peer: Option<Rc<RefCell<Peer>>>,
}

impl BtAllowedFastMessage {
    /// The message id of the allowed fast message.
    pub const ID: u8 = 17;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 9;

    /// Creates a new allowed fast message with index 0.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
            peer: None,
        }
    }

    /// Creates an allowed fast message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 5). Mirrors the C++
    /// `BtAllowedFastMessage::create`.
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
            peer: None,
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

    /// Handles the received allowed fast message.
    ///
    /// Mirrors the C++ `doReceivedAction`: aborts with
    /// [`BtMessageError::FastExtensionDisabled`] when the fast extension is
    /// disabled, otherwise records the index in the peer's allowed index set.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            if !peer.borrow().fast_extension_enabled() {
                return Err(BtMessageError::FastExtensionDisabled);
            }
            peer.borrow_mut()
                .add_peer_allowed_index(self.index as i64);
        }
        Ok(())
    }

    /// Returns the [`ProgressUpdate`] that records this message's index in
    /// the peer's am-allowed index set once sending completed.
    ///
    /// Mirrors the C++ `getProgressUpdate`.
    pub fn get_progress_update(&self) -> Box<dyn ProgressUpdate> {
        Box::new(AllowedFastProgressUpdate::new(
            Rc::clone(
                self.peer
                    .as_ref()
                    .expect("BtAllowedFastMessage::get_progress_update requires a peer"),
            ),
            self.index,
        ))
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

/// Progress update of the allowed fast message.
///
/// Mirrors the C++ anonymous-namespace `ThisProgressUpdate` in
/// `BtAllowedFastMessage.cc`: once the send completed, the message index is
/// added to the peer's am-allowed index set.
pub struct AllowedFastProgressUpdate {
    peer: Rc<RefCell<Peer>>,
    index: u32,
}

impl AllowedFastProgressUpdate {
    /// Creates the progress update for `peer` and piece `index`.
    pub fn new(peer: Rc<RefCell<Peer>>, index: u32) -> Self {
        Self { peer, index }
    }
}

impl ProgressUpdate for AllowedFastProgressUpdate {
    fn update(&self, _length: i64, complete: bool) {
        if complete {
            self.peer
                .borrow_mut()
                .add_am_allowed_index(self.index as i64);
        }
    }
}

impl fmt::Display for BtAllowedFastMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "allowed fast index={}", self.index)
    }
}