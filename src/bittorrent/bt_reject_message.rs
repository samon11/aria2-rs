//! Migrated from aria2 `BtRejectMessage.h` / `BtRejectMessage.cc`.
//!
//! The reject message is used in the fast extension. It tells the remote
//! peer that the requested piece will not be sent.
//!
//! Message format:
//! ```text
//! len    --- 13, 4bytes
//! id     --- 16, 1byte
//! index  --- piece index, 4bytes
//! begin  --- offset from the start of the piece, 4bytes
//! length --- length of the rejecting piece, 4bytes
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use crate::bittorrent::message::{BtMessageDispatcher, BtMessageError, QueuedBtMessage};
use crate::bittorrent::peer::Peer;

/// BitTorrent reject message (id=16).
pub struct BtRejectMessage {
    id: u8,
    index: u32,
    begin: u32,
    length: u32,
    peer: Option<Rc<RefCell<Peer>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
}

impl BtRejectMessage {
    /// The message id of the reject message.
    pub const ID: u8 = 16;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 17;

    /// Creates a new reject message with all parameters set to 0.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
            begin: 0,
            length: 0,
            peer: None,
            dispatcher: None,
        }
    }

    /// Creates a reject message for the piece block `(index, begin, length)`.
    ///
    /// Mirrors the C++ `BtRejectMessage(size_t index, int32_t begin,
    /// int32_t length)` constructor.
    pub fn new_with(index: usize, begin: i32, length: i32) -> Self {
        Self {
            id: Self::ID,
            index: index as u32,
            begin: begin as u32,
            length: length as u32,
            peer: None,
            dispatcher: None,
        }
    }

    /// Creates a reject message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 13). Mirrors the C++
    /// `BtRejectMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, String> {
        if data_length != 13 {
            return Err("Length must be equal to 13".to_string());
        }
        if data[0] != Self::ID {
            return Err(format!(
                "id must be {} but {}",
                Self::ID,
                data[0]
            ));
        }
        let index = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
        let begin = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
        let length = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
        Ok(Self {
            id: Self::ID,
            index,
            begin,
            length,
            peer: None,
            dispatcher: None,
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

    /// Returns the offset from the start of the piece.
    pub fn get_begin(&self) -> u32 {
        self.begin
    }

    /// Returns the length of the rejecting piece.
    pub fn get_length(&self) -> u32 {
        self.length
    }

    /// Sets the piece index.
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }

    /// Sets the offset from the start of the piece.
    pub fn set_begin(&mut self, begin: u32) {
        self.begin = begin;
    }

    /// Sets the length of the rejecting piece.
    pub fn set_length(&mut self, length: u32) {
        self.length = length;
    }

    /// Sets the peer this message belongs to.
    ///
    /// Mirrors the C++ `setPeer(std::shared_ptr<Peer>)`.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Sets the message dispatcher this message belongs to.
    ///
    /// Mirrors the C++ `setBtMessageDispatcher(BtMessageDispatcher*)`.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Handles the received reject message.
    ///
    /// Mirrors the C++ `doReceivedAction`: aborts with
    /// [`BtMessageError::FastExtensionDisabled`] when the fast extension is
    /// disabled, otherwise removes the matching outstanding request from the
    /// dispatcher.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            if !peer.borrow().fast_extension_enabled() {
                return Err(BtMessageError::FastExtensionDisabled);
            }
        }
        if let Some(dispatcher) = &self.dispatcher {
            let slot = dispatcher
                .borrow()
                .get_outstanding_request(self.index as usize, self.begin as i32, self.length as i32);
            if let Some(slot) = slot {
                dispatcher.borrow_mut().remove_outstanding_request(&slot);
            }
        }
        Ok(())
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&13u32.to_be_bytes());
        msg[4] = Self::ID;
        msg[5..9].copy_from_slice(&self.index.to_be_bytes());
        msg[9..13].copy_from_slice(&self.begin.to_be_bytes());
        msg[13..17].copy_from_slice(&self.length.to_be_bytes());
        msg
    }
}

impl fmt::Display for BtRejectMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "reject index={}, begin={}, length={}",
            self.index, self.begin, self.length
        )
    }
}

impl QueuedBtMessage for BtRejectMessage {
    fn get_id(&self) -> u8 {
        self.id
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}