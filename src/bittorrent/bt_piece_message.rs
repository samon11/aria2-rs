//! Migrated from aria2 `BtPieceMessage.h` / `BtPieceMessage.cc`.
//!
//! The piece message carries a block of piece data.
//!
//! Message format:
//! ```text
//! len          --- 9+blockLength, 4bytes
//! id           --- 7, 1byte
//! index        --- piece index, 4bytes
//! begin        --- offset from the start of the piece, 4bytes
//! block        --- piece data, blockLength bytes
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::message::{
    BtMessageDispatcher, BtMessageError, BtMessageFactory, IndexBtMessage, QueuedBtMessage,
};
use crate::bittorrent::peer::Peer;
use crate::bittorrent::piece_storage::MockPieceStorage;
use crate::download_context::DownloadContext;

/// Event fired when localhost starts choking a peer.
///
/// Mirrors the C++ `BtChokingEvent`, an empty event class.
pub struct BtChokingEvent;

/// Event fired when sending of a requested piece block was cancelled.
///
/// Mirrors the C++ `BtCancelSendingPieceEvent`.
pub struct BtCancelSendingPieceEvent {
    index: usize,
    begin: i32,
    length: i32,
}

impl BtCancelSendingPieceEvent {
    /// Creates the event for the piece block `(index, begin, begin + length)`.
    pub fn new(index: usize, begin: i32, length: i32) -> Self {
        Self {
            index,
            begin,
            length,
        }
    }

    /// Returns the piece index.
    pub fn get_index(&self) -> usize {
        self.index
    }

    /// Returns the offset from the start of the piece.
    pub fn get_begin(&self) -> i32 {
        self.begin
    }

    /// Returns the length of the cancelled piece block.
    pub fn get_length(&self) -> i32 {
        self.length
    }
}

/// BitTorrent piece message (id=7).
pub struct BtPieceMessage {
    id: u8,
    index: u32,
    begin: u32,
    block_length: usize,
    data: Vec<u8>,
    peer: Option<Rc<RefCell<Peer>>>,
    piece_storage: Option<Rc<RefCell<MockPieceStorage>>>,
    download_context: Option<Rc<RefCell<DownloadContext>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
    factory: Option<Box<dyn BtMessageFactory>>,
    invalidate: bool,
}

impl BtPieceMessage {
    /// The message id of the piece message.
    pub const ID: u8 = 7;

    /// The length of the message header (length prefix + id + index +
    /// begin).
    pub const MESSAGE_HEADER_LENGTH: usize = 13;

