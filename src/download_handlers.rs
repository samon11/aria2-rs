//! Migrated from aria2 `download_handlers.h` / `download_handlers.cc`,
//! `DownloadHandler.h`, `PreDownloadHandler.h`, `RequestGroupCriteria.h`,
//! `ContentTypeRequestGroupCriteria.h` / `.cc` and
//! `DownloadHandlerConstants.h` / `.cc`.
//!
//! These are the pre-download handler factories used by the download
//! engine: the in-memory handler (no criteria), and the Metalink/BitTorrent
//! handlers guarded by [`ContentTypeRequestGroupCriteria`].
//!
//! Deviations from C++:
//! - The C++ factories return raw pointers to lazily-constructed singletons;
//!   here each call returns a freshly built handler (behaviorally
//!   equivalent for `can_handle`).
//! - `MemoryPreDownloadHandler::execute` configures a disk-writer factory,
//!   file-allocation and pre-local-file-check flags on the RequestGroup;
//!   those parts of the engine are not migrated yet, so `execute` is out of
//!   scope here.

use crate::request_group::RequestGroup;
use crate::util;

/// Mirrors `aria2::RequestGroupCriteria`.
pub trait RequestGroupCriteria {
    /// Mirrors C++ `match`. `None` corresponds to a null pointer.
    fn match_group(&self, request_group: Option<&RequestGroup>) -> bool;
}

/// Mirrors `aria2::DownloadHandler` / `aria2::PreDownloadHandler`.
///
/// A handler either accepts every request group (no criteria set, like
/// `MemoryBufferPreDownloadHandler`) or defers to its
/// [`RequestGroupCriteria`].
pub struct PreDownloadHandler {
    criteria: Option<Box<dyn RequestGroupCriteria>>,
}

impl PreDownloadHandler {
    /// Creates a handler without criteria: [`can_handle`](Self::can_handle)
    /// always returns true.
    pub fn new() -> Self {
        Self { criteria: None }
    }

    /// Creates a handler with the given criteria.
    pub fn with_criteria(criteria: Box<dyn RequestGroupCriteria>) -> Self {
        Self {
            criteria: Some(criteria),
        }
    }

    /// Sets the criteria (C++ `DownloadHandler::setCriteria`).
    pub fn set_criteria(&mut self, criteria: Box<dyn RequestGroupCriteria>) {
        self.criteria = Some(criteria);
    }

    /// Returns true when this handler can process the given request group
    /// (C++ `DownloadHandler::canHandle`): true when no criteria is set,
    /// otherwise the criteria decides. A null request group with criteria
    /// never matches.
    pub fn can_handle(&self, request_group: Option<&RequestGroup>) -> bool {
        match &self.criteria {
            None => true,
            Some(criteria) => criteria.match_group(request_group),
        }
    }
}

impl Default for PreDownloadHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// Mirrors `aria2::ContentTypeRequestGroupCriteria`: matches request groups
/// whose (single) file entry has one of the given extensions or content
/// type.
pub struct ContentTypeRequestGroupCriteria {
    content_types: Vec<String>,
    extensions: Vec<String>,
}

impl ContentTypeRequestGroupCriteria {
    /// `content_types` and `extensions` mirror the C++ null-terminated
    /// `const char* const*` arrays.
    pub fn new(content_types: Vec<String>, extensions: Vec<String>) -> Self {
        Self {
            content_types,
            extensions,
        }
    }
}

impl RequestGroupCriteria for ContentTypeRequestGroupCriteria {
    fn match_group(&self, request_group: Option<&RequestGroup>) -> bool {
        let Some(request_group) = request_group else {
            return false;
        };
        let Some(download_context) = &request_group.download_context else {
            return false;
        };
        let download_context = download_context.borrow();
        if download_context.get_file_entries().len() != 1 {
            return false;
        }
        for extension in &self.extensions {
            if util::iends_with(&request_group.get_first_file_path(), extension) {
                return true;
            }
        }
        let content_type = download_context
            .get_first_file_entry()
            .map(|entry| entry.get_content_type())
            .unwrap_or("");
        for expected in &self.content_types {
            if util::strieq(content_type, expected) {
                return true;
            }
        }
        false
    }
}

/// Metalink file extensions (mirrors `getMetalinkExtensions`).
pub fn get_metalink_extensions() -> Vec<&'static str> {
    vec![
        ".metalink", // Metalink3Spec
        ".meta4",    // Metalink4Spec
    ]
}

/// Metalink Content-Types (mirrors `getMetalinkContentTypes`).
pub fn get_metalink_content_types() -> Vec<&'static str> {
    vec![
        "application/metalink4+xml", // Metalink4Spec
        "application/metalink+xml",  // Metalink3Spec
    ]
}

/// BitTorrent file extensions (mirrors `getBtExtensions`).
pub fn get_bt_extensions() -> Vec<&'static str> {
    vec![".torrent"]
}

/// BitTorrent Content-Types (mirrors `getBtContentTypes`).
pub fn get_bt_content_types() -> Vec<&'static str> {
    vec!["application/x-bittorrent"]
}

fn to_string_vec(items: Vec<&'static str>) -> Vec<String> {
    items.into_iter().map(String::from).collect()
}

/// Returns the pre-download handler for in-memory downloads
/// (C++ `getMemoryPreDownloadHandler`): no criteria, so it can handle any
/// download, including a null request group.
pub fn get_memory_pre_download_handler() -> PreDownloadHandler {
    PreDownloadHandler::new()
}

/// Returns the pre-download handler for Metalink documents
/// (C++ `getMetalinkPreDownloadHandler`).
pub fn get_metalink_pre_download_handler() -> PreDownloadHandler {
    PreDownloadHandler::with_criteria(Box::new(ContentTypeRequestGroupCriteria::new(
        to_string_vec(get_metalink_content_types()),
        to_string_vec(get_metalink_extensions()),
    )))
}

/// Returns the pre-download handler for BitTorrent documents
/// (C++ `getBtPreDownloadHandler`).
pub fn get_bt_pre_download_handler() -> PreDownloadHandler {
    PreDownloadHandler::with_criteria(Box::new(ContentTypeRequestGroupCriteria::new(
        to_string_vec(get_bt_content_types()),
        to_string_vec(get_bt_extensions()),
    )))
}