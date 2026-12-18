//! ut_metadata data extension message.
//!
//! Migrated from aria2 `UTMetadataDataExtensionMessage.h` /
//! `UTMetadataDataExtensionMessage.cc`.
//!
//! Carries one piece of the torrent metadata (msg_type 1). When received,
//! the piece is written into the metadata file at its offset; once the
//! download is complete the assembled metadata is verified against the
//! expected info hash.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use sha1::{Digest, Sha1};

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::bt_extended_message::ExtensionMessage;
use crate::bittorrent::helper;
use crate::bittorrent::ut_metadata_request_extension_message::METADATA_PIECE_SIZE;
use crate::bittorrent::ut_metadata_request_tracker::UTMetadataRequestTracker;
use crate::download_context::DownloadContext;

/// The canonical extension name.
pub const EXTENSION_NAME: &str = "ut_metadata";

/// The piece-storage operations the data message needs.
///
/// Mirrors the C++ `PieceStorage` calls made from
/// `UTMetadataDataExtensionMessage::doReceivedAction`: writing through the
/// disk adaptor, completing pieces and (on hash mismatch) marking pieces
/// missing again.
pub trait MetadataDataPieceStorage {
    /// Writes `data` at `offset` through the disk adaptor.
    ///
    /// Mirrors `PieceStorage::getDiskAdaptor()->writeData`.
    fn write_data(&mut self, data: &[u8], offset: i64) -> Result<(), String>;

    /// Completes the piece at `index`.
    ///
    /// Mirrors `PieceStorage::completePiece(getPiece(index))`.
    fn complete_piece(&mut self, index: u32);

    /// Returns true when every piece has been received.
    ///
    /// Mirrors `PieceStorage::downloadFinished`.
    fn download_finished(&self) -> bool;

    /// Marks the piece at `index` as missing again.
    ///
    /// Mirrors `PieceStorage::markPieceMissing`.
    fn mark_piece_missing(&mut self, index: u32);

    /// Returns the whole metadata file content.
    ///
    /// Mirrors `util::toString(pieceStorage->getDiskAdaptor())`.
    fn read_metadata(&self) -> Vec<u8>;
}

/// ut_metadata data extension message (msg_type 1).
pub struct UTMetadataDataExtensionMessage {
    extension_message_id: u8,
    index: u32,
    total_size: usize,
    data: Vec<u8>,
    dctx: Option<Rc<RefCell<DownloadContext>>>,
    piece_storage: Option<Rc<RefCell<dyn MetadataDataPieceStorage>>>,
    tracker: Option<Rc<RefCell<UTMetadataRequestTracker>>>,
}

impl std::fmt::Debug for UTMetadataDataExtensionMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UTMetadataDataExtensionMessage")
            .field("extension_message_id", &self.extension_message_id)
            .field("index", &self.index)
            .field("total_size", &self.total_size)
            .field("data_len", &self.data.len())
            .finish()
    }
}

impl UTMetadataDataExtensionMessage {
    /// Creates a data message for the given extension message ID.
    pub fn new(extension_message_id: u8) -> Self {
        Self {
            extension_message_id,
            index: 0,
            total_size: 0,
            data: Vec::new(),
            dctx: None,
            piece_storage: None,
            tracker: None,
        }
    }

    /// Returns the canonical extension name.
    pub fn get_extension_name(&self) -> &'static str {
        EXTENSION_NAME
    }

    /// Returns the metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.index
    }

    /// Sets the metadata piece index.
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }

    /// Sets the total metadata size.
    pub fn set_total_size(&mut self, total_size: usize) {
        self.total_size = total_size;
    }

    /// Returns the total metadata size.
    pub fn get_total_size(&self) -> usize {
        self.total_size
    }

    /// Sets the metadata piece payload.
    pub fn set_data(&mut self, data: Vec<u8>) {
        self.data = data;
    }

    /// Returns the metadata piece payload.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Injects the download context used for info-hash verification.
    pub fn set_download_context(&mut self, dctx: Rc<RefCell<DownloadContext>>) {
        self.dctx = Some(dctx);
    }

    /// Injects the piece storage that receives the piece.
    pub fn set_piece_storage(
        &mut self,
        piece_storage: Rc<RefCell<dyn MetadataDataPieceStorage>>,
    ) {
        self.piece_storage = Some(piece_storage);
    }

    /// Injects the tracker this piece was requested through.
    pub fn set_ut_metadata_request_tracker(
        &mut self,
        tracker: Rc<RefCell<UTMetadataRequestTracker>>,
    ) {
        self.tracker = Some(tracker);
    }
}

impl ExtensionMessage for UTMetadataDataExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(1));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.index as i64));
        dict.insert(
            b"total_size".to_vec(),
            Bencode::Integer(self.total_size as i64),
        );
        let mut payload = Bencode::Dict(dict).encode();
        payload.extend_from_slice(&self.data);
        payload
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        let Some(tracker) = &self.tracker else {
            return Err("ut_metadata data message has no tracker".to_string());
        };
        if !tracker.borrow().tracks(self.index as usize) {
            // Not tracked: ignore, as in C++.
            return Ok(());
        }
        tracker.borrow_mut().remove(self.index as usize);

        let Some(piece_storage) = &self.piece_storage else {
            return Err("ut_metadata data message has no piece storage".to_string());
        };
        piece_storage
            .borrow_mut()
            .write_data(&self.data, self.index as i64 * METADATA_PIECE_SIZE as i64)?;
        piece_storage.borrow_mut().complete_piece(self.index);

        if piece_storage.borrow().download_finished() {
            let metadata = piece_storage.borrow().read_metadata();
            let mut hasher = Sha1::new();
            hasher.update(&metadata);
            let info_hash: [u8; 20] = hasher.finalize().into();

            let expected = match &self.dctx {
                Some(dctx) => helper::get_torrent_attrs(&dctx.borrow()).info_hash,
                None => Vec::new(),
            };
            if info_hash.as_slice() == expected.as_slice() {
                // Got ut_metadata.
                return Ok(());
            }

            // Got wrong ut_metadata: mark every piece missing again and
            // abort, as in C++.
            if let Some(dctx) = &self.dctx {
                let num_pieces = dctx.borrow().get_num_pieces();
                for i in 0..num_pieces {
                    piece_storage.borrow_mut().mark_piece_missing(i as u32);
                }
            }
            return Err("Got wrong ut_metadata".to_string());
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata data piece={}", self.index)
    }
}