// Migrated from aria2 test/SessionSerializerTest.cc

//! Test-first migration of the C++ SessionSerializer tests.
//!
//! The C++ suite exercises `SessionSerializer::save`, which persists the
//! download state (download results and active request groups) to a file.
//! The Rust library has neither `SessionSerializer` nor the supporting
//! `RequestGroupMan`/`DownloadResult`/`DownloadEngine` machinery yet, so
//! each test is a placeholder documenting the expected behavior.

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::download_helper;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::group_id::GroupId;
use aria2_rs::metadata_info::MetadataInfo;
use aria2_rs::option::Options;
use aria2_rs::request_group::{DownloadResult, ErrorCode, RequestGroup};
use aria2_rs::request_group_man::RequestGroupMan;
use aria2_rs::session_serializer::SessionSerializer;

/// Mirrors TestUtil::createDownloadResult: a DownloadResult with a single
/// FileEntry ("/tmp/path", length 1, index 0) whose remaining URIs hold
/// `uri`, a fresh GID, `belongsTo = 0` and an empty option set.
fn create_download_result(result: ErrorCode, uri: &str) -> DownloadResult {
    let mut entry = FileEntry::new("/tmp/path", 1, 0);
    entry.set_remaining_uris(vec![uri.to_string()]);
    let mut dr = DownloadResult::default();
    dr.gid = GroupId::create()
        .map(|g| g.get_numeric_id())
        .unwrap_or(0);
    dr.file_entries = vec![entry];
    dr.result = result;
    dr.belongs_to = 0;
    dr.in_memory_download = false;
    dr.option = Options::new();
    dr
}

// ---------------------------------------------------------------------------
// testSave
// ---------------------------------------------------------------------------

