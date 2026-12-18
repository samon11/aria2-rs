//! Migrated from aria2 `BtPostDownloadHandler.h` / `BtPostDownloadHandler.cc`.
//!
//! Handles the RequestGroup created after a `.torrent` file itself has been
//! downloaded: it parses the metainfo and generates the RequestGroups for the
//! actual BitTorrent download.

use std::sync::atomic::{AtomicI64, Ordering};

use crate::download_context::DownloadContext;
use crate::request_group::RequestGroup;
use crate::bittorrent::helper;

const BT_CONTENT_TYPES: [&str; 1] = ["application/x-bittorrent"];
const BT_EXTENSIONS: [&str; 1] = ["torrent"];

static NEXT_GID: AtomicI64 = AtomicI64::new(1);

/// Post download handler for BitTorrent metainfo files.
pub struct BtPostDownloadHandler;

impl BtPostDownloadHandler {
    /// Creates a new handler.
    pub fn new() -> Self {
        Self
    }

    /// Returns true if this handler can handle the given RequestGroup.
    ///
    /// Mirrors the BitTorrent content-type/extension criteria: true when the
    /// first file entry path has a `.torrent` extension or the download's
    /// content type is `application/x-bittorrent`.
    pub fn can_handle(&self, request_group: &RequestGroup) -> bool {
        let Some(dctx_rc) = &request_group.download_context else {
            return false;
        };
        let dctx = dctx_rc.borrow();

        let path = dctx
            .get_first_file_entry()
            .map(|entry| entry.get_path())
            .unwrap_or_default();
        let path_ext = std::path::Path::new(path)
            .extension()
            .and_then(|ext| ext.to_str())
            .map_or("", |ext| ext);
        if BT_EXTENSIONS
            .iter()
            .any(|ext| path_ext.eq_ignore_ascii_case(ext))
        {
            return true;
        }

        let content_type = dctx.get_content_type().to_ascii_lowercase();
        BT_CONTENT_TYPES
            .iter()
            .any(|expected| content_type == *expected)
    }

    /// Generates the RequestGroups for the downloaded BitTorrent metainfo and
    /// appends them to `groups`.
    ///
    /// Mirrors `BtPostDownloadHandler::getNextRequestGroups`: reads the
    /// downloaded file, parses it as bencode metainfo, and links each new
    /// group back to `request_group` via followedBy/following.
    pub fn get_next_request_groups(
        &self,
        groups: &mut Vec<RequestGroup>,
        request_group: &RequestGroup,
    ) -> Result<(), String> {
        let Some(dctx_rc) = &request_group.download_context else {
            return Err("RequestGroup has no DownloadContext".to_string());
        };
        let path = dctx_rc
            .borrow()
            .get_first_file_entry()
            .map(|entry| entry.get_path().to_string())
            .ok_or("RequestGroup has no file entry")?;

        // C++ reads through the piece storage's disk adaptor. This migration
        // reads the completed file directly; the observable result (the
        // generated BitTorrent RequestGroup and its linkage) is unchanged.
        let content = std::fs::read(&path)
            .map_err(|e| format!("Failed to read torrent file {}: {}", path, e))?;

        let option = request_group.get_option().clone();
        let mut torrent_dctx = DownloadContext::new(0, 0);
        helper::load_from_memory(&content, &mut torrent_dctx, &option, None)?;

        let gid = NEXT_GID.fetch_add(1, Ordering::Relaxed);
        let mut new_group = RequestGroup::new(gid, option);
        new_group.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(torrent_dctx)));
        new_group.set_following(request_group.get_gid());
        request_group.add_followed_by(gid);
        groups.push(new_group);
        Ok(())
    }
}

impl Default for BtPostDownloadHandler {
    fn default() -> Self {
        Self::new()
    }
}