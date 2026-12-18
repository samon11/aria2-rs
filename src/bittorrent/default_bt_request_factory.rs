//! Default BitTorrent request factory.
//!
//! Migrated from aria2 `DefaultBtRequestFactory.h` / `DefaultBtRequestFactory.cc`.
//!
//! The factory tracks the set of pieces a peer is asked to download
//! ("target pieces") and produces [`BtRequestMessage`]s for the missing blocks
//! of those pieces, either in normal mode or in end-game mode.
//!
//! The C++ collaborators (`PieceStorage`, `Peer`, `BtMessageDispatcher`,
//! `BtMessageFactory`) are expressed as the small traits below so the factory
//! can be unit-tested with mocks without pulling in the full session graph.
//! The traits are held as `Box<dyn ...>`; mocks share any state the test needs
//! to inspect through their own `Rc<RefCell<..>>` fields.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::bt_request_message::BtRequestMessage;
use crate::bittorrent::peer::Peer;
use crate::piece::Piece;

/// The subset of `DefaultBtMessageDispatcher` behaviour that the request
/// factory depends on.
///
/// Mirrors the C++ `BtMessageDispatcher` methods used by
/// `DefaultBtRequestFactory`.
pub trait BtMessageDispatcher {
    /// Aborts any outstanding request that references `piece`.
    ///
    /// Mirrors `BtMessageDispatcher::doAbortOutstandingRequestAction`.
    fn do_abort_outstanding_request_action(&mut self, piece: &Rc<RefCell<Piece>>);

    /// Returns true when a request for the given piece index / block index is
    /// already in flight.
    ///
    /// Mirrors `BtMessageDispatcher::isOutstandingRequest`.
    fn is_outstanding_request(&self, index: usize, block_index: usize) -> bool;
}

/// Creates the request messages handed back to the peer connection.
///
/// Mirrors the single `createRequestMessage` overload of the C++
/// `BtMessageFactory` that the request factory uses.
pub trait BtMessageFactory {
    /// Builds a [`BtRequestMessage`] for `block_index` of `piece`.
    fn create_request_message(
        &mut self,
        piece: &Rc<RefCell<Piece>>,
        block_index: usize,
    ) -> BtRequestMessage;
}

/// The piece-storage operation the request factory needs: cancelling the
/// piece the peer is responsible for when it stops targeting it.
///
/// Mirrors `PieceStorage::cancelPiece`.
pub trait BtPieceStorage {
    /// Cancels `piece` for the connection identified by `cuid`.
    fn cancel_piece(&mut self, piece: &Rc<RefCell<Piece>>, cuid: i64);
}

/// Default request factory.
pub struct DefaultBtRequestFactory {
    piece_storage: Option<Box<dyn BtPieceStorage>>,
    peer: Option<Rc<RefCell<Peer>>>,
    dispatcher: Option<Box<dyn BtMessageDispatcher>>,
    message_factory: Option<Box<dyn BtMessageFactory>>,
    pieces: Vec<Rc<RefCell<Piece>>>,
    cuid: i64,
}

impl DefaultBtRequestFactory {
    /// Creates an empty factory with no collaborators wired in.
    pub fn new() -> Self {
        Self {
            piece_storage: None,
            peer: None,
            dispatcher: None,
            message_factory: None,
            pieces: Vec::new(),
            cuid: 0,
        }
    }

    /// Injects the piece storage used to cancel pieces.
    pub fn set_piece_storage(&mut self, piece_storage: Box<dyn BtPieceStorage>) {
        self.piece_storage = Some(piece_storage);
    }

    /// Injects the peer this factory belongs to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Injects the message dispatcher used to abort outstanding requests.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Box<dyn BtMessageDispatcher>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Injects the message factory used to build request messages.
    pub fn set_bt_message_factory(&mut self, factory: Box<dyn BtMessageFactory>) {
        self.message_factory = Some(factory);
    }

    /// Sets the connection id used when cancelling pieces.
    pub fn set_cuid(&mut self, cuid: i64) {
        self.cuid = cuid;
    }

    /// Adds `piece` to the target set.
    ///
    /// Mirrors `DefaultBtRequestFactory::addTargetPiece`.
    pub fn add_target_piece(&mut self, piece: Rc<RefCell<Piece>>) {
        self.pieces.push(piece);
    }

    /// Removes `piece` from the target set, aborting its outstanding requests
    /// and cancelling it in piece storage.
    ///
    /// Mirrors `DefaultBtRequestFactory::removeTargetPiece`.
    pub fn remove_target_piece(&mut self, piece: &Rc<RefCell<Piece>>) {
        let target_index = piece.borrow().get_index();
        self.pieces
            .retain(|p| p.borrow().get_index() != target_index);
        if let Some(dispatcher) = self.dispatcher.as_mut() {
            dispatcher.do_abort_outstanding_request_action(piece);
        }
        if let Some(piece_storage) = self.piece_storage.as_mut() {
            piece_storage.cancel_piece(piece, self.cuid);
        }
    }

