//! Metalink metaurl types

/// Represents a meta URL in a Metalink entry
#[derive(Debug, Clone, Default)]
pub struct MetalinkMetaurl {
    pub url: String,
    pub mediatype: String,
    pub name: String,
    pub priority: i32,
}

impl MetalinkMetaurl {
    pub const MEDIATYPE_TORRENT: &'static str = "torrent";

    pub fn new() -> Self {
        MetalinkMetaurl {
            url: String::new(),
            mediatype: String::new(),
            name: String::new(),
            priority: 999999,
        }
    }

    pub fn with_params(url: String, mediatype: String, name: String, priority: i32) -> Self {
        MetalinkMetaurl {
            url,
            mediatype,
            name,
            priority,
        }
    }
}