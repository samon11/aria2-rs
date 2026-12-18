//! ut_metadata post-download handler.
//!
//! Migrated from aria2 `UTMetadataPostDownloadHandler.h` /
//! `UTMetadataPostDownloadHandler.cc`.
//!
//! When a download finishes whose metadata (the bencoded `info` dictionary)
//! was fetched through the ut_metadata extension, this handler turns the
//! metadata into a full torrent file, optionally saves it to disk, and
//! creates the RequestGroup for the actual BitTorrent download.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bittorrent::helper;
use crate::download_context::DownloadContext;
use crate::option::{Options, PREF_DIR};
use crate::request_group::RequestGroup;
use crate::util;

/// Preference key: save the metadata as a `.torrent` file
/// (C++ `PREF_BT_SAVE_METADATA`).
pub const PREF_BT_SAVE_METADATA: &str = "bt-save-metadata";

/// Preference key: only fetch the metadata, do not start the download
/// (C++ `PREF_BT_METADATA_ONLY`).
pub const PREF_BT_METADATA_ONLY: &str = "bt-metadata-only";

/// Post-download handler for downloads whose content is BitTorrent
/// metadata.
pub struct UTMetadataPostDownloadHandler;

impl UTMetadataPostDownloadHandler {
    /// Creates a new handler.
    pub fn new() -> Self {
        Self
    }

    /// Returns true when the download has BitTorrent attributes but no
    /// metadata yet.
    ///
    /// Mirrors the C++ `Criteria::match`: the download context must carry
    /// `CTX_ATTR_BT` and its metadata must be empty.
    pub fn can_handle(&self, request_group: &RequestGroup) -> bool {
        let Some(dctx) = &request_group.download_context else {
            return false;
        };
        match dctx.borrow().get_torrent_attrs() {
            Some(attrs) => attrs.metadata.is_empty(),
            None => false,
        }
    }

    /// Generates the RequestGroup for the real BitTorrent download and
    /// appends it to `groups`.
    ///
    /// Mirrors the C++ `getNextRequestGroups`: the downloaded metadata is
    /// turned into a torrent via `bittorrent::metadata2Torrent`; when
    /// `bt-save-metadata` is set the torrent is saved as
    /// `<dir>/<info hash>.torrent`; unless `bt-metadata-only` is set a new
    /// RequestGroup is created from the torrent.
    ///
    /// The C++ version reads the metadata through the piece storage's disk
    /// adaptor; this port reads the downloaded file directly (the same
    /// deviation the metalink post-download handler takes, because this
    /// port's `RequestGroup` does not model followedBy/following links nor
    /// a pluggable disk writer factory).
    pub fn get_next_request_groups(
        &self,
        groups: &mut Vec<RequestGroup>,
        request_group: &RequestGroup,
    ) -> Result<(), String> {
        let Some(dctx) = &request_group.download_context else {
            return Err("no download context".to_string());
        };
        let (attrs, metadata_path) = {
            let dctx = dctx.borrow();
            let attrs = helper::get_torrent_attrs(&dctx);
            let path = dctx
                .get_first_file_entry()
                .map(|entry| entry.get_path().to_string())
                .unwrap_or_default();
            (attrs, path)
        };

        // util::toString(requestGroup->getPieceStorage()->getDiskAdaptor())
        let metadata = std::fs::read(&metadata_path)
            .map_err(|e| format!("Failed to read metadata file: {}", e))?;
        let metadata = String::from_utf8_lossy(&metadata).into_owned();
        let torrent = helper::metadata2_torrent(&metadata, &attrs);

        let option: Options = request_group.get_option().clone();
        if option.get_as_bool(PREF_BT_SAVE_METADATA) {
            let dir = option.get_str(PREF_DIR);
            let filename = util::apply_dir(
                &dir,
                &format!("{}.torrent", util::to_hex(&attrs.info_hash)),
            );
            // util::saveAs: log and continue on failure, as in C++.
            let _ = std::fs::write(&filename, torrent.as_bytes());
        }

        if !option.get_as_bool(PREF_BT_METADATA_ONLY) {
            // Don't adjust announce URI because it has been done when
            // RequestGroup is created with magnet URI.
            let mut new_dctx = DownloadContext::new(0, 0);
            helper::load_from_memory(torrent.as_bytes(), &mut new_dctx, &option, None)
                .map_err(|e| format!("RecoverableException: {}", e))?;
            let mut new_rg = RequestGroup::new(request_group.get_gid() + 1, option.clone());
            new_rg.set_download_context(Rc::new(RefCell::new(new_dctx)));
            // The C++ version links the groups via followedBy/following and
            // copies metadata info; this port's RequestGroup does not model
            // those links.
            groups.push(new_rg);
        }
        Ok(())
    }
}

impl Default for UTMetadataPostDownloadHandler {
    fn default() -> Self {
        Self::new()
    }
}