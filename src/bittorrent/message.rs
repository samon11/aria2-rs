//! Bittorrent message module - base message types for BitTorrent protocol.
//!
//! Migrated from aria2 `Message.h` / `IndexBtMessage.h`.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::default_bt_message_dispatcher::RequestSlot;

/// Base trait for all BitTorrent messages.
pub trait BtMessage {
    /// Gets the message ID.
    fn get_id(&self) -> u8;

    /// Converts the message to a string representation.
    fn to_string_repr(&self) -> String;

    /// Creates a message from binary data.
    fn create(data: &[u8]) -> Result<Self, String> where Self: Sized;
}

/// Error type for BitTorrent message operations.
///
/// Mirrors the C++ abort exceptions thrown from `doReceivedAction`
/// (`DL_ABORT_EX`), expressed as a Rust error enum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BtMessageError {
    /// The remote peer is a seeder while the local download has finished.
    ///
    /// Mirrors the C++ `MSG_GOOD_BYE_SEEDER` abort.
    GoodByeSeeder,
    /// A message that requires the fast extension arrived while the
    /// extension is disabled.
    FastExtensionDisabled,
    /// The payload length does not match the expected value.
    InvalidPayloadLength,
    /// The message id does not match the expected value.
    InvalidId,
}

impl std::fmt::Display for BtMessageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BtMessageError::GoodByeSeeder => write!(f, "good-bye seeder"),
            BtMessageError::FastExtensionDisabled => {
                write!(f, "fast extension is disabled")
            }
            BtMessageError::InvalidPayloadLength => write!(f, "invalid payload length"),
            BtMessageError::InvalidId => write!(f, "invalid message id"),
        }
    }
}

impl std::error::Error for BtMessageError {}

/// Trait for messages that carry a piece index (and optional begin/length).
///
/// Migrated from the C++ `IndexBtMessage` interface.
pub trait IndexBtMessage {
    /// Returns the piece index.
    fn get_index(&self) -> u32;

    /// Returns the offset from the start of the piece.
    fn get_begin(&self) -> u32;

    /// Returns the length of the piece block.
    fn get_length(&self) -> u32;
}

/// Maximum length of a single piece block, 64k.
///
/// Mirrors the C++ `MAX_BLOCK_LENGTH` in `BtConstants.h`.
pub const MAX_BLOCK_LENGTH: usize = 64 * 1024;

/// Validates that `index` is a valid piece index.
///
/// Mirrors the C++ `bittorrent::checkIndex`.
pub fn check_index(index: usize, pieces: usize) -> Result<(), String> {
    if index >= pieces {
        return Err(format!("Invalid index: {}", index));
    }
    Ok(())
}

/// Validates that `begin` is a valid offset within a piece.
///
/// Mirrors the C++ `bittorrent::checkBegin`.
pub fn check_begin(begin: i32, piece_length: i32) -> Result<(), String> {
    if begin >= piece_length {
        return Err(format!("Invalid begin: {}", begin));
    }
    Ok(())
}

/// Validates that `length` is a valid block length.
///
/// Mirrors the C++ `bittorrent::checkLength`.
pub fn check_length(length: i32) -> Result<(), String> {
    if length > MAX_BLOCK_LENGTH as i32 {
        return Err(format!(
            "Length too long: {} > {}KB",
            length,
            MAX_BLOCK_LENGTH / 1024
        ));
    }
    if length == 0 {
        return Err(format!("Invalid length: {}", length));
    }
    Ok(())
}

/// Validates that `[begin, begin + length)` fits inside a piece.
///
/// Mirrors the C++ `bittorrent::checkRange`.
pub fn check_range(begin: i32, length: i32, piece_length: i32) -> Result<(), String> {
    if !(0 < length) {
        return Err(format!(
            "Invalid range: begin={}, length={}",
            begin, length
        ));
    }
    // The C++ adds `begin + length` as int32_t; widen to i64 to keep the
    // comparison well-defined for extreme inputs.
    let end = begin as i64 + length as i64;
    if end > piece_length as i64 {
        return Err(format!(
            "Invalid range: begin={}, length={}",
            begin, length
        ));
    }
    Ok(())
}

/// Validates a message before it is handed to the dispatcher.
///
/// Mirrors the C++ `BtMessageValidator` interface. The C++ validator holds a
/// back-pointer to the message; the Rust version receives the message as an
/// argument so no ownership cycle is introduced.
pub trait BtMessageValidator {
    /// Validates the message, returning an error message on failure.
    ///
    /// Mirrors the C++ `BtMessageValidator::validate`, whose `DL_ABORT_EX`
    /// exceptions become the `Err` case.
    fn validate(&self, message: &dyn IndexBtMessage) -> Result<(), String>;
}

