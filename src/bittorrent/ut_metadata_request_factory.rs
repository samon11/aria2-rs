//! ut_metadata request factory.
//!
//! Migrated from aria2 `UTMetadataRequestFactory.h` /
//! `UTMetadataRequestFactory.cc`.
//!
//! Creates [`UTMetadataRequestExtensionMessage`]s for the missing metadata
//! pieces, at most one outstanding request at a time (tracked by
//! [`UTMetadataRequestTracker`]), and remembers each dispatched index.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::bt_extended_message::ExtensionMessage;
use crate::bittorrent::extension_message_registry::UT_METADATA;
use crate::bittorrent::ut_metadata_request_extension_message::{
    BtExtendedMessageFactory, BtMessageDispatcher, MetadataPeer,
    UTMetadataRequestExtensionMessage,
};
use crate::bittorrent::ut_metadata_request_tracker::UTMetadataRequestTracker;
use crate::download_context::DownloadContext;
use crate::piece::Piece;

/// The piece-storage operation the factory needs.
///
/// Mirrors the C++ `PieceStorage::getMissingPiece(peer, metadataRequests,
/// cuid)`: returns the first piece whose index is not in
/// `excluded_indexes`, or `None` when no piece is available.
pub trait MetadataRequestPieceStorage {
    /// Returns a missing piece, skipping `excluded_indexes`.
    fn get_missing_piece(
        &mut self,
        excluded_indexes: &[usize],
        cuid: i64,
    ) -> Option<Piece>;
}

/// Factory for ut_metadata request extension messages.
pub struct UTMetadataRequestFactory {
    dctx: Option<Rc<RefCell<DownloadContext>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
    message_factory: Option<Rc<dyn BtExtendedMessageFactory>>,
    tracker: Option<Rc<RefCell<UTMetadataRequestTracker>>>,
    peer: Option<Rc<RefCell<dyn MetadataPeer>>>,
    cuid: i64,
}

impl std::fmt::Debug for UTMetadataRequestFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UTMetadataRequestFactory")
            .field("cuid", &self.cuid)
            .finish()
    }
}

impl UTMetadataRequestFactory {
    /// Creates an empty factory.
    pub fn new() -> Self {
        Self {
            dctx: None,
            dispatcher: None,
            message_factory: None,
            tracker: None,
            peer: None,
            cuid: 0,
        }
    }

    /// Injects the download context handed to each request message.
    pub fn set_download_context(&mut self, dctx: Rc<RefCell<DownloadContext>>) {
        self.dctx = Some(dctx);
    }

    /// Injects the dispatcher handed to each request message.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Injects the message factory used to wrap request messages.
    pub fn set_bt_message_factory(&mut self, message_factory: Rc<dyn BtExtendedMessageFactory>) {
        self.message_factory = Some(message_factory);
    }

    /// Injects the tracker that records dispatched request indexes.
    pub fn set_ut_metadata_request_tracker(
        &mut self,
        tracker: Rc<RefCell<UTMetadataRequestTracker>>,
    ) {
        self.tracker = Some(tracker);
    }

    /// Injects the peer these requests belong to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<dyn MetadataPeer>>) {
        self.peer = Some(peer);
    }

    /// Sets the connection id used when looking up missing pieces.
    pub fn set_cuid(&mut self, cuid: i64) {
        self.cuid = cuid;
    }

    /// Builds up to `num` request messages for missing metadata pieces.
    ///
    /// Mirrors the C++ `create`: for each piece, a
    /// `UTMetadataRequestExtensionMessage` is created and wrapped by the
    /// message factory, and the piece index is added to the tracker.
    pub fn create(
        &mut self,
        num: usize,
        piece_storage: &mut dyn MetadataRequestPieceStorage,
    ) -> Result<Vec<Box<dyn ExtensionMessage>>, String> {
        let mut msgs: Vec<Box<dyn ExtensionMessage>> = Vec::new();
        let mut num = num;
        while num > 0 {
            let metadata_requests = match &self.tracker {
                Some(tracker) => tracker.borrow().get_all_tracked_index(),
                None => Vec::new(),
            };
            let Some(piece) = piece_storage.get_missing_piece(&metadata_requests, self.cuid)
            else {
                // No ut_metadata piece is available to download.
                break;
            };
            num -= 1;
            let index = piece.get_index() as u32;

            let id = match &self.peer {
                Some(peer) => peer.borrow().get_extension_message_id(UT_METADATA),
                None => 0,
            };
            let mut m = UTMetadataRequestExtensionMessage::new(id);
            m.set_index(index);
            if let Some(dctx) = &self.dctx {
                m.set_download_context(Rc::clone(dctx));
            }
            if let Some(dispatcher) = &self.dispatcher {
                m.set_bt_message_dispatcher(Rc::clone(dispatcher));
            }
            if let Some(message_factory) = &self.message_factory {
                m.set_bt_message_factory(Rc::clone(message_factory));
            }
            if let Some(peer) = &self.peer {
                m.set_peer(Rc::clone(peer));
            }

            let message: Box<dyn ExtensionMessage> = match &self.message_factory {
                Some(factory) => {
                    factory.create_bt_extended_message(Box::new(m))
                }
                None => Box::new(m),
            };
            if let Some(tracker) = &self.tracker {
                tracker.borrow_mut().add(index as usize);
            }
            msgs.push(message);
        }
        Ok(msgs)
    }
}

impl Default for UTMetadataRequestFactory {
    fn default() -> Self {
        Self::new()
    }
}