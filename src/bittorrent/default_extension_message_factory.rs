//! Default factory for BitTorrent extension messages.
//!
//! The factory dispatches on the first payload byte, which is the peer-assigned
//! extension message ID. ID 0 is the BEP 10 handshake; other IDs are resolved
//! through [`ExtensionMessageRegistry`].

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bittorrent::bencode::{decode, Bencode};
use crate::bittorrent::bt_extended_message::{ExtensionMessage, ExtensionMessageFactory};
use crate::bittorrent::extension_message_registry::{
    ExtensionMessageRegistry, UT_METADATA, UT_PEX,
};
use crate::bittorrent::handshake_extension_message::{
    HandshakeDownloadContext, HandshakeExtensionMessage, HandshakePeer,
};

/// A compact peer entry used by the peer-exchange message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactPeer {
    /// IPv4 address in dotted-quad form.
    pub address: String,
    /// Peer port.
    pub port: u16,
    /// True when the peer is a seeder.
    pub seeder: bool,
}

/// Parses a compact IPv4 peer list.
pub fn parse_compact_ipv4_peers(data: &[u8], flags: Option<&[u8]>) -> Vec<CompactPeer> {
    data.chunks(6)
        .enumerate()
        .filter_map(|(index, chunk)| {
            if chunk.len() != 6 {
                return None;
            }
            let seeder = flags
                .and_then(|values| values.get(index))
                .map(|value| value & 0x02 != 0)
                .unwrap_or(false);
            Some(CompactPeer {
                address: format!("{}.{}.{}.{}", chunk[0], chunk[1], chunk[2], chunk[3]),
                port: u16::from_be_bytes([chunk[4], chunk[5]]),
                seeder,
            })
        })
        .collect()
}

/// Encodes compact IPv4 peers.
pub fn encode_compact_ipv4_peers(peers: &[CompactPeer]) -> (Vec<u8>, Vec<u8>) {
    let mut addresses = Vec::with_capacity(peers.len() * 6);
    let mut flags = Vec::with_capacity(peers.len());
    for peer in peers {
        let mut octets = [0u8; 4];
        for (index, part) in peer.address.split('.').enumerate() {
            octets[index] = part.parse().unwrap_or(0);
        }
        addresses.extend_from_slice(&octets);
        addresses.extend_from_slice(&peer.port.to_be_bytes());
        flags.push(if peer.seeder { 0x02 } else { 0x00 });
    }
    (addresses, flags)
}

/// uTorrent Peer Exchange extension message.
#[derive(Clone, Default)]
pub struct UTPexExtensionMessage {
    extension_message_id: u8,
    fresh_peers: Vec<CompactPeer>,
    dropped_peers: Vec<CompactPeer>,
    peer_storage: Option<Rc<RefCell<dyn PexPeerStorage>>>,
}

impl std::fmt::Debug for UTPexExtensionMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UTPexExtensionMessage")
            .field("extension_message_id", &self.extension_message_id)
            .field("fresh_peers", &self.fresh_peers)
            .field("dropped_peers", &self.dropped_peers)
            .field("peer_storage", &self.peer_storage.is_some())
            .finish()
    }
}

/// Peer storage operations required by peer exchange.
pub trait PexPeerStorage {
    /// Adds a peer discovered through peer exchange.
    fn add_peer(&mut self, peer: &CompactPeer);
}

impl UTPexExtensionMessage {
    /// Creates a message from a payload that begins with the extension ID.
    pub fn create(data: &[u8]) -> Result<Self, String> {
        if data.is_empty() {
            return Err("ut_pex payload is too small".to_string());
        }
        let decoded = decode(&data[1..])?;
        if decoded.as_dict().is_none() {
            return Err("ut_pex payload is not a dictionary".to_string());
        }
        let added = decoded
            .get(b"added")
            .and_then(Bencode::as_bytes)
            .unwrap_or_default();
        let added_flags = decoded
            .get(b"added.f")
            .and_then(Bencode::as_bytes)
            .unwrap_or_default();
        let dropped = decoded
            .get(b"dropped")
            .and_then(Bencode::as_bytes)
            .unwrap_or_default();
        Ok(Self {
            extension_message_id: data[0],
            fresh_peers: parse_compact_ipv4_peers(added, Some(added_flags)),
            dropped_peers: parse_compact_ipv4_peers(dropped, None),
            peer_storage: None,
        })
    }

