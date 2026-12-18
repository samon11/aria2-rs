// Migrated from aria2 test/FeedbackURISelectorTest.cc
//
// The feedback_uri_selector module (FeedbackURISelector, ServerStat,
// ServerStatMan) did not exist in aria2-rs when this file was stubbed; it is
// now implemented in src/feedback_uri_selector.rs, backed by the existing
// src/bittorrent/server_stat.rs and src/bittorrent/server_stat_man.rs
// modules.
//
// Note on fixture construction: the C++ test builds the ServerStatMan and
// the selector in setUp() and adds ServerStats afterwards. Here the stats
// are added to the local ServerStatMan before it is wrapped in an Rc and
// handed to the selector; the selector only reads through it (find), so the
// observable behavior is identical.

use std::rc::Rc;

use aria2_rs::bittorrent::server_stat::ServerStat;
use aria2_rs::bittorrent::server_stat_man::ServerStatMan;
use aria2_rs::feedback_uri_selector::FeedbackURISelector;
use aria2_rs::file_entry::FileEntry;

/// Mirrors the C++ fixture's FileEntry: URIs
/// ["http://alpha/file", "ftp://alpha/file", "http://bravo/file"].
fn file_entry_with_uris() -> FileEntry {
    let mut file_entry = FileEntry::new("/dev/null", 0, 0);
    file_entry.set_uris(&[
        "http://alpha/file".to_string(),
        "ftp://alpha/file".to_string(),
        "http://bravo/file".to_string(),
    ]);
    assert_eq!(file_entry.get_remaining_uris().len(), 3);
    file_entry
}

/// Builds a FeedbackURISelector over a fresh, empty ServerStatMan.
fn fresh_selector() -> FeedbackURISelector {
    FeedbackURISelector::new(Rc::new(ServerStatMan::new()))
}

/// Mirrors FeedbackURISelectorTest::testSelect_withoutServerStat.
///
/// With no ServerStat entries and no usedHosts, select returns the first
/// URI: "http://alpha/file". The file entry then has 2 remaining URIs.
#[test]
fn test_select_without_server_stat() {
    let mut file_entry = file_entry_with_uris();
    let sel = fresh_selector();
    let used_hosts: Vec<(usize, String)> = Vec::new();
    // Without ServerStat and usedHosts, selector returns first URI
    let uri = sel.select(&mut file_entry, &used_hosts);
    assert_eq!(uri, "http://alpha/file");
    assert_eq!(file_entry.get_remaining_uris().len(), 2);
}

/// Mirrors FeedbackURISelectorTest::testSelect.
///
/// Registers ServerStats with download speeds: bravo/http = 100000,
/// alpha/ftp = 80000, alpha/http = 180000 but marked with error. With no
/// usedHosts:
/// - first select -> "http://bravo/file" (highest speed among non-error
///   hosts); 2 remaining URIs
/// - second select -> "ftp://alpha/file"; 1 remaining URI
#[test]
fn test_select() {
    let mut file_entry = file_entry_with_uris();

    let mut bravo = ServerStat::new("bravo", "http");
    bravo.update_download_speed(100000);
    let mut alpha_ftp = ServerStat::new("alpha", "ftp");
    alpha_ftp.update_download_speed(80000);
    let mut alpha_http = ServerStat::new("alpha", "http");
    alpha_http.update_download_speed(180000);
    alpha_http.set_error();
    let used_hosts: Vec<(usize, String)> = Vec::new();

    let mut ssm = ServerStatMan::new();
    ssm.add(Rc::new(bravo));
    ssm.add(Rc::new(alpha_ftp));
    ssm.add(Rc::new(alpha_http));
    let sel = FeedbackURISelector::new(Rc::new(ssm));

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "http://bravo/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 2);

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "ftp://alpha/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 1);
}

/// Mirrors FeedbackURISelectorTest::testSelect_withUsedHosts.
///
/// usedHosts = [(1, "bravo"), (2, "alpha")] (host used counts). Without any
/// ServerStat, select prefers the least-recently/most-available used host:
/// - 1st select -> "http://bravo/file" (2 remaining URIs)
/// - 2nd select -> "http://alpha/file" (1 remaining URI)
/// - 3rd select -> "ftp://alpha/file" (0 remaining URIs)
#[test]
fn test_select_with_used_hosts() {
    let mut file_entry = file_entry_with_uris();
    let sel = fresh_selector();
    let used_hosts: Vec<(usize, String)> =
        vec![(1, "bravo".to_string()), (2, "alpha".to_string())];

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "http://bravo/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 2);

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "http://alpha/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 1);

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "ftp://alpha/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 0);
}

/// Mirrors FeedbackURISelectorTest::testSelect_skipErrorHost.
///
/// Both alpha ServerStats (http and ftp) are marked with error. Select must
/// skip the errored host entirely and return "http://bravo/file", leaving 2
/// remaining URIs.
#[test]
fn test_select_skip_error_host() {
    let mut file_entry = file_entry_with_uris();

    let mut alpha_http = ServerStat::new("alpha", "http");
    alpha_http.set_error();
    let mut alpha_ftp = ServerStat::new("alpha", "ftp");
    alpha_ftp.set_error();
    let used_hosts: Vec<(usize, String)> = Vec::new();

    let mut ssm = ServerStatMan::new();
    ssm.add(Rc::new(alpha_http));
    ssm.add(Rc::new(alpha_ftp));
    let sel = FeedbackURISelector::new(Rc::new(ssm));

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "http://bravo/file"
    );
    assert_eq!(file_entry.get_remaining_uris().len(), 2);
}