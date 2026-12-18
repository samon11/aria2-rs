//! Metalink resource types

use std::fmt;

/// Represents the type of resource in a Metalink entry
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResourceType {
    Ftp,
    Http,
    Https,
    Bittorrent,
    NotSupported,
    #[default]
    Unknown,
}

impl ResourceType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResourceType::Ftp => "ftp",
            ResourceType::Http => "http",
            ResourceType::Https => "https",
            ResourceType::Bittorrent => "bittorrent",
            ResourceType::NotSupported => "not_supported",
            ResourceType::Unknown => "unknown",
        }
    }

    pub fn from_str(type_str: &str) -> ResourceType {
        match type_str.to_lowercase().as_str() {
            "ftp" | "sftp" => ResourceType::Ftp,
            "http" => ResourceType::Http,
            "https" => ResourceType::Https,
            "bittorrent" | "torrent" => ResourceType::Bittorrent,
            _ => ResourceType::NotSupported,
        }
    }

    pub fn get_lowest_priority() -> i32 {
        999999
    }
}

impl fmt::Display for ResourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Represents a resource in a Metalink entry
#[derive(Debug, Clone)]
pub struct MetalinkResource {
    pub url: String,
    pub rtype: ResourceType,
    pub location: String,
    pub priority: i32,
    pub max_connections: i32,
}

impl MetalinkResource {
    pub fn new() -> Self {
        MetalinkResource {
            url: String::new(),
            rtype: ResourceType::Unknown,
            location: String::new(),
            priority: ResourceType::get_lowest_priority(),
            max_connections: -1,
        }
    }

    pub fn get_type_string(&self) -> &'static str {
        self.rtype.as_str()
    }
}

impl Default for MetalinkResource {
    fn default() -> Self {
        MetalinkResource::new()
    }
}