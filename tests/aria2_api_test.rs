// Migrated from aria2-src/test/Aria2ApiTest.cc
//
// Tests for the aria2 C API (aria2api.h): session creation, adding
// URI/metalink/torrent downloads, pause/unpause/remove, position
// changes, option changes (per-download and global) and download
// result handling.
//
// The API surface lives in `aria2_rs::aria2_api`, a thin Rustic owner
// (`Session`) built on the already-landed core types (RequestGroupMan,
// RequestGroup, DownloadResult, Options, OptionParser). Methods return
// C-API-style codes (0 success, -1 failure) and hand GIDs back through
// out-params.

use aria2_rs::aria2_api::{create_download_result, is_null, KeyVal, Session, DownloadStatus};
use aria2_rs::request_group::ErrorCode;
use aria2_rs::request_group_man::OffsetMode;

/// Resolves a fixture under the sibling `aria2-src/test/` directory.
fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

/// Builds a `KeyVals` (C++ `std::vector<std::pair<std::string, std::string>>`).
fn kv(pairs: &[(&str, &str)]) -> Vec<KeyVal> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// Mirrors the C++ `setUp()`: `sessionNew({{"no-conf", "true"}}, config)`.
fn new_session() -> Session {
    Session::new(&kv(&[("no-conf", "true")]))
}

/// Mirrors Aria2ApiTest::testAddUri.
///
/// Adding the URI "http://localhost/1" with no options succeeds (0)
/// and yields a non-null gid. The download handle reports 1 file, with
/// exactly 1 URI equal to the input URI. Adding with an invalid option
/// ("file-allocation"="foo") fails (-1).
#[test]
fn test_add_uri() {
    let mut session = new_session();
    let uris = vec!["http://localhost/1".to_string()];
    let options: Vec<KeyVal> = Vec::new();
    let mut gid: u64 = 0;
    assert_eq!(0, session.add_uri(&uris, &options, -1, &mut gid));
    assert!(!is_null(gid));

    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!(1, hd.get_num_files());
        let file = hd.get_file(1).expect("file 1");
        assert_eq!(1, file.uris.len());
        assert_eq!("http://localhost/1", file.uris[0].uri);
    }

    // Adding with an invalid option fails.
    let options = kv(&[("file-allocation", "foo")]);
    let mut gid2: u64 = 0;
    assert_eq!(-1, session.add_uri(&uris, &options, -1, &mut gid2));
}

/// Mirrors Aria2ApiTest::testAddMetalink.
///
/// Adding the metalink file test/metalink4.xml: when Metalink support
/// is enabled, addMetalink succeeds (0) and returns 2 gids when
/// BitTorrent support is enabled, else 1 gid. When Metalink support is
/// disabled, addMetalink fails (-1). Adding with an invalid option
/// ("file-allocation"="foo") fails (-1).
#[test]
fn test_add_metalink() {
    let mut session = new_session();
    let metalink_path = test_dir("metalink4.xml");
    let mut gids: Vec<u64> = Vec::new();
    let options: Vec<KeyVal> = Vec::new();
    // Metalink and BitTorrent support are always enabled in this port, so
    // the single metalink file (1 file entry + 1 torrent metaurl) yields 2 gids.
    assert_eq!(0, session.add_metalink(&metalink_path, &options, -1, &mut gids));
    assert_eq!(2, gids.len());

    // Adding with an invalid option fails.
    gids.clear();
    let options = kv(&[("file-allocation", "foo")]);
    assert_eq!(-1, session.add_metalink(&metalink_path, &options, -1, &mut gids));
}