    /// Creates a new piece message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            index: 0,
            begin: 0,
            block_length: 0,
            data: Vec::new(),
            peer: None,
            piece_storage: None,
            download_context: None,
            dispatcher: None,
            factory: None,
            invalidate: false,
        }
    }

    /// Creates a piece message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be greater than 9). Mirrors
    /// the C++ `BtPieceMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, BtMessageError> {
        if data_length <= 9 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        if data.is_empty() || data[0] != Self::ID {
            return Err(BtMessageError::InvalidId);
        }
        if data.len() < 9 {
            return Err(BtMessageError::InvalidPayloadLength);
        }
        let index = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
        let begin = u32::from_be_bytes([data[5], data[6], data[7], data[8]]);
        let block_length = data_length - 9;
        let data = data[9..].to_vec();
        Ok(Self {
            id: Self::ID,
            index,
            begin,
            block_length,
            data,
            peer: None,
            piece_storage: None,
            download_context: None,
            dispatcher: None,
            factory: None,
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

    /// Returns the length of the piece block.
    pub fn get_block_length(&self) -> usize {
        self.block_length
    }

    /// Sets the length of the piece block.
    pub fn set_block_length(&mut self, block_length: usize) {
        self.block_length = block_length;
    }

    /// Returns the piece block data.
    pub fn get_data(&self) -> &[u8] {
        &self.data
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

    /// Sets the download context.
    ///
    /// Mirrors the C++ `setDownloadContext(DownloadContext* downloadContext)`.
    pub fn set_download_context(&mut self, download_context: Rc<RefCell<DownloadContext>>) {
        self.download_context = Some(download_context);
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

    /// Handles the choking event.
    ///
    /// Mirrors the C++ `onChokingEvent`: unless the message is already
    /// invalidated or the piece index is in the am-allowed index set, a
    /// reject message is queued when the fast extension is enabled and the
    /// message is invalidated.
    pub fn on_choking_event(&mut self) {
        if self.invalidate {
            return;
        }
        let peer_allowed = self
            .peer
            .as_ref()
            .map_or(false, |p| p.borrow().is_in_am_allowed_index_set(self.index as i64));
        if peer_allowed {
            return;
        }
        let fast_enabled = self
            .peer
            .as_ref()
            .map_or(false, |p| p.borrow().fast_extension_enabled());
        if fast_enabled {
            if let (Some(dispatcher), Some(factory)) = (&mut self.dispatcher, &mut self.factory) {
                let msg = factory.create_reject_message(
                    self.index as usize,
                    self.begin as i32,
                    self.block_length as i32,
                );
                dispatcher.borrow_mut().add_message_to_queue(msg);
            }
        }
        self.invalidate = true;
    }

    /// Handles the cancel-sending-piece event.
    ///
    /// Mirrors the C++ `onCancelSendingPieceEvent`: when the message is not
    /// invalidated and matches the event's `(index, begin, length)`, a
    /// reject message is queued when the fast extension is enabled and the
    /// message is invalidated.
    pub fn on_cancel_sending_piece_event(&mut self, event: &BtCancelSendingPieceEvent) {
        if self.invalidate
            || self.index as usize != event.get_index()
            || self.begin as i32 != event.get_begin()
            || self.block_length as i32 != event.get_length()
        {
            return;
        }
        let fast_enabled = self
            .peer
            .as_ref()
            .map_or(false, |p| p.borrow().fast_extension_enabled());
        if fast_enabled {
            if let (Some(dispatcher), Some(factory)) = (&mut self.dispatcher, &mut self.factory) {
                let msg = factory.create_reject_message(
                    self.index as usize,
                    self.begin as i32,
                    self.block_length as i32,
                );
                dispatcher.borrow_mut().add_message_to_queue(msg);
            }
        }
        self.invalidate = true;
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let total_len = 9 + self.data.len();
        let mut msg = vec![0u8; 4 + total_len];
        msg[0..4].copy_from_slice(&(total_len as u32).to_be_bytes());
        msg[4] = Self::ID;
        msg[5..9].copy_from_slice(&self.index.to_be_bytes());
        msg[9..13].copy_from_slice(&self.begin.to_be_bytes());
        msg[13..].copy_from_slice(&self.data);
        msg
    }

    /// Writes the 13-byte message header into `msg_header`.
    ///
    /// Mirrors the C++ `createMessageHeader(unsigned char* msgHeader)`.
    pub fn create_message_header(&self, msg_header: &mut [u8]) {
        msg_header[0..4].copy_from_slice(&((9 + self.block_length) as u32).to_be_bytes());
        msg_header[4] = Self::ID;
        msg_header[5..9].copy_from_slice(&self.index.to_be_bytes());
        msg_header[9..13].copy_from_slice(&self.begin.to_be_bytes());
    }

    /// Handles the received piece message.
    ///
    /// Mirrors the C++ `doReceivedAction`: the dispatcher / piece storage
    /// / hash-checking logic is not migrated yet; only the peer download
    /// counter is updated.
    pub fn do_received_action(&mut self) -> Result<(), BtMessageError> {
        if let Some(peer) = &self.peer {
            peer.borrow_mut()
                .update_download(self.block_length as i64);
        }
        Ok(())
    }

    /// Returns the string representation of this message.
    pub fn to_string_repr(&self) -> String {
        format!(
            "piece index={}, begin={}, length={}",
            self.index, self.begin, self.block_length
        )
    }
}

impl IndexBtMessage for BtPieceMessage {
    fn get_index(&self) -> u32 {
        self.index
    }

    fn get_begin(&self) -> u32 {
        self.begin
    }

    fn get_length(&self) -> u32 {
        self.block_length as u32
    }
}

impl QueuedBtMessage for BtPieceMessage {
    fn get_id(&self) -> u8 {
        self.id
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