    /// Removes every target piece, aborting and cancelling each one.
    ///
    /// Mirrors `DefaultBtRequestFactory::removeAllTargetPiece`.
    pub fn remove_all_target_piece(&mut self) {
        let cuid = self.cuid;
        for piece in self.pieces.iter() {
            if let Some(dispatcher) = self.dispatcher.as_mut() {
                dispatcher.do_abort_outstanding_request_action(piece);
            }
            if let Some(piece_storage) = self.piece_storage.as_mut() {
                piece_storage.cancel_piece(piece, cuid);
            }
        }
        self.pieces.clear();
    }

    /// Returns the number of target pieces.
    ///
    /// Mirrors `DefaultBtRequestFactory::countTargetPiece`.
    pub fn count_target_piece(&self) -> usize {
        self.pieces.len()
    }

    /// Returns the total number of missing blocks across all target pieces.
    ///
    /// Mirrors `DefaultBtRequestFactory::countMissingBlock`.
    pub fn count_missing_block(&self) -> i64 {
        self.pieces
            .iter()
            .map(|piece| piece.borrow().count_missing_block())
            .sum()
    }

    /// Drops target pieces that have already been fully downloaded, aborting
    /// their outstanding requests.
    ///
    /// Mirrors `DefaultBtRequestFactory::removeCompletedPiece`.
    pub fn remove_completed_piece(&mut self) {
        if let Some(dispatcher) = self.dispatcher.as_mut() {
            for piece in self.pieces.iter() {
                if piece.borrow().piece_complete() {
                    dispatcher.do_abort_outstanding_request_action(piece);
                }
            }
        }
        self.pieces.retain(|piece| !piece.borrow().piece_complete());
    }

    /// Removes target pieces the peer is no longer allowed to request (fast
    /// extension), cancelling each one.
    ///
    /// Mirrors `DefaultBtRequestFactory::doChokedAction`.
    pub fn do_chooked_action(&mut self) {
        let peer = self.peer.clone();
        let cuid = self.cuid;
        // Take the piece storage out so the retain closure does not borrow a
        // second field of `self` while `self.pieces` is mutably borrowed.
        let mut piece_storage = self.piece_storage.take();
        if let (Some(peer), Some(piece_storage)) = (peer, piece_storage.as_mut()) {
            self.pieces.retain(|piece| {
                let index = piece.borrow().get_index();
                if peer.borrow().is_in_peer_allowed_index_set(index) {
                    true
                } else {
                    piece_storage.cancel_piece(piece, cuid);
                    false
                }
            });
        }
        self.piece_storage = piece_storage;
    }

    /// Builds up to `max` request messages.
    ///
    /// Mirrors `DefaultBtRequestFactory::createRequestMessages`. When
    /// `end_game` is true the end-game strategy is used instead.
    pub fn create_request_messages(&mut self, max: usize, end_game: bool) -> Vec<BtRequestMessage> {
        if end_game {
            return self.create_request_messages_on_end_game(max);
        }
        let mut requests = Vec::new();
        let mut getnum = max;
        for piece in self.pieces.iter() {
            if getnum == 0 {
                break;
            }
            // take_missing_unused_block_indices marks the returned blocks used,
            // so a later call will not request them again.
            let block_indices = piece
                .borrow_mut()
                .take_missing_unused_block_indices(getnum);
            if block_indices.is_empty() {
                continue;
            }
            getnum = getnum.saturating_sub(block_indices.len());
            for block_index in block_indices {
                if let Some(factory) = self.message_factory.as_mut() {
                    let message = factory.create_request_message(piece, block_index as usize);
                    requests.push(message);
                }
            }
        }
        requests
    }

    fn create_request_messages_on_end_game(&mut self, max: usize) -> Vec<BtRequestMessage> {
        let mut requests = Vec::new();
        for piece in self.pieces.iter() {
            if requests.len() >= max {
                break;
            }
            let missing = piece.borrow().get_all_missing_block_indices();
            for block_index in missing {
                if requests.len() >= max {
                    break;
                }
                let index = piece.borrow().get_index() as usize;
                let outstanding = match self.dispatcher.as_ref() {
                    Some(dispatcher) => {
                        dispatcher.is_outstanding_request(index, block_index as usize)
                    }
                    None => false,
                };
                if !outstanding {
                    if let Some(factory) = self.message_factory.as_mut() {
                        let message =
                            factory.create_request_message(piece, block_index as usize);
                        requests.push(message);
                    }
                }
            }
        }
        requests
    }

    /// Returns the target piece indices in insertion order.
    ///
    /// Mirrors `DefaultBtRequestFactory::getTargetPieceIndexes`.
    pub fn get_target_piece_indexes(&self) -> Vec<i64> {
        self.pieces
            .iter()
            .map(|piece| piece.borrow().get_index())
            .collect()
    }

    /// Returns the target pieces in insertion order.
    ///
    /// Mirrors the `getTargetPieces` accessor (the C++ returns the deque by
    /// reference; here a shared slice is exposed).
    pub fn get_target_pieces(&self) -> &[Rc<RefCell<Piece>>] {
        &self.pieces
    }
}

impl Default for DefaultBtRequestFactory {
    fn default() -> Self {
        Self::new()
    }
}