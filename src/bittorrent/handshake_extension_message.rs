//! BitTorrent extension handshake message.
//!
//! This is the BEP 10 extension handshake carried as extension message ID 0.
//! Peer and download-context interactions are expressed as local traits so the
//! message can be exercised without depending on the broader session graph.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bittorrent::bencode::{decode, Bencode};
use crate::bittorrent::bt_extended_message::ExtensionMessage;
use crate::bittorrent::extension_message_registry::{
    self, ExtensionMessageRegistry, MAX_EXTENSION,
};

/// The subset of peer state modified by an extension handshake.
pub trait HandshakePeer {
    /// Sets the peer TCP port.
    fn set_port(&mut self, port: u16);
    /// Records an extension message ID.
    fn set_extension(&mut self, key: i32, id: u8);
    /// Returns a recorded extension message ID.
    fn get_extension_message_id(&self, key: i32) -> u8;
    /// Returns true when the peer has all metadata.
    fn is_seeder(&self) -> bool;
    /// Marks or unmarks the peer as a seeder.
    fn set_seeder(&mut self, seeder: bool);
    /// Rebuilds session state for the authoritative metadata size.
    fn reconfigure_session_resource(&mut self, piece_length: u64, total_length: u64);
}

/// The subset of download-context state modified by an extension handshake.
pub trait HandshakeDownloadContext {
    /// Returns the raw metadata, if any.
    fn metadata(&self) -> Vec<u8>;
    /// Returns the announced metadata size.
    fn metadata_size(&self) -> usize;
    /// Sets the announced metadata size.
    fn set_metadata_size(&mut self, size: usize);
    /// Sets the first file length to the metadata size.
    fn set_first_file_length(&mut self, size: usize);
    /// Returns the piece length.
    fn piece_length(&self) -> u64;
    /// Returns the total length.
    fn total_length(&self) -> u64;
    /// Sets the total length.
    fn set_total_length(&mut self, length: u64);
    /// Returns whether the total length is known.
    fn knows_total_length(&self) -> bool;
    /// Marks the total length as known.
    fn mark_total_length_known(&mut self);
    /// Initializes piece storage for metadata transfer.
    fn init_piece_storage(&mut self);
    /// Enters end-game mode so metadata is fetched quickly.
    fn enter_end_game(&mut self);
}

/// The BEP 10 extension handshake message.
#[derive(Clone, Default)]
pub struct HandshakeExtensionMessage {
    client_version: String,
    tcp_port: u16,
    metadata_size: usize,
    extreg: ExtensionMessageRegistry,
    peer: Option<Rc<RefCell<dyn HandshakePeer>>>,
    download_context: Option<Rc<RefCell<dyn HandshakeDownloadContext>>>,
}

impl std::fmt::Debug for HandshakeExtensionMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HandshakeExtensionMessage")
            .field("client_version", &self.client_version)
            .field("tcp_port", &self.tcp_port)
            .field("metadata_size", &self.metadata_size)
            .field("extreg", &self.extreg)
            .field("peer", &self.peer.is_some())
            .field("download_context", &self.download_context.is_some())
            .finish()
    }
}

impl HandshakeExtensionMessage {
    /// The canonical extension name.
    pub const EXTENSION_NAME: &'static str = "handshake";
    /// Maximum accepted metadata size: 8 MiB.
    pub const MAX_METADATA_SIZE: usize = 8 * 1024 * 1024;

    /// Creates an empty handshake message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the client version string.
    pub fn get_client_version(&self) -> &str {
        &self.client_version
    }

    /// Sets the client version string.
    pub fn set_client_version(&mut self, version: &str) {
        self.client_version = version.to_string();
    }

    /// Returns the TCP port.
    pub fn get_tcp_port(&self) -> u16 {
        self.tcp_port
    }

    /// Sets the TCP port.
    pub fn set_tcp_port(&mut self, port: u16) {
        self.tcp_port = port;
    }

    /// Returns the metadata size.
    pub fn get_metadata_size(&self) -> usize {
        self.metadata_size
    }

    /// Sets the metadata size.
    pub fn set_metadata_size(&mut self, size: usize) {
        self.metadata_size = size;
    }

    /// Records an extension message ID.
    pub fn set_extension(&mut self, key: i32, id: u8) {
        self.extreg.set_extension_message_id(key, id);
    }

    /// Returns an extension message ID.
    pub fn get_extension_message_id(&self, key: i32) -> u8 {
        self.extreg.get_extension_message_id(key)
    }

    /// Returns the internal extension registry.
    pub fn extension_registry(&self) -> &ExtensionMessageRegistry {
        &self.extreg
    }

    /// Injects the peer used by [`HandshakeExtensionMessage::do_received_action`].
    pub fn set_peer(&mut self, peer: Rc<RefCell<dyn HandshakePeer>>) {
        self.peer = Some(peer);
    }

    /// Injects the download context used by the received action.
    pub fn set_download_context(
        &mut self,
        download_context: Rc<RefCell<dyn HandshakeDownloadContext>>,
    ) {
        self.download_context = Some(download_context);
    }