    /// Returns fresh (recently discovered) peers.
    pub fn get_fresh_peers(&self) -> &[CompactPeer] {
        &self.fresh_peers
    }

    /// Returns dropped peers.
    pub fn get_dropped_peers(&self) -> &[CompactPeer] {
        &self.dropped_peers
    }

    /// Injects the peer storage used when receiving peers.
    pub fn set_peer_storage(&mut self, peer_storage: Rc<RefCell<dyn PexPeerStorage>>) {
        self.peer_storage = Some(peer_storage);
    }
}

impl ExtensionMessage for UTPexExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        let (added, added_flags) = encode_compact_ipv4_peers(&self.fresh_peers);
        if !added.is_empty() {
            dict.insert(b"added".to_vec(), Bencode::ByteArray(added));
            dict.insert(b"added.f".to_vec(), Bencode::ByteArray(added_flags));
        }
        let (dropped, _) = encode_compact_ipv4_peers(&self.dropped_peers);
        if !dropped.is_empty() {
            dict.insert(b"dropped".to_vec(), Bencode::ByteArray(dropped));
        }
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        if let Some(peer_storage) = &self.peer_storage {
            for peer in self.fresh_peers.iter().chain(self.dropped_peers.iter()) {
                peer_storage.borrow_mut().add_peer(peer);
            }
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!(
            "ut_pex added={}, dropped={}",
            self.fresh_peers.len(),
            self.dropped_peers.len()
        )
    }
}

/// Shared fields of `ut_metadata` messages.
#[derive(Debug, Clone)]
struct UTMetadataExtensionMessage {
    extension_message_id: u8,
    index: u32,
}

/// `ut_metadata` request message (msg_type 0).
#[derive(Debug, Clone)]
pub struct UTMetadataRequestExtensionMessage {
    common: UTMetadataExtensionMessage,
}

impl UTMetadataRequestExtensionMessage {
    /// Creates a request message with the given index.
    pub fn new(extension_message_id: u8, index: u32) -> Self {
        Self {
            common: UTMetadataExtensionMessage {
                extension_message_id,
                index,
            },
        }
    }

    /// Returns the requested metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.common.index
    }
}

impl ExtensionMessage for UTMetadataRequestExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.common.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(0));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.common.index as i64));
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata request piece={}", self.common.index)
    }
}

/// `ut_metadata` data message (msg_type 1).
#[derive(Debug, Clone)]
pub struct UTMetadataDataExtensionMessage {
    common: UTMetadataExtensionMessage,
    total_size: usize,
    data: Vec<u8>,
}

impl UTMetadataDataExtensionMessage {
    /// Creates a data message.
    pub fn new(extension_message_id: u8, index: u32, total_size: usize, data: Vec<u8>) -> Self {
        Self {
            common: UTMetadataExtensionMessage {
                extension_message_id,
                index,
            },
            total_size,
            data,
        }
    }

    /// Returns the metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.common.index
    }

    /// Returns the total metadata size.
    pub fn get_total_size(&self) -> usize {
        self.total_size
    }

    /// Returns the metadata payload.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
}

impl ExtensionMessage for UTMetadataDataExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.common.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(1));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.common.index as i64));
        dict.insert(
            b"total_size".to_vec(),
            Bencode::Integer(self.total_size as i64),
        );
        let mut payload = Bencode::Dict(dict).encode();
        payload.extend_from_slice(&self.data);
        payload
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata data piece={}", self.common.index)
    }
}