/// Mirrors Aria2ApiTest::testAddTorrent.
///
/// Adding the torrent file test/test.torrent: when BitTorrent support
/// is enabled, addTorrent succeeds (0) and yields a non-null gid;
/// adding with an invalid option ("file-allocation"="foo") fails
/// (-1). When BitTorrent support is disabled, addTorrent fails (-1).
#[test]
fn test_add_torrent() {
    let mut session = new_session();
    let torrent_path = test_dir("test.torrent");
    let mut gid: u64 = 0;
    let options: Vec<KeyVal> = Vec::new();
    // BitTorrent support is always enabled in this port.
    assert_eq!(0, session.add_torrent(&torrent_path, &[], &options, -1, &mut gid));
    assert!(!is_null(gid));

    // Adding with an invalid option fails.
    let options = kv(&[("file-allocation", "foo")]);
    let mut gid2: u64 = 0;
    assert_eq!(-1, session.add_torrent(&torrent_path, &[], &options, -1, &mut gid2));
}

/// Mirrors Aria2ApiTest::testRemovePause.
///
/// After adding "http://localhost/1", its status is DOWNLOAD_WAITING.
/// pauseDownload with gid 0 fails (-1); pausing the real gid succeeds
/// (0) and its status becomes DOWNLOAD_PAUSED. unpauseDownload with
/// gid 0 fails (-1); unpausing the real gid succeeds (0) and its
/// status returns to DOWNLOAD_WAITING. removeDownload with gid 0 fails
/// (-1); removing the real gid succeeds (0) and its handle is gone.
#[test]
fn test_remove_pause() {
    let mut session = new_session();
    let uris = vec!["http://localhost/1".to_string()];
    let options: Vec<KeyVal> = Vec::new();
    let mut gid: u64 = 0;
    assert_eq!(0, session.add_uri(&uris, &options, -1, &mut gid));

    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!(DownloadStatus::Waiting, hd.get_status());
    }

    assert_eq!(-1, session.pause_download(0, false));
    assert_eq!(0, session.pause_download(gid, false));
    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!(DownloadStatus::Paused, hd.get_status());
    }

    assert_eq!(-1, session.unpause_download(0));
    assert_eq!(0, session.unpause_download(gid));
    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!(DownloadStatus::Waiting, hd.get_status());
    }

    assert_eq!(-1, session.remove_download(0, false));
    assert_eq!(0, session.remove_download(gid, false));
    assert!(session.get_download_handle(gid).is_none());
}

/// Mirrors Aria2ApiTest::testChangePosition.
///
/// After adding 10 downloads of "http://localhost/": changePosition
/// with gid 0 fails (-1); moving gids[4] by offset -2 (OFFSET_MODE_CUR)
/// returns position 2; setting it to 5 (OFFSET_MODE_SET) returns 5;
/// moving it by offset -2 from the end (OFFSET_MODE_END) returns 7.
#[test]
fn test_change_position() {
    let mut session = new_session();
    let n = 10;
    let mut gids: Vec<u64> = Vec::new();
    let uris = vec!["http://localhost/".to_string()];
    let options: Vec<KeyVal> = Vec::new();
    for _ in 0..n {
        let mut gid: u64 = 0;
        assert_eq!(0, session.add_uri(&uris, &options, -1, &mut gid));
        gids.push(gid);
    }
    assert_eq!(-1, session.change_position(0, -2, OffsetMode::Cur));
    assert_eq!(2, session.change_position(gids[4], -2, OffsetMode::Cur));
    assert_eq!(5, session.change_position(gids[4], 5, OffsetMode::Set));
    assert_eq!(7, session.change_position(gids[4], -2, OffsetMode::End));
}

