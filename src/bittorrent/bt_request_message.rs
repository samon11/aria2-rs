//! Migrated from aria2 `BtRequestMessage.h` / `BtRequestMessage.cc`.
//!
//! The request message asks the remote peer to send a block of a piece.
//!
//! Message format:
//! ```text
//! len    --- 13, 4bytes
//! id     --- 6, 1byte
//! index  --- piece index, 4bytes
//! begin  --- offset from the start of the piece, 4bytes
//! length --- length of the requested piece block, 4bytes
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::{
    BtMessageDispatcher, BtMessageError, BtMessageFactory, BtMessageValidator, IndexBtMessage,
    QueuedBtMessage,
};
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;
use crate::piece::Piece;

/// Event fired when an outstanding request for a piece was aborted.
///
/// Mirrors the C++ `BtAbortOutstandingRequestEvent`.
pub struct BtAbortOutstandingRequestEvent {
    piece: Rc<RefCell<Piece>>,
}

impl BtAbortOutstandingRequestEvent {
    /// Creates the event for the aborted piece.
    pub fn new(piece: Rc<RefCell<Piece>>) -> Self {
        Self { piece }
    }

    /// Returns the piece whose outstanding request was aborted.
    pub fn get_piece(&self) -> &Rc<RefCell<Piece>> {
        &self.piece
    }
}

/// BitTorrent request message (id=6).
pub struct BtRequestMessage {
    id: u8,
    index: u32,
    begin: u32,
    length: u32,
    block_index: usize,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
    factory: Option<Box<dyn BtMessageFactory>>,
    validator: Option<Box<dyn BtMessageValidator>>,
    invalidate: bool,
}

impl BtRequestMessage {
    /// The message id of the request message.
    pub const ID: u8 = 6;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 17;