    /// Parses the payload following the leading extension message ID byte.
    ///
    /// The leading ID is expected to be 0, but is intentionally ignored here
    /// just as the C++ implementation does.
    pub fn create(data: &[u8]) -> Result<Self, String> {
        if data.is_empty() {
            return Err("handshake payload is too small".to_string());
        }
        let decoded = decode(&data[1..])?;
        if decoded.as_dict().is_none() {
            return Err("unexpected payload format for extended message handshake".to_string());
        }

        let mut msg = Self::new();
        if let Some(Bencode::Integer(value)) = decoded.get(b"p") {
            if *value > 0 && *value < u64::from(u16::MAX) as i64 {
                msg.tcp_port = *value as u16;
            }
        }
        if let Some(Bencode::ByteArray(value)) = decoded.get(b"v") {
            msg.client_version = String::from_utf8_lossy(value).into_owned();
        }
        if let Some(extensions) = decoded.get(b"m").and_then(Bencode::as_dict) {
            for (name, value) in extensions {
                let id = match value {
                    Bencode::Integer(id) => {
                        if *id < 0 || *id > i64::from(u8::MAX) {
                            continue;
                        }
                        *id as u8
                    }
                    _ => continue,
                };
                let key = extension_message_registry::key_bt_extension(
                    &String::from_utf8_lossy(name),
                );
                if key != MAX_EXTENSION {
                    msg.set_extension(key, id);
                }
            }
        }
        if let Some(Bencode::Integer(size)) = decoded.get(b"metadata_size") {
            if *size < 0 {
                return Err(format!("negative metadataSize {} was received", size));
            }
            if *size > 0 && (*size as usize) <= Self::MAX_METADATA_SIZE {
                msg.metadata_size = *size as usize;
            }
        }
        Ok(msg)
    }

    /// Encodes this message as a Bencode dictionary.
    pub fn get_payload_string(&self) -> String {
        String::from_utf8_lossy(&self.get_payload()).into_owned()
    }
}

impl ExtensionMessage for HandshakeExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        0
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        if !self.client_version.is_empty() {
            dict.insert(
                b"v".to_vec(),
                Bencode::ByteArray(self.client_version.as_bytes().to_vec()),
            );
        }
        if self.tcp_port > 0 {
            dict.insert(b"p".to_vec(), Bencode::Integer(i64::from(self.tcp_port)));
        }

        let mut extensions = BTreeMap::new();
        for key in 0..MAX_EXTENSION {
            let id = self.extreg.get_extension_message_id(key);
            if id != 0 {
                if let Some(name) = extension_message_registry::str_bt_extension(key) {
                    extensions.insert(name.as_bytes().to_vec(), Bencode::Integer(i64::from(id)));
                }
            }
        }
        dict.insert(b"m".to_vec(), Bencode::Dict(extensions));
        if self.metadata_size != 0 {
            dict.insert(
                b"metadata_size".to_vec(),
                Bencode::Integer(self.metadata_size as i64),
            );
        }
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        if self.tcp_port > 0 {
            if let Some(peer) = &self.peer {
                peer.borrow_mut().set_port(self.tcp_port);
            }
        }
        for key in 0..MAX_EXTENSION {
            let id = self.extreg.get_extension_message_id(key);
            if id != 0 {
                if let Some(peer) = &self.peer {
                    peer.borrow_mut().set_extension(key, id);
                }
            }
        }

        let Some(download_context) = &self.download_context else {
            return Err("handshake message has no download context".to_string());
        };
        let metadata_empty = download_context.borrow().metadata().is_empty();
        if !metadata_empty {
            return Ok(());
        }

        let peer = self
            .peer
            .as_ref()
            .ok_or_else(|| "handshake message has no peer".to_string())?;
        if peer.borrow().get_extension_message_id(
            extension_message_registry::UT_METADATA,
        ) == 0
        {
            return Err("peer doesn't support ut_metadata extension. Goodbye.".to_string());
        }
        if self.metadata_size == 0 {
            return Err(
                "peer didn't provide metadata_size. It seems that it doesn't have whole metadata."
                    .to_string(),
            );
        }

        {
            let mut context = download_context.borrow_mut();
            let existing_size = context.metadata_size();
            if existing_size != 0 {
                if existing_size != self.metadata_size {
                    return Err("wrong metadata_size. Which one is correct!?".to_string());
                }
            } else {
                context.set_metadata_size(self.metadata_size);
                context.set_first_file_length(self.metadata_size);
                context.set_total_length(self.metadata_size as u64);
                context.mark_total_length_known();
                context.init_piece_storage();
                context.enter_end_game();
            }
            let piece_length = context.piece_length();
            let total_length = context.total_length();
            drop(context);
            peer.borrow_mut().reconfigure_session_resource(piece_length, total_length);
            peer.borrow_mut().set_seeder(true);
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        let mut result = format!(
            "{} client={}, tcpPort={}, metadataSize={}",
            Self::EXTENSION_NAME,
            self.client_version,
            self.tcp_port,
            self.metadata_size
        );
        for key in 0..MAX_EXTENSION {
            let id = self.extreg.get_extension_message_id(key);
            if id != 0 {
                if let Some(name) = extension_message_registry::str_bt_extension(key) {
                    result.push_str(&format!(", {}={}", name, id));
                }
            }
        }
        result
    }
}

impl HandshakeExtensionMessage {
    /// Convenience alias matching the C++ `getExtensionName` API.
    pub fn get_extension_name(&self) -> &'static str {
        Self::EXTENSION_NAME
    }
}