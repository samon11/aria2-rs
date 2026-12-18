//! ut_metadata request extension message.
//!
//! Migrated from aria2 `UTMetadataRequestExtensionMessage.h` /
//! `UTMetadataRequestExtensionMessage.cc`.
//!
//! When a remote peer requests a metadata piece (msg_type 0) this message
//! answers with either a reject message (metadata not available) or a data
//! message carrying the requested slice of the local metadata.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::bt_extended_message::ExtensionMessage;
use crate::bittorrent::extension_message_registry::UT_METADATA;
use crate::bittorrent::helper;
use crate::bittorrent::ut_metadata_data_extension_message::UTMetadataDataExtensionMessage;
use crate::bittorrent::ut_metadata_reject_extension_message::UTMetadataRejectExtensionMessage;
use crate::download_context::DownloadContext;

/// The size of one ut_metadata piece.
///
/// Mirrors the C++ `METADATA_PIECE_SIZE` (BtConstants.h).
pub const METADATA_PIECE_SIZE: usize = 16 * 1024;

/// The canonical extension name.
pub const EXTENSION_NAME: &str = "ut_metadata";

/// The subset of peer state the request message needs.
pub trait MetadataPeer {
    /// Returns the peer-assigned extension message ID for `key`.
    fn get_extension_message_id(&self, key: i32) -> u8;
}

/// The subset of dispatcher behaviour the request message needs.
pub trait BtMessageDispatcher {
    /// Adds a message to the outgoing queue.
    fn add_message_to_queue(&mut self, message: Box<dyn ExtensionMessage>);
}

/// Wraps extension messages before they are queued, mirroring the C++
/// `WrapExtBtMessageFactory::createBtExtendedMessage`.
pub trait BtExtendedMessageFactory {
    /// Wraps `extension_message` for transmission.
    fn create_bt_extended_message(
        &self,
        extension_message: Box<dyn ExtensionMessage>,
    ) -> Box<dyn ExtensionMessage>;
}

/// ut_metadata request extension message (msg_type 0).
pub struct UTMetadataRequestExtensionMessage {
    extension_message_id: u8,
    index: u32,
    dctx: Option<Rc<RefCell<DownloadContext>>>,
    peer: Option<Rc<RefCell<dyn MetadataPeer>>>,
    dispatcher: Option<Rc<RefCell<dyn BtMessageDispatcher>>>,
    message_factory: Option<Rc<dyn BtExtendedMessageFactory>>,
}

impl std::fmt::Debug for UTMetadataRequestExtensionMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UTMetadataRequestExtensionMessage")
            .field("extension_message_id", &self.extension_message_id)
            .field("index", &self.index)
            .finish()
    }
}

impl UTMetadataRequestExtensionMessage {
    /// Creates a request message for the given extension message ID.
    pub fn new(extension_message_id: u8) -> Self {
        Self {
            extension_message_id,
            index: 0,
            dctx: None,
            peer: None,
            dispatcher: None,
            message_factory: None,
        }
    }

    /// Returns the canonical extension name.
    pub fn get_extension_name(&self) -> &'static str {
        EXTENSION_NAME
    }

    /// Returns the requested metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.index
    }

    /// Sets the requested metadata piece index.
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }

    /// Injects the download context used to look up the local metadata.
    pub fn set_download_context(&mut self, dctx: Rc<RefCell<DownloadContext>>) {
        self.dctx = Some(dctx);
    }

    /// Injects the peer this message belongs to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<dyn MetadataPeer>>) {
        self.peer = Some(peer);
    }

    /// Injects the dispatcher that receives the response message.
    pub fn set_bt_message_dispatcher(&mut self, dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>) {
        self.dispatcher = Some(dispatcher);
    }

    /// Injects the factory that wraps the response message.
    pub fn set_bt_message_factory(&mut self, message_factory: Rc<dyn BtExtendedMessageFactory>) {
        self.message_factory = Some(message_factory);
    }

    fn dispatch(&self, message: Box<dyn ExtensionMessage>) {
        let message = match &self.message_factory {
            Some(factory) => factory.create_bt_extended_message(message),
            None => message,
        };
        if let Some(dispatcher) = &self.dispatcher {
            dispatcher.borrow_mut().add_message_to_queue(message);
        }
    }
}

impl ExtensionMessage for UTMetadataRequestExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(0));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.index as i64));
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        let Some(dctx) = &self.dctx else {
            return Err("ut_metadata request message has no download context".to_string());
        };
        let attrs = helper::get_torrent_attrs(&dctx.borrow());
        let id = match &self.peer {
            Some(peer) => peer.borrow().get_extension_message_id(UT_METADATA),
            None => 0,
        };

        if attrs.metadata.is_empty() {
            let mut m = UTMetadataRejectExtensionMessage::new(id);
            m.set_index(self.index);
            self.dispatch(Box::new(m));
        } else if (self.index as usize) * METADATA_PIECE_SIZE < attrs.metadata_size {
            let mut m = UTMetadataDataExtensionMessage::new(id);
            m.set_index(self.index);
            m.set_total_size(attrs.metadata_size);
            let begin = self.index as usize * METADATA_PIECE_SIZE;
            let end = std::cmp::min(
                (self.index as usize + 1) * METADATA_PIECE_SIZE,
                attrs.metadata.len(),
            );
            m.set_data(attrs.metadata[begin..end].to_vec());
            self.dispatch(Box::new(m));
        } else {
            return Err(format!(
                "Metadata piece index is too big. piece={}",
                self.index
            ));
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata request piece={}", self.index)
    }
}