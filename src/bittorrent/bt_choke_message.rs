//! Migrated from aria2 `BtChokeMessage.h` / `BtChokeMessage.cc`.
//!
//! The choke message tells the remote peer that localhost is choking it.
//!
//! Message format:
//! ```text
//! len --- 1, 4bytes
//! id  --- 0, 1byte
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::{BtMessageDispatcher, BtMessageError, BtRequestFactory};
use crate::bittorrent::peer::Peer;

/// BitTorrent choke message (id=0).
pub struct BtChokeMessage {
    id: u8,
    peer: Option<Rc<RefCell<Peer>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
    request_factory: Option<Rc<RefCell<dyn BtRequestFactory>>>,
}

impl BtChokeMessage {
    /// The message id of the choke message.
    pub const ID: u8 = 0;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 5;

    /// Creates a new choke message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            peer: None,
            dispatcher: None,
            request_factory: None,
        }
    }

    /// Creates a choke message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 1). Mirrors the C++
    /// `BtChokeMessage::create`.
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
            dispatcher: None,
            request_factory: None,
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

    /// Sets the message dispatcher this message belongs to.
    ///
    /// Mirrors the C++ `setBtMessageDispatcher(BtMessageDispatcher*)`.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Sets the request factory this message belongs to.
    ///
    /// Mirrors the C++ `setBtRequestFactory(BtRequestFactory*)`.
    pub fn set_bt_request_factory(&mut self, request_factory: Rc<RefCell<dyn BtRequestFactory>>) {
        self.request_factory = Some(request_factory);
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&1u32.to_be_bytes());
        msg[4] = Self::ID;
        msg
    }

    /// Handles the received choke message.
    ///
    /// Mirrors the C++ `doReceivedAction`: marks the peer as choking
    /// localhost, then notifies the dispatcher and the request factory.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            peer.borrow_mut().peer_choking_set(true);
        }
        if let Some(dispatcher) = &self.dispatcher {
            dispatcher.borrow_mut().do_choked_action();
        }
        if let Some(request_factory) = &self.request_factory {
            request_factory.borrow_mut().do_choked_action();
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        "choke".to_string()
    }
}
