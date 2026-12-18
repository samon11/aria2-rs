//! ut_metadata reject extension message.
//!
//! Migrated from aria2 `UTMetadataRejectExtensionMessage.h` /
//! `UTMetadataRejectExtensionMessage.cc`.
//!
//! Sent when the local side cannot fulfill a metadata piece request (msg_type
//! 2). When such a message is received from the remote peer, the download is
//! aborted because the peer cannot offer the metadata.

use std::collections::BTreeMap;

use crate::bittorrent::bencode::Bencode;
use crate::bittorrent::bt_extended_message::ExtensionMessage;

/// The canonical extension name.
pub const EXTENSION_NAME: &str = "ut_metadata";

/// ut_metadata reject extension message (msg_type 2).
#[derive(Debug, Clone, Default)]
pub struct UTMetadataRejectExtensionMessage {
    extension_message_id: u8,
    index: u32,
}

impl UTMetadataRejectExtensionMessage {
    /// Creates a reject message for the given extension message ID.
    pub fn new(extension_message_id: u8) -> Self {
        Self {
            extension_message_id,
            index: 0,
        }
    }

    /// Returns the canonical extension name.
    pub fn get_extension_name(&self) -> &'static str {
        EXTENSION_NAME
    }

    /// Returns the rejected metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.index
    }

    /// Sets the rejected metadata piece index.
    pub fn set_index(&mut self, index: u32) {
        self.index = index;
    }
}

impl ExtensionMessage for UTMetadataRejectExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(2));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.index as i64));
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        Err("Drop connection because peer didn't offer metadata.".to_string())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata reject piece={}", self.index)
    }
}