/// `ut_metadata` reject message (msg_type 2).
#[derive(Debug, Clone)]
pub struct UTMetadataRejectExtensionMessage {
    common: UTMetadataExtensionMessage,
}

impl UTMetadataRejectExtensionMessage {
    /// Creates a reject message.
    pub fn new(extension_message_id: u8, index: u32) -> Self {
        Self {
            common: UTMetadataExtensionMessage {
                extension_message_id,
                index,
            },
        }
    }

    /// Returns the rejected metadata piece index.
    pub fn get_index(&self) -> u32 {
        self.common.index
    }
}

impl ExtensionMessage for UTMetadataRejectExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.common.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        let mut dict = BTreeMap::new();
        dict.insert(b"msg_type".to_vec(), Bencode::Integer(2));
        dict.insert(b"piece".to_vec(), Bencode::Integer(self.common.index as i64));
        Bencode::Dict(dict).encode()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        Err("drop connection because peer didn't offer metadata.".to_string())
    }

    fn to_string_repr(&self) -> String {
        format!("ut_metadata reject piece={}", self.common.index)
    }
}

/// Default extension message factory.
pub struct DefaultExtensionMessageFactory {
    peer: Option<Rc<RefCell<dyn HandshakePeer>>>,
    peer_storage: Option<Rc<RefCell<dyn PexPeerStorage>>>,
    registry: Option<Rc<ExtensionMessageRegistry>>,
    download_context: Option<Rc<RefCell<dyn HandshakeDownloadContext>>>,
}

impl DefaultExtensionMessageFactory {
    /// Creates a factory for a peer and registry.
    pub fn new(
        peer: Rc<RefCell<dyn HandshakePeer>>,
        registry: Rc<ExtensionMessageRegistry>,
    ) -> Self {
        Self {
            peer: Some(peer),
            peer_storage: None,
            registry: Some(registry),
            download_context: None,
        }
    }

    /// Injects peer storage for peer-exchange messages.
    pub fn set_peer_storage(&mut self, peer_storage: Rc<RefCell<dyn PexPeerStorage>>) {
        self.peer_storage = Some(peer_storage);
    }

    /// Injects the download context used by metadata messages.
    pub fn set_download_context(
        &mut self,
        download_context: Rc<RefCell<dyn HandshakeDownloadContext>>,
    ) {
        self.download_context = Some(download_context);
    }

    /// Returns a reference to the registry.
    pub fn registry(&self) -> Option<&ExtensionMessageRegistry> {
        self.registry.as_deref()
    }
}

