//! BitTorrent extension message registry.
//!
//! Mirrors aria2's `ExtensionMessageRegistry`: a small mapping between the
//! BitTorrent extension names supported by aria2 and the message IDs agreed
//! with a remote peer.

/// The `ut_metadata` extension (BEP 10 / BitTorrent enhancement proposal 9).
pub const UT_METADATA: i32 = 0;
/// The `ut_pex` extension (Peer Exchange).
pub const UT_PEX: i32 = 1;
/// The number of supported extensions.
pub const MAX_EXTENSION: i32 = 2;

const EXTENSION_NAMES: [&str; MAX_EXTENSION as usize] = ["ut_metadata", "ut_pex"];

/// Registry mapping extension keys to peer-agreed message IDs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtensionMessageRegistry {
    extensions: [u8; MAX_EXTENSION as usize],
}

impl ExtensionMessageRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the message ID associated with `key`.
    ///
    /// Out-of-range keys return 0 rather than panicking; the C++ implementation
    /// documents this as a programming error via `assert`.
    pub fn get_extension_message_id(&self, key: i32) -> u8 {
        if key < 0 || key >= MAX_EXTENSION {
            return 0;
        }
        self.extensions[key as usize]
    }

    /// Returns the extension name associated with `id`.
    ///
    /// ID 0 and unknown IDs return `None`.
    pub fn get_extension_name(&self, id: u8) -> Option<&'static str> {
        if id == 0 {
            return None;
        }
        self.extensions
            .iter()
            .position(|&registered| registered == id)
            .map(|index| EXTENSION_NAMES[index])
    }

    /// Associates `id` with `key`.
    pub fn set_extension_message_id(&mut self, key: i32, id: u8) {
        if key >= 0 && key < MAX_EXTENSION {
            self.extensions[key as usize] = id;
        }
    }

    /// Removes the association for `key`.
    pub fn remove_extension(&mut self, key: i32) {
        if key >= 0 && key < MAX_EXTENSION {
            self.extensions[key as usize] = 0;
        }
    }

    /// Returns the registered IDs in extension-key order.
    pub fn get_extensions(&self) -> [u8; MAX_EXTENSION as usize] {
        self.extensions
    }

    /// Replaces all registered IDs.
    pub fn set_extensions(&mut self, extensions: [u8; MAX_EXTENSION as usize]) {
        self.extensions = extensions;
    }
}

/// Returns the name of the extension identified by `key`.
pub fn str_bt_extension(key: i32) -> Option<&'static str> {
    if key < 0 || key >= MAX_EXTENSION {
        None
    } else {
        Some(EXTENSION_NAMES[key as usize])
    }
}

/// Returns the key of the extension named `name`, or [`MAX_EXTENSION`].
pub fn key_bt_extension(name: &str) -> i32 {
    EXTENSION_NAMES
        .iter()
        .position(|candidate| *candidate == name)
        .map(|index| index as i32)
        .unwrap_or(MAX_EXTENSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_names_and_lookups() {
        assert_eq!(str_bt_extension(UT_PEX), Some("ut_pex"));
        assert_eq!(str_bt_extension(UT_METADATA), Some("ut_metadata"));
        assert_eq!(str_bt_extension(100), None);
        assert_eq!(key_bt_extension("ut_pex"), UT_PEX);
        assert_eq!(key_bt_extension("ut_metadata"), UT_METADATA);
        assert_eq!(key_bt_extension("unknown"), MAX_EXTENSION);

        let mut registry = ExtensionMessageRegistry::new();
        assert_eq!(registry.get_extension_message_id(UT_PEX), 0);
        registry.set_extension_message_id(UT_PEX, 1);
        assert_eq!(registry.get_extension_name(1), Some("ut_pex"));
    }
}