/// Mirrors Aria2ApiTest::testChangeOption.
///
/// Adding "http://localhost/1" with option dir="mydownload" succeeds.
/// The handle reports 1 file with 1 URI; getOption("dir") returns
/// "mydownload", getOption("unknown") is empty, getOptions() contains
/// ("dir", "mydownload"), and hidden options (startup-idle-time) are
/// not returned. changeOption with gid 0 fails (-1). Changing dir to
/// "newlocation" succeeds (0) and is reflected in the handle. Changing
/// with an invalid option ("file-allocation"="foo") fails (-1).
#[test]
fn test_change_option() {
    let mut session = new_session();
    let uris = vec!["http://localhost/1".to_string()];
    let mut options = kv(&[("dir", "mydownload")]);
    let mut gid: u64 = 0;
    assert_eq!(0, session.add_uri(&uris, &options, -1, &mut gid));

    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!(1, hd.get_num_files());
        let file = hd.get_file(1).expect("file 1");
        assert_eq!(1, file.uris.len());
        assert_eq!("http://localhost/1", file.uris[0].uri);

        assert_eq!("mydownload", hd.get_option("dir"));
        assert!(hd.get_option("unknown").is_empty());
        let retopts = hd.get_options();
        assert!(retopts.contains(&("dir".to_string(), "mydownload".to_string())));
        // Don't return hidden option.
        assert!(hd.get_option("startup-idle-time").is_empty());
    }

    // failure with null gid
    assert_eq!(-1, session.change_option(0, &options));
    // change option
    options = kv(&[("dir", "newlocation")]);
    assert_eq!(0, session.change_option(gid, &options));
    {
        let hd = session.get_download_handle(gid).expect("download handle");
        assert_eq!("newlocation", hd.get_option("dir"));
    }
    // failure with bad option value
    options = kv(&[("file-allocation", "foo")]);
    assert_eq!(-1, session.change_option(gid, &options));
}

/// Mirrors Aria2ApiTest::testChangeGlobalOption.
///
/// getGlobalOption("file-allocation") equals the option default
/// value. changeGlobalOption with file-allocation="none" succeeds (0)
/// and the value becomes "none". Hidden options
/// (startup-idle-time) return empty. Changing to an invalid value
/// ("foo") fails (-1).
#[test]
fn test_change_global_option() {
    let mut session = new_session();
    // getGlobalOption returns the option's default value. The file-allocation
    // default is V_PREALLOC ("prealloc").
    assert_eq!("prealloc", session.get_global_option("file-allocation"));

    let options = kv(&[("file-allocation", "none")]);
    assert_eq!(0, session.change_global_option(&options));
    assert_eq!("none", session.get_global_option("file-allocation"));
    // Don't return hidden option.
    assert!(session.get_global_option("startup-idle-time").is_empty());
    // failure with bad option value
    let options = kv(&[("file-allocation", "foo")]);
    assert_eq!(-1, session.change_global_option(&options));
}

/// Mirrors Aria2ApiTest::testDownloadResultDH.
///
/// Two download results are created (TIME_OUT for
/// "http://example.org/timeout" with option dir="mydownload", and
/// NETWORK_PROBLEM for "http://example.org/network") and added to the
/// request group manager. The handle for the first result has status
/// DOWNLOAD_ERROR, error code TIME_OUT, getOption("dir") returns
/// "mydownload", hidden options are not returned, and getOptions()
/// contains ("dir", "mydownload").
#[test]
fn test_download_result_dh() {
    let mut session = new_session();
    let mut dr1 = create_download_result(ErrorCode::TIME_OUT, "http://example.org/timeout");
    dr1.option.put("dir", "mydownload");
    let dr2 = create_download_result(ErrorCode::NETWORK_PROBLEM, "http://example.org/network");
    let dr1_gid = dr1.gid;
    session.add_download_result(dr1);
    session.add_download_result(dr2);

    {
        let hd = session.get_download_handle(dr1_gid).expect("download handle");
        assert_eq!(DownloadStatus::Error, hd.get_status());
        // error_code::TIME_OUT == 2
        assert_eq!(2, hd.get_error_code());
        assert_eq!("mydownload", hd.get_option("dir"));
        // Don't return hidden option.
        assert!(hd.get_option("startup-idle-time").is_empty());
        let retopts = hd.get_options();
        assert!(retopts.contains(&("dir".to_string(), "mydownload".to_string())));
    }
}