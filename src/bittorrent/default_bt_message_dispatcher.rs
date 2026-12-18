//! Default BitTorrent message dispatcher.
//!
//! Migrated from aria2 `DefaultBtMessageDispatcher.h` /
//! `DefaultBtMessageDispatcher.cc`.
//!
//! The dispatcher owns the outbound message queue and the set of outstanding
//! download requests (the peer's in-flight block requests). It drives the
//! messages through their lifecycle (queued -> sent), reacts to choked /
//! cancelled pieces, and re-claims blocks whose requests time out.
//!
//! The read-only `bt_*_message.rs` types do not share a common base trait, so
//! the lifecycle hooks the dispatcher needs (queue / send / cancel-sending-
//! piece / upload tracking) are modelled by the [`BtMessageActions`] trait.
//! The migrated test supplies a mock implementing it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use crate::bittorrent::peer::Peer;
use crate::download_context::DownloadContext;
use crate::piece::Piece;
use crate::request_group_man::RequestGroupMan;
use crate::wallclock::wallclock;

/// Lifecycle hooks the dispatcher drives on a queued message.
///
/// Mirrors the subset of the C++ `AbstractBtMessage` interface exercised by
/// `DefaultBtMessageDispatcher`: queueing, sending, upload accounting and the
/// cancel-sending-piece event.
pub trait BtMessageActions {
    /// Called when the message is pushed onto the outbound queue.
    fn on_queued(&mut self);

    /// Sends the message to the peer.
    fn send(&mut self);

    /// Notifies the message that sending the given piece block was cancelled.
    fn on_cancel_sending_piece_event(&mut self, index: usize, begin: i32, length: i32);

    /// Returns whether the message is currently uploading.
    fn is_uploading(&self) -> bool;

    /// Marks the message as uploading or not.
    fn set_uploading(&mut self, uploading: bool);
}

/// Factory for messages the dispatcher creates on the peer's behalf.
///
/// Mirrors the `createCancelMessage` hook of the C++ `BtMessageFactory`.
pub trait BtMessageFactoryActions {
    /// Creates a cancel message for the block range `[begin, begin + length)`
    /// of piece `index`.
    fn create_cancel_message(
        &mut self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Box<dyn BtMessageActions>;
}

/// A single outstanding download request.
///
/// Mirrors the C++ `RequestSlot`. Equality (used to locate a slot for
/// removal) is defined by `(index, begin, length)`, matching the C++
/// `operator==`.
pub struct RequestSlot {
    dispatched_time: Duration,
    index: usize,
    begin: i32,
    length: i32,
    block_index: usize,
    piece: Option<Rc<RefCell<Piece>>>,
}

impl RequestSlot {
    /// Creates a slot dispatched "now".
    pub fn new(
        index: usize,
        begin: i32,
        length: i32,
        block_index: usize,
        piece: Option<Rc<RefCell<Piece>>>,
    ) -> Self {
        Self {
            dispatched_time: wallclock().elapsed(),
            index,
            begin,
            length,
            block_index,
            piece,
        }
    }

    /// A zero-initialized slot (dispatched at the epoch), mirroring the C++
    /// default constructor.
    pub fn zero() -> Self {
        Self {
            dispatched_time: Duration::ZERO,
            index: 0,
            begin: 0,
            length: 0,
            block_index: 0,
            piece: None,
        }
    }

    /// Returns whether more than `timeout` has elapsed since the request was
    /// dispatched.
    pub fn is_timeout(&self, timeout: Duration) -> bool {
        wallclock().elapsed().saturating_sub(self.dispatched_time) > timeout
    }

    /// For unit tests: overrides the dispatched time.
    pub fn set_dispatched_time(&mut self, t: Duration) {
        self.dispatched_time = t;
    }

    pub fn get_index(&self) -> usize {
        self.index
    }

    pub fn get_begin(&self) -> i32 {
        self.begin
    }

    pub fn get_length(&self) -> i32 {
        self.length
    }

    pub fn get_block_index(&self) -> usize {
        self.block_index
    }

    pub fn get_piece(&self) -> Option<&Rc<RefCell<Piece>>> {
        self.piece.as_ref()
    }