impl ExtensionMessageFactory for DefaultExtensionMessageFactory {
    fn create_message(
        &self,
        data: &[u8],
        data_length: usize,
    ) -> Result<Box<dyn ExtensionMessage>, String> {
        if data_length == 0 || data.is_empty() {
            return Err("extension message payload is too small".to_string());
        }
        let extension_message_id = data[0];
        if extension_message_id == 0 {
            let mut message = HandshakeExtensionMessage::create(data)?;
            if let Some(peer) = &self.peer {
                message.set_peer(peer.clone());
            }
            if let Some(download_context) = &self.download_context {
                message.set_download_context(download_context.clone());
            }
            return Ok(Box::new(message));
        }

        let registry = self
            .registry
            .as_ref()
            .ok_or_else(|| "extension message factory has no registry".to_string())?;
        let extension_name = registry
            .get_extension_name(extension_message_id)
            .ok_or_else(|| {
                format!(
                    "no extension registered for extended message ID {}",
                    extension_message_id
                )
            })?;

        if extension_name == "ut_pex" {
            let mut message = UTPexExtensionMessage::create(data)?;
            if let Some(peer_storage) = &self.peer_storage {
                message.set_peer_storage(peer_storage.clone());
            }
            return Ok(Box::new(message));
        }

        if extension_name == "ut_metadata" {
            if data_length <= 1 {
                return Err("ut_metadata payload is too small".to_string());
            }
            let dictionary_end = dictionary_end(&data[1..])?;
            // `dictionary_end` is relative to `data[1..]`, so the dictionary
            // occupies `data[1..][..dictionary_end]`.
            let decoded = decode(&data[1..][..dictionary_end])?;
            let msg_type = decoded
                .get(b"msg_type")
                .and_then(Bencode::as_integer)
                .ok_or_else(|| "bad ut_metadata: msg_type not found".to_string())?;
            let index = decoded
                .get(b"piece")
                .and_then(Bencode::as_integer)
                .ok_or_else(|| "bad ut_metadata: piece not found".to_string())?;
            if index < 0 {
                return Err("bad ut_metadata: piece not found".to_string());
            }
            let index = index as u32;

            match msg_type {
                0 => Ok(Box::new(UTMetadataRequestExtensionMessage::new(
                    extension_message_id,
                    index,
                ))),
                1 => {
                    let total_size = decoded
                        .get(b"total_size")
                        .and_then(Bencode::as_integer)
                        .ok_or_else(|| {
                            "bad ut_metadata data: total_size not found".to_string()
                        })?;
                    if total_size < 0 {
                        return Err("bad ut_metadata data: total_size not found".to_string());
                    }
                    if dictionary_end >= data.len() {
                        return Err("bad ut_metadata data: data not found".to_string());
                    }
                    Ok(Box::new(UTMetadataDataExtensionMessage::new(
                        extension_message_id,
                        index,
                        total_size as usize,
                        data[1 + dictionary_end..data_length].to_vec(),
                    )))
                }
                2 => Ok(Box::new(UTMetadataRejectExtensionMessage::new(
                    extension_message_id,
                    index,
                ))),
                other => Err(format!("bad ut_metadata: unknown msg_type={}", other)),
            }
        } else {
            Err(format!(
                "unsupported extension message received. extensionMessageID={}, extensionName={}",
                extension_message_id, extension_name
            ))
        }
    }
}

/// Returns the offset just after the first Bencode dictionary in `input`.
fn dictionary_end(input: &[u8]) -> Result<usize, String> {
    let mut position = 0;
    skip_value(input, &mut position)?;
    Ok(position)
}

fn skip_value(input: &[u8], position: &mut usize) -> Result<(), String> {
    if *position >= input.len() {
        return Err("unexpected end of bencode input".to_string());
    }
    match input[*position] {
        b'i' => {
            let end = input[*position..]
                .iter()
                .position(|&byte| byte == b'e')
                .ok_or_else(|| "unterminated integer".to_string())?;
            *position += end + 1;
            Ok(())
        }
        b'l' => {
            *position += 1;
            while *position < input.len() && input[*position] != b'e' {
                skip_value(input, position)?;
            }
            if *position >= input.len() {
                return Err("unterminated list".to_string());
            }
            *position += 1;
            Ok(())
        }
        b'd' => {
            *position += 1;
            while *position < input.len() && input[*position] != b'e' {
                skip_value(input, position)?;
                skip_value(input, position)?;
            }
            if *position >= input.len() {
                return Err("unterminated dictionary".to_string());
            }
            *position += 1;
            Ok(())
        }
        b'0'..=b'9' => {
            let colon = input[*position..]
                .iter()
                .position(|&byte| byte == b':')
                .ok_or_else(|| "missing ':'".to_string())?;
            let length = std::str::from_utf8(&input[*position..*position + colon])
                .map_err(|_| "invalid byte string length".to_string())?
                .parse::<usize>()
                .map_err(|_| "invalid byte string length".to_string())?;
            let end = *position + colon + 1 + length;
            if end > input.len() {
                return Err("byte string extends beyond input".to_string());
            }
            *position = end;
            Ok(())
        }
        _ => Err("invalid bencode token".to_string()),
    }
}

// Keep the constants used by the C++ dispatch table visible to downstream code.
#[allow(dead_code)]
const _EXTENSION_KEYS: [i32; 2] = [UT_METADATA, UT_PEX];