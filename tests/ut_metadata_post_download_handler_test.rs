// Migrated from aria2 test/UTMetadataPostDownloadHandlerTest.cc
//
// The C++ test writes the metadata through a ByteArrayDiskWriterFactory on
// the request group's piece storage; this port's RequestGroup does not model
// a disk writer factory, so the test writes the downloaded "metadata file"
// directly to the first file entry's path (the same deviation the metalink
// post-download handler test takes). The followedBy/following GID links are
// not modeled by this port's RequestGroup either and are therefore not
// asserted here.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use sha1::{Digest, Sha1};

use aria2_rs::bittorrent::helper::{self, TorrentAttribute};
use aria2_rs::bittorrent::ut_metadata_post_download_handler::UTMetadataPostDownloadHandler;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;
use aria2_rs::util;

/// Creates a unique temp directory for one test run.
fn temp_out_dir(tag: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ut_metadata_pdh_{}_{}_{}",
        tag,
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

/// Builds the download context used by the metadata download.
fn make_dctx(metadata_path: &str, info_hash: &[u8]) -> DownloadContext {
    let mut dctx = DownloadContext::with_params(0, METADATA.len() as u64, metadata_path);
    let mut attrs = TorrentAttribute::default();
    attrs.info_hash = info_hash.to_vec();
    attrs.announce_list = vec![vec!["http://tracker".to_string()]];
    dctx.set_torrent_attrs(attrs);
    dctx
}

/// The metadata used by the C++ test: the bencoded `info` dictionary of a
/// single-file torrent (length 384, piece length 128, 3 piece hashes).
const METADATA: &str = "d6:lengthi384e4:name19:aria2-0.8.2.tar.bz212:piece lengthi128e\
6:pieces60:\
AAAAAAAAAAAAAAAAAAAABBBBBBBBBBBBBBBBBBBBCCCCCCCCCCCCCCCCCCCCe";

/// Mirrors UTMetadataPostDownloadHandlerTest::testCanHandle.
///
/// Creates a UTMetadataPostDownloadHandler. Creates a DownloadContext
/// and RequestGroup with a test output directory. Without BT attributes,
/// asserts can_handle returns false. Sets the torrent attributes to a
/// TorrentAttribute with empty metadata, asserts can_handle returns true.
/// Sets metadata to a non-empty string, asserts can_handle returns false
/// (metadata already present).
#[test]
fn test_can_handle() {
    let out_dir = temp_out_dir("can_handle");
    let mut option = Options::new();
    option.put("dir", &out_dir);
    let handler = UTMetadataPostDownloadHandler::new();

    // Download context without BT attributes: cannot handle.
    let dctx = DownloadContext::with_params(0, 0, &util::apply_dir(&out_dir, "something"));
    let mut rg = RequestGroup::new(0, option);
    rg.set_download_context(Rc::new(RefCell::new(dctx)));
    assert!(!handler.can_handle(&rg));

    // Torrent attributes with empty metadata: metadata still needed.
    rg.download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .set_torrent_attrs(TorrentAttribute::default());
    assert!(handler.can_handle(&rg));

    // Only checks whether metadata is empty or not.
    rg.download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .get_torrent_attrs_mut()
        .unwrap()
        .metadata = b"metadata".to_vec();
    assert!(!handler.can_handle(&rg));
}

/// Mirrors UTMetadataPostDownloadHandlerTest::testGetNextRequestGroups.
///
/// Sets up a DownloadContext with a metadata file and attributes (info
/// hash + announce list). Computes the SHA-1 info hash of the metadata
/// (bencoded dictionary with length, name, piece length, and pieces).
/// Writes the metadata to the file. Calls get_next_request_groups and
/// asserts: 1 result is returned; the new DownloadContext has the same
/// info hash; the announce list is ["http://tracker"]; the option
/// directory matches; the torrent file does not exist (not saved by
/// default). Re-runs with bt-save-metadata set to true; asserts the
/// torrent file now exists. Re-runs with bad metadata (missing pieces
/// field); asserts an error is returned.
#[test]
fn test_get_next_request_groups() {
    let out_dir = temp_out_dir("next_request_groups");
    let metadata_path = util::apply_dir(&out_dir, "something");
    let mut hasher = Sha1::new();
    hasher.update(METADATA.as_bytes());
    let info_hash: Vec<u8> = hasher.finalize().to_vec();
    let trfile = util::apply_dir(
        &out_dir,
        &format!("{}.torrent", util::to_hex(&info_hash)),
    );
    if std::path::Path::new(&trfile).exists() {
        std::fs::remove_file(&trfile).unwrap();
    }

    let mut option = Options::new();
    option.put("dir", &out_dir);

    let dctx = make_dctx(&metadata_path, &info_hash);

    // The "download" wrote the metadata to the file.
    std::fs::write(&metadata_path, METADATA.as_bytes()).unwrap();

    let rg = RequestGroup::new(0, option.clone());
    let mut rg = rg;
    rg.set_download_context(Rc::new(RefCell::new(dctx)));

    let handler = UTMetadataPostDownloadHandler::new();
    let mut results: Vec<RequestGroup> = Vec::new();
    handler
        .get_next_request_groups(&mut results, &rg)
        .expect("get_next_request_groups");

    assert_eq!(results.len(), 1);
    {
        let new_rg = &results[0];
        let new_dctx = new_rg.download_context.as_ref().unwrap();
        let new_dctx = new_dctx.borrow();
        let new_attrs = helper::get_torrent_attrs(&new_dctx);
        assert_eq!(
            helper::get_info_hash_string(&new_dctx),
            util::to_hex(&info_hash)
        );
        assert_eq!(new_attrs.announce_list.len(), 1);
        assert_eq!(new_attrs.announce_list[0], vec!["http://tracker".to_string()]);
        assert_eq!(new_rg.get_option().get("dir"), Some(out_dir.as_str()));
    }
    assert!(!std::path::Path::new(&trfile).exists());

    // Re-run with bt-save-metadata enabled: the torrent file is saved.
    let mut save_option = option.clone();
    save_option.put("bt-save-metadata", "true");
    let rg = RequestGroup::new(0, save_option);
    let mut rg = rg;
    rg.set_download_context(Rc::new(RefCell::new(make_dctx(
        &metadata_path,
        &info_hash,
    ))));
    let mut results: Vec<RequestGroup> = Vec::new();
    handler
        .get_next_request_groups(&mut results, &rg)
        .expect("get_next_request_groups with save");
    assert!(std::path::Path::new(&trfile).exists());

    // See failure with bad metadata (missing pieces field).
    let bad_metadata = "d6:lengthi384e4:name19:aria2-0.8.2.tar.bz212:piece lengthi128e";
    std::fs::write(&metadata_path, bad_metadata.as_bytes()).unwrap();
    let mut results: Vec<RequestGroup> = Vec::new();
    let result = handler.get_next_request_groups(&mut results, &rg);
    assert!(result.is_err());
}