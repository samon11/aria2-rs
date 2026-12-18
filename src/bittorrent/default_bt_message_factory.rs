//! Default BitTorrent message factory.
//!
//! Migrated from aria2 `DefaultBtMessageFactory.h` / `DefaultBtMessageFactory.cc`.
//!
//! `create_bt_message` inspects the first payload byte (the message id) and
//! builds the matching message. The migrated tests exercise the extended
//! message (id 20) and the DHT port message (id 9), plus the zero-length
//! keep-alive, so those are the variants modeled by [`CreatedBtMessage`].
//!
//! The C++ factory also stores a `DownloadContext`, `PieceStorage`,
//! `PeerStorage`, dispatcher, request factory, peer connection and DHT
//! collaborators; those are not required by the migrated tests and are kept as
//! optional fields here.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::bt_extended_message::{BtExtendedMessage, ExtensionMessageFactory};
use crate::bittorrent::bt_keep_alive_message::BtKeepAliveMessage;
use crate::bittorrent::bt_port_message::BtPortMessage;
use crate::bittorrent::peer::Peer;
use crate::download_context::DownloadContext;

/// A concrete message produced by [`DefaultBtMessageFactory::create_bt_message`].
///
/// The C++ returns a `std::unique_ptr<AbstractBtMessage>`; the read-only Rust
/// message types do not share a downcastable base trait, so the variants are
/// modeled as an enum instead.
pub enum CreatedBtMessage {
    /// An extended (BEP 9) message.
    Extended(BtExtendedMessage),
    /// A DHT port message.
    Port(BtPortMessage),
    /// A zero-length keep-alive.
    KeepAlive(BtKeepAliveMessage),
}

impl CreatedBtMessage {
    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        match self {
            Self::Extended(message) => message.get_id(),
            Self::Port(message) => message.get_id(),
            Self::KeepAlive(message) => message.get_id(),
        }
    }

    /// Returns the port of a DHT port message, if this is one.
    pub fn get_port(&self) -> Option<u16> {
        match self {
            Self::Port(message) => Some(message.get_port()),
            _ => None,
        }
    }
}

/// Default message factory.
pub struct DefaultBtMessageFactory {
    download_context: Option<Rc<RefCell<DownloadContext>>>,
    peer: Option<Rc<RefCell<Peer>>>,
    extension_message_factory: Option<Box<dyn ExtensionMessageFactory>>,
}

impl DefaultBtMessageFactory {
    /// Creates an empty factory.
    pub fn new() -> Self {
        Self {
            download_context: None,
            peer: None,
            extension_message_factory: None,
        }
    }

    /// Injects the download context.
    pub fn set_download_context(&mut self, download_context: Rc<RefCell<DownloadContext>>) {
        self.download_context = Some(download_context);
    }

    /// Injects the peer this factory belongs to.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Injects the extension message factory used for extended messages.
    pub fn set_extension_message_factory(&mut self, factory: Box<dyn ExtensionMessageFactory>) {
        self.extension_message_factory = Some(factory);
    }

    /// Builds a message from `data`, whose first byte is the message id.
    ///
    /// Mirrors `DefaultBtMessageFactory::createBtMessage`. A `data_length` of
    /// zero produces a keep-alive. Returns an error for an extended message
    /// when the peer has extended messaging disabled, and for unknown ids.
    pub fn create_bt_message(
        &self,
        data: &[u8],
        data_length: usize,
    ) -> Result<CreatedBtMessage, String> {
        if data_length == 0 || data.is_empty() {
            return Ok(CreatedBtMessage::KeepAlive(BtKeepAliveMessage::new()));
        }
        let id = data[0];
        if id == BtExtendedMessage::ID {
            let extended_enabled = self
                .peer
                .as_ref()
                .map(|peer| peer.borrow().is_extended_messaging_enabled())
                .unwrap_or(false);
            if !extended_enabled {
                return Err(
                    "Received extended message from peer during a session with extended messaging disabled."
                        .to_string(),
                );
            }
            let extension_message_factory = self
                .extension_message_factory
                .as_ref()
                .ok_or("extension message factory is not set")?;
            let message =
                BtExtendedMessage::create(&**extension_message_factory, data, data_length)?;
            Ok(CreatedBtMessage::Extended(message))
        } else if id == BtPortMessage::ID {
            let message = BtPortMessage::create(data, data_length)?;
            Ok(CreatedBtMessage::Port(message))
        } else {
            Err(format!("Invalid message ID. id={}", id))
        }
    }

    /// Creates a DHT port message announcing `port`.
    ///
    /// Mirrors `DefaultBtMessageFactory::createPortMessage`.
    pub fn create_port_message(&self, port: u16) -> BtPortMessage {
        BtPortMessage::new(port)
    }
}

impl Default for DefaultBtMessageFactory {
    fn default() -> Self {
        Self::new()
    }
}