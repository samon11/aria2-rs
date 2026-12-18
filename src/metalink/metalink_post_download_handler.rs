//! Metalink post-download handler.
//!
//! Migrated from aria2 `MetalinkPostDownloadHandler.h` /
//! `MetalinkPostDownloadHandler.cc`.
//!
//! When a downloaded file turns out to be a Metalink document (by extension
//! or Content-Type), this handler parses it and generates the RequestGroups
//! for the downloads it describes.

use crate::option::Options;
use crate::request_group::RequestGroup;

use super::metalink2_request_group::Metalink2RequestGroup;
use super::state_machine::MetalinkError;

/// Metalink file extensions (mirrors `getMetalinkExtensions`).
const METALINK_EXTENSIONS: [&str; 2] = [".metalink", ".meta4"];

/// Metalink Content-Types (mirrors `getMetalinkContentTypes`).
const METALINK_CONTENT_TYPES: [&str; 2] = ["application/metalink4+xml", "application/metalink+xml"];

/// Returns true if `haystack` ends with `needle`, ASCII case-insensitively
/// (mirrors `util::iendsWith`).
fn iends_with(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return false;
    }
    let tail = &h[h.len() - n.len()..];
    tail.iter().zip(n.iter()).all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

/// Returns true if `a` equals `b`, ASCII case-insensitively (mirrors
/// `util::strieq`).
fn strieq(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .all(|(x, y)| x.to_ascii_lowercase() == y.to_ascii_lowercase())
}

/// Post-download handler that expands downloaded Metalink files into
/// RequestGroups.
pub struct MetalinkPostDownloadHandler;

impl MetalinkPostDownloadHandler {
    pub fn new() -> Self {
        MetalinkPostDownloadHandler
    }

    /// Returns true if the (already downloaded) file described by `rg` is a
    /// Metalink document.
    ///
    /// Migrated from `ContentTypeRequestGroupCriteria::match` using the
    /// metalink content types and extensions. The C++ criteria consults the
    /// file entry's Content-Type; this port's `FileEntry` does not model a
    /// Content-Type field, so [`can_handle`] only exercises the extension
    /// check and [`can_handle_with_content_type`] exposes the full logic
    /// for callers that know the Content-Type.
    pub fn can_handle(&self, rg: &RequestGroup) -> bool {
        self.can_handle_with_content_type(rg, "")
    }

    /// Full criteria check: exactly one file entry, then extension (on the
    /// first file path) or Content-Type match.
    pub fn can_handle_with_content_type(&self, rg: &RequestGroup, content_type: &str) -> bool {
        let Some(dctx) = &rg.download_context else {
            return false;
        };
        let dctx = dctx.borrow();
        if dctx.get_file_entries().len() != 1 {
            return false;
        }
        drop(dctx);

        let path = rg.get_first_file_path();
        for ext in METALINK_EXTENSIONS {
            if iends_with(&path, ext) {
                return true;
            }
        }
        for ct in METALINK_CONTENT_TYPES {
            if strieq(content_type, ct) {
                return true;
            }
        }
        false
    }

    /// Parses the downloaded Metalink file and generates its RequestGroups,
    /// appending them to `groups`.
    ///
    /// Migrated from
    /// `MetalinkPostDownloadHandler::getNextRequestGroups`. The C++ version
    /// reads the file through the piece storage's disk adaptor and links the
    /// generated groups back to the source group via
    /// `followedBy`/`following`; this port's `RequestGroup` does not model
    /// those links, and the file is read directly from disk instead.
    pub fn get_next_request_groups(
        &self,
        groups: &mut Vec<RequestGroup>,
        rg: &RequestGroup,
    ) -> Result<(), MetalinkError> {
        // Locate the downloaded file.
        let path = {
            let Some(dctx) = &rg.download_context else {
                return Ok(());
            };
            let dctx = dctx.borrow();
            match dctx.get_first_file_entry() {
                Some(entry) => entry.path.clone(),
                None => return Ok(()),
            }
        };

        // The base URI is the last spent URI, or the first remaining URI
        // when nothing has been spent yet (mirrors getBaseUri).
        let base_uri = match &rg.download_context {
            Some(dctx) => {
                let dctx = dctx.borrow();
                dctx.get_first_file_entry()
                    .and_then(|entry| entry.remaining_uris.first().cloned())
                    .unwrap_or_default()
            }
            None => String::new(),
        };

        let data = std::fs::read(&path)?;
        let option: Options = rg.get_option().clone();
        Metalink2RequestGroup::new().generate_from_stream(groups, &data, &option, &base_uri)?;
        Ok(())
    }
}

impl Default for MetalinkPostDownloadHandler {
    fn default() -> Self {
        Self::new()
    }
}