/// Validates that a range message's index/begin/length fit the torrent's
/// geometry.
///
/// Mirrors the C++ `RangeBtMessageValidator`.
pub struct RangeBtMessageValidator {
    num_piece: usize,
    piece_length: i32,
}

impl RangeBtMessageValidator {
    /// Creates a validator for a torrent with `num_piece` pieces of
    /// `piece_length` bytes each.
    ///
    /// Mirrors the C++ `RangeBtMessageValidator(const RangeBtMessage*,
    /// size_t numPiece, int32_t pieceLength)` constructor (the message is
    /// passed to [`validate`] instead of being stored).
    pub fn new(num_piece: usize, piece_length: i32) -> Self {
        Self {
            num_piece,
            piece_length,
        }
    }
}

impl BtMessageValidator for RangeBtMessageValidator {
    fn validate(&self, message: &dyn IndexBtMessage) -> Result<(), String> {
        check_index(message.get_index() as usize, self.num_piece)?;
        check_begin(message.get_begin() as i32, self.piece_length)?;
        check_length(message.get_length() as i32)?;
        check_range(
            message.get_begin() as i32,
            message.get_length() as i32,
            self.piece_length,
        )
    }
}

/// A message that can be placed on the dispatcher's outbound queue.
///
/// The C++ queue holds `std::unique_ptr<BtMessage>`; the migrated message
/// types share no common base, so this trait (with [`Any`] downcasting) stands
/// in for the base class in the message tests.
pub trait QueuedBtMessage {
    /// Returns the message id.
    fn get_id(&self) -> u8;

    /// Enables downcasting to the concrete message type.
    fn as_any(&self) -> &dyn Any;
}

/// The subset of the C++ `BtMessageDispatcher` interface exercised by the
/// received-message handlers.
///
/// The migrated tests supply mocks implementing this trait; the concrete
/// [`crate::bittorrent::default_bt_message_dispatcher::DefaultBtMessageDispatcher`]
/// implements the fuller C++ interface.
pub trait BtMessageDispatcher {
    /// Pushes `message` onto the outbound queue.
    ///
    /// Mirrors `BtMessageDispatcher::addMessageToQueue`.
    fn add_message_to_queue(&mut self, message: Box<dyn QueuedBtMessage>);

    /// Notifies the dispatcher that localhost is choking the peer.
    ///
    /// Mirrors `BtMessageDispatcher::doChokedAction`.
    fn do_choked_action(&mut self);

    /// Notifies the dispatcher that sending the given piece block was
    /// cancelled.
    ///
    /// Mirrors `BtMessageDispatcher::doCancelSendingPieceAction`.
    fn do_cancel_sending_piece_action(&mut self, index: usize, begin: i32, length: i32);

    /// Returns the outstanding request matching `(index, begin, length)`, if
    /// any.
    ///
    /// Mirrors `BtMessageDispatcher::getOutstandingRequest` (the C++ raw
    /// pointer becomes an owned slot handle).
    fn get_outstanding_request(
        &self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Option<Rc<RefCell<RequestSlot>>>;

    /// Removes the outstanding request identified by `slot`.
    ///
    /// Mirrors `BtMessageDispatcher::removeOutstandingRequest`.
    fn remove_outstanding_request(&mut self, slot: &Rc<RefCell<RequestSlot>>);

    /// Returns the number of outstanding upload requests.
    ///
    /// Mirrors `BtMessageDispatcher::countOutstandingUpload`. The default
    /// returns 0, matching the C++ mock dispatchers used in tests.
    fn count_outstanding_upload(&self) -> usize {
        0
    }
}

/// The subset of the C++ `BtMessageFactory` interface exercised by the
/// received-message handlers.
pub trait BtMessageFactory {
    /// Creates a piece message for the block range `[begin, begin + length)`
    /// of piece `index`.
    ///
    /// Mirrors `BtMessageFactory::createPieceMessage`.
    fn create_piece_message(
        &mut self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Box<dyn QueuedBtMessage>;

    /// Creates a reject message for the block range `[begin, begin + length)`
    /// of piece `index`.
    ///
    /// Mirrors `BtMessageFactory::createRejectMessage`.
    fn create_reject_message(
        &mut self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Box<dyn QueuedBtMessage>;
}

/// The subset of the C++ `BtRequestFactory` interface exercised by the
/// received-message handlers.
pub trait BtRequestFactory {
    /// Notifies the request factory that localhost is choking the peer.
    ///
    /// Mirrors `BtRequestFactory::doChokedAction`.
    fn do_choked_action(&mut self);
}

/// Tracks the progress of an asynchronous send operation.
///
/// Mirrors the C++ `ProgressUpdate` interface.
pub trait ProgressUpdate {
    /// Updates the progress: `length` bytes were sent and the operation is
    /// `complete` when flagged.
    fn update(&self, length: i64, complete: bool);
}