/// C++ `SessionSerializerTest::testSave` (enabled when BitTorrent and
/// Metalink support are compiled in) verifies the serialized session file
/// layout produced by `SessionSerializer::save`:
/// - Five request groups are created from a mix of URIs (HTTP, torrent file,
///   metalink file, magnet link); the fifth (magnet) is paused.
/// - Four download results are added: one REMOVED (must not be saved), one
///   TIME_OUT (`http://error`, with duplicate remaining/spent URIs that get
///   deduplicated), one FINISHED, and one FINISHED with the force-save
///   option (both must be saved).
/// - The saved file lists, for each saved download result, the deduplicated
///   tab-separated URIs line followed by ` gid=<hex>`, and for the
///   force-saved one also ` force-save=true`.
/// - Active request groups are saved as well: HTTP group with its two URIs
///   and `dir=/tmp`, the torrent group, the metalink group (whose saved GID
///   differs from the in-memory GID because local metalink downloads do not
///   save a meaningful GID), and the paused magnet group with `pause=true`.
#[test]
fn test_save() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let torrent_uri = format!("{}/test.torrent", test_dir);
    let meta4_uri = format!("{}/serialize_session.meta4", test_dir);
    let uris = vec![
        "http://localhost/file".to_string(),
        "http://mirror/file".to_string(),
        torrent_uri.clone(),
        meta4_uri.clone(),
        "magnet:?xt=urn:btih:248D0A1CD08284299DE78D5C1ED359BB46717D8C".to_string(),
    ];

    let mut option = Options::new();
    option.put("dir", "/tmp");
    let mut groups: Vec<RequestGroup> = Vec::new();
    download_helper::create_request_group_for_uri(&mut groups, &option, &uris, false, false, false)
        .expect("create_request_group_for_uri failed");
    assert_eq!(groups.len(), 5);

    // The Rust download_helper/metalink modules do not attach MetadataInfo
    // yet (documented deviation in download_helper.rs), so the test body
    // replicates the C++ attachment:
    // - the torrent group gets MetadataInfo(own gid, torrent file URI)
    //   (C++ createBtRequestGroup: metaInfoUri is non-empty);
    // - the two metalink groups share ONE MetadataInfo with a fresh random
    //   GID and the metalink file URI (C++ Metalink2RequestGroup::generate:
    //   "Downloads from local metalink file does not save neither its gid
    //   nor MetadataInfo's gid");
    // - the magnet group gets MetadataInfo(own gid, magnet link)
    //   (C++ createBtMagnetRequestGroup).
    let torrent_gid = groups[1].get_gid() as u64;
    groups[1].set_metadata_info(MetadataInfo::new(torrent_gid, &uris[2]));
    let mi_gid = GroupId::create()
        .map(|g| g.get_numeric_id())
        .unwrap_or(0);
    let shared_mi = MetadataInfo::new(mi_gid, &uris[3]);
    groups[2].set_metadata_info(shared_mi.clone());
    groups[3].set_metadata_info(shared_mi);
    let magnet_gid = groups[4].get_gid() as u64;
    groups[4].set_metadata_info(MetadataInfo::new(magnet_gid, &uris[4]));

    // The magnet group is paused; pause is an initial-option pref, so it is
    // persisted by writeOption (the C++ member pauseRequested stays false
    // because enable-rpc is not set).
    groups[4].option_mut().put("pause", "true");

    let group_gids: Vec<u64> = groups.iter().map(|g| g.get_gid() as u64).collect();

    option.put("max-download-result", "10");
    let rgs: Vec<Rc<RefCell<RequestGroup>>> = groups
        .into_iter()
        .map(|g| Rc::new(RefCell::new(g)))
        .collect();
    let mut rgman = RequestGroupMan::new(rgs, 1, option);

    let mut drs = vec![
        // REMOVED downloads will not be saved.
        create_download_result(ErrorCode::REMOVED, "http://removed"),
        create_download_result(ErrorCode::TIME_OUT, "http://error"),
        create_download_result(ErrorCode::FINISHED, "http://finished"),
        create_download_result(ErrorCode::FINISHED, "http://force-save"),
    ];
    let dr1_gid = drs[1].gid;
    let dr3_gid = drs[3].gid;
    // This URI will be discarded because same URI exists in remaining URIs.
    drs[1].file_entries[0].set_remaining_uris(vec![
        "http://error".to_string(),
        "http://error".to_string(),
        "http://error3".to_string(),
        "http://error".to_string(),
    ]);
    // This URI will be discarded because same URI exists in remaining URIs.
    let mut spent = drs[1].file_entries[0].get_spent_uris().to_vec();
    spent.push("http://error".to_string());
    spent.push("http://error2".to_string());
    // This URI will be discarded because same URI exists in remaining URIs.
    spent.push("http://error".to_string());
    drs[1].file_entries[0].set_spent_uris(spent);

    drs[3].option.put("force-save", "true");
    for dr in drs {
        rgman.add_download_result(dr);
    }

    // Move one group from the reserved list into the active list.
    let mut engine = ();
    rgman.fill_request_group_from_reserver(&mut engine);
    assert_eq!(rgman.get_request_groups().len(), 1);

    let out_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/output");
    std::fs::create_dir_all(out_dir).expect("failed to create test output directory");
    let filename = format!("{}/aria2_SessionSerializerTest_testSave", out_dir);
    let serializer = SessionSerializer::new(&rgman);
    assert!(serializer.save(&filename));

    let content = std::fs::read_to_string(&filename).expect("failed to read session file");
    // The file ends right after the last line (C++ asserts !ss after the
    // final getline).
    assert!(content.ends_with(" pause=true\n"));
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), 18);
    // TIME_OUT download result: deduplicated remaining+spent URIs.
    assert_eq!(lines[0], "http://error\thttp://error3\thttp://error2\t");
    assert_eq!(lines[1], format!(" gid={}", GroupId::to_hex(dr1_gid)));
    // finished and force-save option
    assert_eq!(lines[2], "http://force-save\t");
    assert_eq!(lines[3], format!(" gid={}", GroupId::to_hex(dr3_gid)));
    assert_eq!(lines[4], " force-save=true");
    // Check active download is also saved
    assert_eq!(
        lines[5],
        format!("{}\t{}\t", uris[0], uris[1])
    );
    assert_eq!(lines[6], format!(" gid={}", GroupId::to_hex(group_gids[0])));
    assert_eq!(lines[7], " dir=/tmp");
    // torrent group: MetadataInfo URI + the group's own GID.
    assert_eq!(lines[8], uris[2]);
    assert_eq!(lines[9], format!(" gid={}", GroupId::to_hex(group_gids[1])));
    assert_eq!(lines[10], " dir=/tmp");
    // metalink group: MetadataInfo URI + a random GID.
    assert_eq!(lines[11], uris[3]);
    // local metalink download does not save meaningful GID
    assert_ne!(lines[12], format!(" gid={}", GroupId::to_hex(group_gids[2])));
    assert_eq!(lines[12], format!(" gid={}", GroupId::to_hex(mi_gid)));
    assert_eq!(lines[13], " dir=/tmp");
    // magnet group
    assert_eq!(lines[14], uris[4]);
    assert_eq!(lines[15], format!(" gid={}", GroupId::to_hex(group_gids[4])));
    assert_eq!(lines[16], " dir=/tmp");
    assert_eq!(lines[17], " pause=true");
}

// ---------------------------------------------------------------------------
// testSaveErrorDownload
// ---------------------------------------------------------------------------

/// C++ `SessionSerializerTest::testSaveErrorDownload` verifies saving a
/// single errored download result: a TIME_OUT result for `http://error`
/// whose spent URIs are swapped into the remaining URIs, with an empty
/// request-group manager and `max-download-result=10`. `save()` returns
/// true and the file's first line is the tab-terminated URI
/// `"http://error\t"`.
#[test]
fn test_save_error_download() {
    let mut dr = create_download_result(ErrorCode::TIME_OUT, "http://error");
    // Swap the spent and remaining URI lists: the URI moves from remaining
    // to spent.
    let remaining = dr.file_entries[0].get_remaining_uris();
    let spent = dr.file_entries[0].get_spent_uris().to_vec();
    dr.file_entries[0].set_remaining_uris(spent);
    dr.file_entries[0].set_spent_uris(remaining);

    let mut option = Options::new();
    option.put("max-download-result", "10");
    let mut rgman = RequestGroupMan::new(Vec::new(), 1, option);
    rgman.add_download_result(dr);

    let out_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/output");
    std::fs::create_dir_all(out_dir).expect("failed to create test output directory");
    let filename = format!(
        "{}/aria2_SessionSerializerTest_testSaveErrorDownload",
        out_dir
    );
    let serializer = SessionSerializer::new(&rgman);
    assert!(serializer.save(&filename));

    let content = std::fs::read_to_string(&filename).expect("failed to read session file");
    let mut lines = content.lines();
    assert_eq!(lines.next().unwrap(), "http://error\t");
}