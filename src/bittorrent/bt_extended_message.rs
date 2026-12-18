//! Migrated from aria2 `BtExtendedMessage.h` / `BtExtendedMessage.cc`.
//!
//! The extended message is used in the BEP 9 extension handshake. It carries
//! an extension message payload interpreted by an [`ExtensionMessage`]
//! created by an [`ExtensionMessageFactory`].
//!
//! Message format:
//! ```text
//! len         --- 2+payload length, 4bytes
//! id          --- 20, 1byte
//! extmsgid    --- extension message id, 1byte
//! extpayload  --- payload, n bytes
//! ```

use std::fmt;

/// Trait for extension messages carried inside a [`BtExtendedMessage`].
///
/// Mirrors the C++ `ExtensionMessage` interface.
pub trait ExtensionMessage {
    /// Returns the extension message id.
    fn get_extension_message_id(&self) -> u8;

    /// Returns the raw payload.
    fn get_payload(&self) -> Vec<u8>;

    /// Performs the action associated with the received message.
    fn do_received_action(&mut self) -> Result<(), String>;

    /// Returns a human readable representation of this message.
    fn to_string_repr(&self) -> String;
}

/// Trait for creating [`ExtensionMessage`] instances from raw payloads.
///
/// Mirrors the C++ `ExtensionMessageFactory` interface.
pub trait ExtensionMessageFactory {
    /// Creates an extension message from `data` (excluding the message id
    /// byte) of `data_length` bytes.
    fn create_message(&self, data: &[u8], data_length: usize)
        -> Result<Box<dyn ExtensionMessage>, String>;
}

/// BitTorrent extended message (id=20).
pub struct BtExtendedMessage {
    id: u8,
    extension_message: Option<Box<dyn ExtensionMessage>>,
}

impl BtExtendedMessage {
    /// The message id of the extended message.
    pub const ID: u8 = 20;

    /// Creates a new extended message without an extension message.
    pub fn new() -> Self {
        Self {
            id: Self::ID,
            extension_message: None,
        }
    }

    /// Creates an extended message wrapping the given extension message.
    pub fn with_extension_message(extension_message: Box<dyn ExtensionMessage>) -> Self {
        Self {
            id: Self::ID,
            extension_message: Some(extension_message),
        }
    }

    /// Creates an extended message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (must be greater than 1). Mirrors the C++
    /// `BtExtendedMessage::create`.
    pub fn create(
        factory: &dyn ExtensionMessageFactory,
        data: &[u8],
        data_length: usize,
    ) -> Result<Self, String> {
        if data_length <= 1 {
            return Err("Length must be greater than 1".to_string());
        }
        if data[0] != Self::ID {
            return Err(format!(
                "id must be {} but {}",
                Self::ID,
                data[0]
            ));
        }
        let extension_message = factory.create_message(&data[1..], data_length - 1)?;
        Ok(Self {
            id: Self::ID,
            extension_message: Some(extension_message),
        })
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        self.id
    }

    /// Returns a reference to the wrapped extension message, if any.
    pub fn get_extension_message(&self) -> Option<&dyn ExtensionMessage> {
        self.extension_message.as_deref()
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let payload = self
            .extension_message
            .as_ref()
            .map(|m| m.get_payload())
            .unwrap_or_default();
        let extension_message_id = self
            .extension_message
            .as_ref()
            .map(|m| m.get_extension_message_id())
            .unwrap_or(0);
        let mut msg = vec![0u8; 6 + payload.len()];
        let message_length = (2 + payload.len()) as u32;
        msg[0..4].copy_from_slice(&message_length.to_be_bytes());
        msg[4] = Self::ID;
        msg[5] = extension_message_id;
        msg[6..].copy_from_slice(&payload);
        msg
    }

    /// Forwards [`ExtensionMessage::do_received_action`] to the wrapped
    /// extension message, if any.
    pub fn do_received_action(&mut self) -> Result<(), String> {
        if let Some(m) = self.extension_message.as_mut() {
            m.do_received_action()?;
        }
        Ok(())
    }
}

impl fmt::Display for BtExtendedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.extension_message {
            Some(m) => write!(f, "extended {}", m.to_string_repr()),
            None => write!(f, "extended"),
        }
    }
}