    /// Mirrors the C++ `operator==`: equal when index, begin and length match.
    pub fn equals(&self, other: &RequestSlot) -> bool {
        self.index == other.index && self.begin == other.begin && self.length == other.length
    }
}

/// Default BitTorrent message dispatcher.
pub struct DefaultBtMessageDispatcher {
    peer: Option<Rc<RefCell<Peer>>>,
    download_context: Option<Rc<RefCell<DownloadContext>>>,
    message_factory: Option<Box<dyn BtMessageFactoryActions>>,
    cuid: i64,
    request_group_man: Option<Rc<RefCell<RequestGroupMan>>>,
    request_timeout: Duration,
    message_queue: VecDeque<Box<dyn BtMessageActions>>,
    request_slots: Vec<Rc<RefCell<RequestSlot>>>,
    /// Stand-in for the C++ `requestGroupMan_->doesOverallUploadSpeedExceed()`
    /// check in [`DefaultBtMessageDispatcher::send_messages_internal`]. This
    /// migration does not model aggregate upload-speed tracking, so the value
    /// stays `false` (the upload limit is never exceeded) unless a test sets
    /// it.
    upload_speed_exceeded: bool,
}

impl DefaultBtMessageDispatcher {
    /// Creates an empty dispatcher.
    pub fn new() -> Self {
        Self {
            peer: None,
            download_context: None,
            message_factory: None,
            cuid: 0,
            request_group_man: None,
            request_timeout: Duration::ZERO,
            message_queue: VecDeque::new(),
            request_slots: Vec::new(),
            upload_speed_exceeded: false,
        }
    }

    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    pub fn set_download_context(&mut self, download_context: Rc<RefCell<DownloadContext>>) {
        self.download_context = Some(download_context);
    }

    pub fn set_bt_message_factory(&mut self, factory: Box<dyn BtMessageFactoryActions>) {
        self.message_factory = Some(factory);
    }

    pub fn set_cuid(&mut self, cuid: i64) {
        self.cuid = cuid;
    }

    pub fn set_request_group_man(&mut self, rgman: Rc<RefCell<RequestGroupMan>>) {
        self.request_group_man = Some(rgman);
    }

    pub fn set_request_timeout(&mut self, timeout: Duration) {
        self.request_timeout = timeout;
    }

    /// Overrides the aggregate upload-speed check (see
    /// [`DefaultBtMessageDispatcher::upload_speed_exceeded`]).
    pub fn set_upload_speed_exceeded(&mut self, exceeded: bool) {
        self.upload_speed_exceeded = exceeded;
    }

    pub fn get_download_context(&self) -> Option<&Rc<RefCell<DownloadContext>>> {
        self.download_context.as_ref()
    }

    pub fn get_request_group_man(&self) -> Option<&Rc<RefCell<RequestGroupMan>>> {
        self.request_group_man.as_ref()
    }

    pub fn get_cuid(&self) -> i64 {
        self.cuid
    }

    /// Adds a message to the outbound queue, firing its `on_queued` hook.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::addMessageToQueue`.
    pub fn add_message_to_queue(&mut self, mut message: Box<dyn BtMessageActions>) {
        message.on_queued();
        self.message_queue.push_back(message);
    }

    /// Returns the current outbound message queue.
    pub fn get_message_queue(&self) -> &VecDeque<Box<dyn BtMessageActions>> {
        &self.message_queue
    }

    /// Drains the queue, sending each message whose upload is not held back by
    /// the upload limit.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::sendMessagesInternal`. Messages
    /// that are uploading while the upload limit is exceeded are kept and
    /// re-queued at the front.
    pub fn send_messages_internal(&mut self) {
        let mut held_back: VecDeque<Box<dyn BtMessageActions>> = VecDeque::new();
        while let Some(mut message) = self.message_queue.pop_front() {
            if message.is_uploading() && self.upload_speed_exceeded {
                held_back.push_back(message);
                continue;
            }
            message.send();
        }
        // Re-insert the held-back messages at the front, preserving order.
        let held_back: Vec<_> = held_back.into_iter().collect();
        for message in held_back.into_iter().rev() {
            self.message_queue.push_front(message);
        }
    }