    /// Creates a new request message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
            begin: 0,
            length: 0,
            block_index: 0,
            peer: None,
            piece_storage: None,
            dispatcher: None,
            factory: None,
            validator: None,
            invalidate: false,
        }
    }

    /// Creates a request message for the piece block
    /// `(index, begin, begin + length)`.
    ///
    /// Mirrors the C++ `BtRequestMessage(size_t index, int32_t begin,
    /// int32_t length, size_t blockIndex)` constructor.
    pub fn new_with(index: usize, begin: i32, length: i32, block_index: usize) -> Self {
        Self {
            id: Self::ID,
            index: index as u32,
            begin: begin as u32,
            length: length as u32,
            block_index,
            peer: None,
            piece_storage: None,
            dispatcher: None,
            factory: None,
            validator: None,
            invalidate: false,
        }
    }

    /// Creates a request message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 13). Mirrors the C++
    /// `BtRequestMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, BtMessageError> {
        if data_length != 13 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        if data.is_empty() || data[0] != Self::ID {
            return Err(BtMessageError::InvalidId);
        }
        if data.len() < 13 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        let index = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
        let begin = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
        let length = u32::from_be_bytes([data[9], data[10], data[11], data[12]]);
        Ok(Self {
            id: Self::ID,
            index,
            begin,
            length,
            block_index: 0,
            peer: None,
            piece_storage: None,
            dispatcher: None,
            factory: None,
            validator: None,
            invalidate: false,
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

    /// Returns the offset from the start of the piece.
    pub fn get_begin(&self) -> u32 {
        self.begin
    }

    /// Sets the offset from the start of the piece.
    pub fn set_begin(&mut self, begin: u32) {
        self.begin = begin;
    }

    /// Returns the length of the requested piece block.
    pub fn get_length(&self) -> u32 {
        self.length
    }

    /// Sets the length of the requested piece block.
    pub fn set_length(&mut self, length: u32) {
        self.length = length;
    }

    /// Returns the index of the block within the piece.
    pub fn get_block_index(&self) -> usize {
        self.block_index
    }

    /// Sets the index of the block within the piece.
    pub fn set_block_index(&mut self, block_index: usize) {
        self.block_index = block_index;
    }

    /// Sets the peer this message belongs to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Sets the piece storage used to look up pieces.
    ///
    /// Mirrors the C++ `setPieceStorage(PieceStorage* pieceStorage)`.
    pub fn set_piece_storage(&mut self, piece_storage: Rc<RefCell<MockPieceStorage>>) {
        self.piece_storage = Some(piece_storage);
    }

    /// Sets the message dispatcher this message belongs to.
    ///
    /// Mirrors the C++ `setBtMessageDispatcher(BtMessageDispatcher*)`.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Sets the message factory used to create outbound messages.
    ///
    /// Mirrors the C++ `setBtMessageFactory(BtMessageFactory*)`.
    pub fn set_bt_message_factory(&mut self, factory: Box<dyn BtMessageFactory>) {
        self.factory = Some(factory);
    }

    /// Sets the validator used by [`BtRequestMessage::validate`].
    ///
    /// Mirrors the C++ `setBtMessageValidator(std::unique_ptr<BtMessageValidator>)`.
    pub fn set_bt_message_validator(&mut self, validator: Box<dyn BtMessageValidator>) {
        self.validator = Some(validator);
    }

    /// Returns true when this message has been invalidated.
    ///
    /// Mirrors the C++ `AbstractBtMessage::isInvalidate`.
    pub fn is_invalidate(&self) -> bool {
        self.invalidate
    }

    /// Marks this message invalidated (or not).
    ///
    /// Mirrors the C++ `AbstractBtMessage::setInvalidate`.
    pub fn set_invalidate(&mut self, invalidate: bool) {
        self.invalidate = invalidate;
    }

    /// Validates this message with the installed
    /// [`BtMessageValidator`](crate::bittorrent::message::BtMessageValidator).
    ///
    /// Mirrors the C++ `RangeBtMessage::validate`, whose `DL_ABORT_EX`
    /// exceptions become the `Err` case.
    pub fn validate(&self) -> Result<(), String> {
        match &self.validator {
            Some(validator) => validator.validate(self),
            None => Ok(()),
        }
    }

    /// Handles the received request message.
    ///
    /// Mirrors the C++ `doReceivedAction`: when localhost has the piece and
    /// is not choking the peer (or the index is in the am-allowed index
    /// set), a piece message is queued; otherwise a reject message is queued
    /// when the fast extension is enabled.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        let has_piece = self
            .piece_storage
            .as_ref()
            .map_or(false, |ps| ps.borrow().has_piece(self.index));
        let am_choking = self
            .peer
            .as_ref()
            .map_or(true, |p| p.borrow().am_choking());
        let in_am_allowed_index_set = self.peer.as_ref().map_or(false, |p| {
            p.borrow().is_in_am_allowed_index_set(self.index as i64)
        });
        if has_piece && (!am_choking || in_am_allowed_index_set) {
            if let (Some(dispatcher), Some(factory)) = (&self.dispatcher, self.factory.as_mut()) {
                let msg = factory.create_piece_message(
                    self.index as usize,
                    self.begin as i32,
                    self.length as i32,
                );
                dispatcher.borrow_mut().add_message_to_queue(msg);
            }
        } else {
            let fast_extension_enabled = self
                .peer
                .as_ref()
                .map_or(false, |p| p.borrow().fast_extension_enabled());
            if fast_extension_enabled {
                if let (Some(dispatcher), Some(factory)) = (&self.dispatcher, self.factory.as_mut())
                {
                    let msg = factory.create_reject_message(
                        self.index as usize,
                        self.begin as i32,
                        self.length as i32,
                    );
                    dispatcher.borrow_mut().add_message_to_queue(msg);
                }
            }
        }
        Ok(())
    }

    /// Handles the abort-outstanding-request event.
    ///
    /// Mirrors the C++ `onAbortOutstandingRequestEvent`: invalidates the
    /// message when the event's piece index matches this message's index and
    /// the message is not already invalidated.
    pub fn on_abort_outstanding_request_event(&mut self, event: &BtAbortOutstandingRequestEvent) {
        if self.index as i64 == event.get_piece().borrow().get_index() && !self.invalidate {
            self.invalidate = true;
        }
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

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        format!(
            "request index={}, begin={}, length={}",
            self.index, self.begin, self.length
        )
    }
}

impl IndexBtMessage for BtRequestMessage {
    fn get_index(&self) -> u32 {
        self.index
    }

    fn get_begin(&self) -> u32 {
        self.begin
    }

    fn get_length(&self) -> u32 {
        self.length
    }
}

impl QueuedBtMessage for BtRequestMessage {
    fn get_id(&self) -> u8 {
        self.id
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
