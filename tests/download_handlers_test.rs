// Migrated from aria2 test/DownloadHandlersTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::download_context::DownloadContext;
use aria2_rs::download_handlers::{
    get_bt_pre_download_handler, get_metalink_pre_download_handler,
    get_memory_pre_download_handler,
};
use aria2_rs::file_entry::FileEntry;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

/// Builds a RequestGroup with a single file entry at `path` and the given
/// content type, mirroring the C++ test setup.
fn make_request_group(path: &str, content_type: &str) -> RequestGroup {
    let mut rg = RequestGroup::new(1, Options::new());
    let mut dctx = DownloadContext::new(0, 0);
    let mut entry = FileEntry::new(path, 0, 0);
    if !content_type.is_empty() {
        entry.set_content_type(content_type);
    }
    dctx.set_file_entries(vec![entry]);
    rg.set_download_context(Rc::new(RefCell::new(dctx)));
    rg
}

/// C++ `testGetMemoryPreDownloadHandler`.
///
/// The in-memory pre-download handler returned by
/// `getMemoryPreDownloadHandler()` can handle any download (its `canHandle`
/// returns true even for a null request group).
#[test]
fn test_get_memory_pre_download_handler() {
    let handler = get_memory_pre_download_handler();
    assert!(handler.can_handle(None));
    let rg = make_request_group("/path/to/file", "");
    assert!(handler.can_handle(Some(&rg)));
}

/// C++ `testGetMetalinkPreDownloadHandler_extension` (requires ENABLE_METALINK).
///
/// The metalink pre-download handler's `canHandle` returns true when the
/// download's file name has a `.metalink` extension, and false for any other
/// extension (e.g. `.metalink2`).
#[test]
fn test_get_metalink_pre_download_handler_extension() {
    let handler = get_metalink_pre_download_handler();

    // .metalink extension matches.
    let rg = make_request_group("/path/to/file.metalink", "");
    assert!(handler.can_handle(Some(&rg)));

    // .metalink2 does not match.
    let rg = make_request_group("/path/to/file.metalink2", "");
    assert!(!handler.can_handle(Some(&rg)));

    // No criteria match for a null request group.
    assert!(!handler.can_handle(None));
}

/// C++ `testGetMetalinkPreDownloadHandler_contentType` (requires ENABLE_METALINK).
///
/// The metalink pre-download handler's `canHandle` returns true when the file
/// entry's content type is `application/metalink+xml`, and false for any other
/// content type (e.g. `application/octet-stream`).
#[test]
fn test_get_metalink_pre_download_handler_content_type() {
    let handler = get_metalink_pre_download_handler();

    // application/metalink+xml matches.
    let rg = make_request_group("/path/to/file", "application/metalink+xml");
    assert!(handler.can_handle(Some(&rg)));

    // application/octet-stream does not match.
    let rg = make_request_group("/path/to/file", "application/octet-stream");
    assert!(!handler.can_handle(Some(&rg)));
}

/// C++ `testGetBtPreDownloadHandler_extension` (requires ENABLE_BITTORRENT).
///
/// The BitTorrent pre-download handler's `canHandle` returns true when the
/// download's file name has a `.torrent` extension, and false for any other
/// extension (e.g. `.torrent2`).
#[test]
fn test_get_bt_pre_download_handler_extension() {
    let handler = get_bt_pre_download_handler();

    // .torrent extension matches.
    let rg = make_request_group("/path/to/file.torrent", "");
    assert!(handler.can_handle(Some(&rg)));

    // .torrent2 does not match.
    let rg = make_request_group("/path/to/file.torrent2", "");
    assert!(!handler.can_handle(Some(&rg)));

    // No criteria match for a null request group.
    assert!(!handler.can_handle(None));
}

/// C++ `testGetBtPreDownloadHandler_contentType` (requires ENABLE_BITTORRENT).
///
/// The BitTorrent pre-download handler's `canHandle` returns true when the file
/// entry's content type is `application/x-bittorrent`, and false for any other
/// content type (e.g. `application/octet-stream`).
#[test]
fn test_get_bt_pre_download_handler_content_type() {
    let handler = get_bt_pre_download_handler();

    // application/x-bittorrent matches.
    let rg = make_request_group("/path/to/file", "application/x-bittorrent");
    assert!(handler.can_handle(Some(&rg)));

    // application/octet-stream does not match.
    let rg = make_request_group("/path/to/file", "application/octet-stream");
    assert!(!handler.can_handle(Some(&rg)));
}