    /// Fires the cancel-sending-piece event on every queued message.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::doCancelSendingPieceAction`.
    pub fn do_cancel_sending_piece_action(&mut self, index: usize, begin: i32, length: i32) {
        for message in self.message_queue.iter_mut() {
            message.on_cancel_sending_piece_event(index, begin, length);
        }
    }

    /// Re-claims blocks whose request timed out and re-requests blocks that
    /// completed while their request was outstanding.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::checkRequestSlotAndDoNecessaryThing`.
    pub fn check_request_slot_and_do_necessary_thing(&mut self) {
        let timeout = self.request_timeout;
        let mut i = 0;
        while i < self.request_slots.len() {
            let slot = Rc::clone(&self.request_slots[i]);
            let is_timeout = slot.borrow().is_timeout(timeout);
            let block_index = slot.borrow().get_block_index();
            let has_block = slot
                .borrow()
                .get_piece()
                .map(|piece| piece.borrow().has_block(block_index as i64))
                .unwrap_or(false);

            if is_timeout {
                if let Some(piece) = slot.borrow().get_piece() {
                    piece.borrow_mut().cancel_block(block_index as i64);
                }
                if let Some(peer) = self.peer.as_ref() {
                    peer.borrow_mut().snubbing_set(true);
                }
            } else if has_block {
                let (index, begin, length) = {
                    let s = slot.borrow();
                    (s.get_index(), s.get_begin(), s.get_length())
                };
                let mut created: Option<Box<dyn BtMessageActions>> = None;
                if let Some(factory) = self.message_factory.as_mut() {
                    created = Some(factory.create_cancel_message(index, begin, length));
                }
                if let Some(mut message) = created {
                    message.on_queued();
                    self.message_queue.push_back(message);
                }
            }

            if is_timeout || has_block {
                self.request_slots.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Returns the number of outstanding requests.
    pub fn count_outstanding_request(&self) -> usize {
        self.request_slots.len()
    }

    /// Returns whether a request for `block_index` of piece `index` is
    /// outstanding.
    pub fn is_outstanding_request(&self, index: usize, block_index: usize) -> bool {
        self.request_slots.iter().any(|slot| {
            let slot = slot.borrow();
            slot.get_index() == index && slot.get_block_index() == block_index
        })
    }

    /// Returns the outstanding request matching `(index, begin, length)`, if
    /// any.
    pub fn get_outstanding_request(
        &self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Option<Rc<RefCell<RequestSlot>>> {
        self.request_slots
            .iter()
            .find(|slot| {
                let slot = slot.borrow();
                slot.get_index() == index && slot.get_begin() == begin && slot.get_length() == length
            })
            .cloned()
    }

    /// Removes the outstanding request matching `slot`, re-claiming its block.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::removeOutstandingRequest` (which
    /// calls `abortOutstandingRequest` -> `Piece::cancelBlock`).
    pub fn remove_outstanding_request(&mut self, target: &Rc<RefCell<RequestSlot>>) {
        let target = target.borrow();
        for i in 0..self.request_slots.len() {
            let matches = {
                let existing = self.request_slots[i].borrow();
                existing.equals(&target)
            };
            if matches {
                let piece = self.request_slots[i].borrow().get_piece().cloned();
                let block_index = self.request_slots[i].borrow().get_block_index() as i64;
                if let Some(piece) = piece {
                    piece.borrow_mut().cancel_block(block_index);
                }
                self.request_slots.remove(i);
                break;
            }
        }
    }

    /// Adds an outstanding request.
    ///
    /// Mirrors `DefaultBtMessageDispatcher::addOutstandingRequest`.
    pub fn add_outstanding_request(&mut self, slot: Rc<RefCell<RequestSlot>>) {
        self.request_slots.push(slot);
    }

    /// Returns the outstanding request slots.
    pub fn get_request_slots(&self) -> &[Rc<RefCell<RequestSlot>>] {
        &self.request_slots
    }
}

impl Default for DefaultBtMessageDispatcher {
    fn default() -> Self {
        Self::new()
    }
}