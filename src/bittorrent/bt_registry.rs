//! Bittorrent registry module - tracks active BitTorrent downloads.
//!
//! Migrated from aria2 `BtRegistry.h` / `BtRegistry.cc`.
//!
//! The C++ BtRegistry maps GID -> BtObject (owning a shared DownloadContext)
//! and additionally resolves DownloadContext by info hash. In Rust, shared
//! ownership is expressed with Arc.

use std::collections::HashMap;
use std::sync::Arc;

pub use crate::download_context::DownloadContext;

/// Object registered under a GID: the download context plus its info hash.
#[derive(Default)]
pub struct BtObject {
    /// The shared download context, if attached.
    pub download_context: Option<Arc<DownloadContext>>,
    /// The info hash of the torrent this object belongs to.
    pub info_hash: String,
}

impl BtObject {
    /// Creates an empty BtObject.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Registry for tracking active BitTorrent downloads by GID.
#[derive(Default)]
pub struct BtRegistry {
    entries: HashMap<u32, BtObject>,
}

impl BtRegistry {
    /// Creates a new empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `obj` under `gid`, replacing any previous entry.
    pub fn put(&mut self, gid: u32, obj: BtObject) {
        self.entries.insert(gid, obj);
    }

    /// Returns the object registered under `gid`, if any.
    pub fn get(&self, gid: u32) -> Option<&BtObject> {
        self.entries.get(&gid)
    }

    /// Removes and returns the object registered under `gid`.
    pub fn remove(&mut self, gid: u32) -> bool {
        self.entries.remove(&gid).is_some()
    }

    /// Removes all entries.
    pub fn remove_all(&mut self) {
        self.entries.clear();
    }

    /// Returns the download context registered under `gid`, if any.
    pub fn get_download_context(&self, gid: u32) -> Option<Arc<DownloadContext>> {
        self.entries.get(&gid).and_then(|o| o.download_context.clone())
    }

    /// Returns the download context whose info hash matches, if any.
    pub fn get_download_context_by_info_hash(&self, info_hash: &str) -> Option<Arc<DownloadContext>> {
        self.entries
            .values()
            .find(|o| o.info_hash == info_hash)
            .and_then(|o| o.download_context.clone())
    }

    /// Returns all registered download contexts.
    pub fn get_all_download_context(&self) -> Vec<Arc<DownloadContext>> {
        self.entries
            .values()
            .filter_map(|o| o.download_context.clone())
            .collect()
    }
}