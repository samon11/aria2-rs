// Migrated from aria2 test/FileEntryTest.cc

use aria2_rs::file_entry::{FileEntry, InorderURISelector, URIResult};
use aria2_rs::request_group::ErrorCode;

/// Mirrors the C++ test helper `createFileEntry`.
fn create_file_entry() -> FileEntry {
    let mut file_entry = FileEntry::default();
    file_entry.set_uris(&[
        "http://localhost/aria2.zip".to_string(),
        "ftp://localhost/aria2.zip".to_string(),
        "http://mirror/aria2.zip".to_string(),
    ]);
    file_entry
}

/// C++ `testRemoveURIWhoseHostnameIs`.
///
/// Given a FileEntry with URIs
/// `["http://localhost/aria2.zip", "ftp://localhost/aria2.zip", "http://mirror/aria2.zip"]`,
/// calling `removeURIWhoseHostnameIs("localhost")` removes every URI whose host
/// matches "localhost". Exactly one URI remains: `"http://mirror/aria2.zip"`.
#[test]
fn test_remove_uri_whose_hostname_is() {
    let mut file_entry = create_file_entry();
    file_entry.remove_uri_whose_hostname_is("localhost");
    assert_eq!(file_entry.get_remaining_uris().len(), 1);
    assert_eq!(
        file_entry.get_remaining_uris()[0],
        "http://mirror/aria2.zip"
    );
}

/// C++ `testExtractURIResult`.
///
/// After adding URI results for
/// `http://timeout/file` (TIME_OUT), `http://finished/file` (FINISHED),
/// `http://timeout/file2` (TIME_OUT) and `http://unknownerror/file`
/// (UNKNOWN_ERROR), calling `extractURIResult(out, TIME_OUT)` moves only the
/// TIME_OUT entries into `out` (in insertion order) and leaves the FINISHED
/// and UNKNOWN_ERROR entries behind. A second extraction for TIME_OUT yields
/// nothing.
#[test]
fn test_extract_uri_result() {
    let mut file_entry = FileEntry::default();
    file_entry.add_uri_result("http://timeout/file", ErrorCode::TIME_OUT);
    file_entry.add_uri_result("http://finished/file", ErrorCode::FINISHED);
    file_entry.add_uri_result("http://timeout/file2", ErrorCode::TIME_OUT);
    file_entry.add_uri_result("http://unknownerror/file", ErrorCode::UnknownError);

    let mut res: Vec<URIResult> = Vec::new();
    file_entry.extract_uri_result(&mut res, ErrorCode::TIME_OUT);
    assert_eq!(res.len(), 2);
    assert_eq!(res[0].get_uri(), "http://timeout/file");
    assert_eq!(res[1].get_uri(), "http://timeout/file2");

    assert_eq!(file_entry.get_uri_results().len(), 2);
    assert_eq!(
        file_entry.get_uri_results()[0].get_uri(),
        "http://finished/file"
    );
    assert_eq!(
        file_entry.get_uri_results()[1].get_uri(),
        "http://unknownerror/file"
    );

    res.clear();

    file_entry.extract_uri_result(&mut res, ErrorCode::TIME_OUT);
    assert!(res.is_empty());
    assert_eq!(file_entry.get_uri_results().len(), 2);
}

/// C++ `testGetRequest`.
///
/// With URI reuse enabled and a default `maxConnectionPerServer` of 1,
/// `getRequest` hands out URIs round-robin across hosts, pooling a returned
/// request makes it reusable. After exhausting the first protocol per host,
/// raising `maxConnectionPerServer` to 2 allows the ftp URI on localhost to be
/// served again. Returns `None` once all URIs are exhausted.
#[test]
fn test_get_request() {
    let mut file_entry = create_file_entry();
    let selector = InorderURISelector;
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let req = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req.get_host(), "localhost");
    assert_eq!(req.get_protocol(), "http");
    file_entry.pool_request(&req);

    let req2nd = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req2nd.get_host(), "localhost");
    assert_eq!(req2nd.get_protocol(), "http");

    let req3rd = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req3rd.get_host(), "mirror");
    assert_eq!(req3rd.get_protocol(), "http");

    assert!(file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .is_none());

    file_entry.set_max_connection_per_server(2);

    let req5th = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req5th.get_host(), "localhost");
    assert_eq!(req5th.get_protocol(), "ftp");

    let req6th = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req6th.get_host(), "mirror");
    assert_eq!(req6th.get_protocol(), "http");

    assert!(file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .is_none());
}

/// C++ `testGetRequest_withoutUriReuse`.
///
/// With URI reuse disabled (`reuse = false`) and `maxConnectionPerServer` of 2,
/// each of the three URIs is handed out exactly once in order
/// (localhost/http, localhost/ftp, mirror/http); a fourth request returns
/// `None`.
#[test]
fn test_get_request_without_uri_reuse() {
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let mut file_entry = create_file_entry();
    file_entry.set_max_connection_per_server(2);
    let selector = InorderURISelector;
    let req = file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req.get_host(), "localhost");
    assert_eq!(req.get_protocol(), "http");

    let req2nd = file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req2nd.get_host(), "localhost");
    assert_eq!(req2nd.get_protocol(), "ftp");

    let req3rd = file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req3rd.get_host(), "mirror");
    assert_eq!(req3rd.get_protocol(), "http");

    assert!(file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .is_none());
}

/// C++ `testGetRequest_withUniqueProtocol`.
///
/// With `uniqueProtocol` enabled, only one URI per protocol is served per
/// host. The first request yields localhost/http and the second yields
/// mirror/http; a third returns `None`. The remaining URIs
/// (`ftp://localhost/aria2.zip`, `http://mirror/aria2.zip`) stay available.
#[test]
fn test_get_request_with_unique_protocol() {
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let mut file_entry = create_file_entry();
    file_entry.set_unique_protocol(true);
    let selector = InorderURISelector;
    let req = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req.get_host(), "localhost");
    assert_eq!(req.get_protocol(), "http");

    let req2nd = file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert_eq!(req2nd.get_host(), "mirror");
    assert_eq!(req2nd.get_protocol(), "http");

    assert!(file_entry
        .get_request(&selector, true, &used_hosts, "", "")
        .is_none());

    assert_eq!(file_entry.get_remaining_uris().len(), 2);
    assert_eq!(
        file_entry.get_remaining_uris()[0],
        "ftp://localhost/aria2.zip"
    );
    assert_eq!(
        file_entry.get_remaining_uris()[1],
        "http://mirror/aria2.zip"
    );
}

/// C++ `testGetRequest_withReferer`.
///
/// When a referer string is passed to `getRequest`, the returned request's
/// referer equals that string. When `"*"` is passed, the request's own URI is
/// used as its referer.
#[test]
fn test_get_request_with_referer() {
    let mut file_entry = create_file_entry();
    let selector = InorderURISelector;
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let req = file_entry
        .get_request(&selector, true, &used_hosts, "http://referer", "")
        .unwrap();
    assert_eq!(req.get_referer(), "http://referer");
    // URI is used as referer if "*" is given.
    let req = file_entry
        .get_request(&selector, true, &used_hosts, "*", "")
        .unwrap();
    assert_eq!(req.get_uri(), req.get_referer());
}

/// C++ `testReuseUri`.
///
/// After all URIs have been spent, `addURIResult` for a failed URI followed by
/// `reuseUri(ignore)` re-queues the URIs that are not in the `ignore` list.
/// With an empty ignore list, 2 URIs are restored; when "mirror" is ignored,
/// only `ftp://localhost/aria2.zip` is restored.
#[test]
fn test_reuse_uri() {
    let selector = InorderURISelector;
    let mut file_entry = create_file_entry();
    file_entry.set_max_connection_per_server(3);
    let num_uris = file_entry.get_remaining_uris().len();
    let used_hosts: Vec<(usize, String)> = Vec::new();
    for _ in 0..num_uris {
        file_entry.get_request(&selector, false, &used_hosts, "", "");
    }
    assert_eq!(file_entry.get_remaining_uris().len(), 0);
    file_entry.add_uri_result(
        "http://localhost/aria2.zip",
        ErrorCode::UnknownError,
    );
    let ignore: Vec<String> = Vec::new();
    file_entry.reuse_uri(&ignore);
    assert_eq!(file_entry.get_remaining_uris().len(), 2);
    let uris = file_entry.get_remaining_uris();
    assert_eq!(uris[0], "ftp://localhost/aria2.zip");
    assert_eq!(uris[1], "http://mirror/aria2.zip");
    for _ in 0..2 {
        file_entry.get_request(&selector, false, &used_hosts, "", "");
    }
    assert_eq!(file_entry.get_remaining_uris().len(), 0);
    let mut ignore = Vec::new();
    ignore.push("mirror".to_string());
    file_entry.reuse_uri(&ignore);
    assert_eq!(file_entry.get_remaining_uris().len(), 1);
    let uris = file_entry.get_remaining_uris();
    assert_eq!(uris[0], "ftp://localhost/aria2.zip");
}

/// C++ `testAddUri`.
///
/// `addUri("http://good")` succeeds while `addUri("bad")` is rejected.
/// A URI containing characters that must be percent-encoded
/// (`<`, spaces, etc.) is accepted and stored with the proper percent-encoding.
#[test]
fn test_add_uri() {
    let mut file = FileEntry::default();
    assert!(file.add_uri("http://good"));
    assert!(!file.add_uri("bad"));
    // Test for percent-encode
    assert!(file.add_uri(
        "http://host:80/file<with%2 %20space/file with space;param%?a=/?"
    ));

    assert_eq!(
        file.get_remaining_uris()[1],
        "http://host:80/file%3Cwith%2%20%20space/file%20with%20space;param%?a=/?"
    );
}

/// C++ `testAddUris`.
///
/// Adding a slice of URIs where one is invalid (`"bad"`) and one is valid
/// (`"http://good"`) adds only the valid one, returning a count of 1.
#[test]
fn test_add_uris() {
    let mut file = FileEntry::default();
    let uris = ["bad", "http://good"];
    assert_eq!(file.add_uris(&uris), 1);
}

/// C++ `testInsertUri`.
///
/// `insertUri(uri, index)` inserts a URI at the given position, clamping the
/// index to the current size when it exceeds it. Verifies the resulting order
/// and that inserted URIs are percent-encoded as needed.
#[test]
fn test_insert_uri() {
    let mut file = FileEntry::default();
    assert!(file.insert_uri("http://example.org/1", 0));
    assert!(file.insert_uri("http://example.org/2", 0));
    assert!(file.insert_uri("http://example.org/3", 1));
    assert!(file.insert_uri("http://example.org/4", 5));
    let uris = file.get_remaining_uris();
    assert_eq!(uris[0], "http://example.org/2");
    assert_eq!(uris[1], "http://example.org/3");
    assert_eq!(uris[2], "http://example.org/1");
    assert_eq!(uris[3], "http://example.org/4");
    // Test for percent-encode
    assert!(file.insert_uri(
        "http://host:80/file<with%2 %20space/file with space;param%?a=/?",
        0
    ));

    assert_eq!(
        file.get_remaining_uris()[0],
        "http://host:80/file%3Cwith%2%20%20space/file%20with%20space;param%?a=/?"
    );
}

/// C++ `testRemoveUri`.
///
/// `removeUri` removes a URI from the remaining set, removes it from the spent
/// set (marking any in-flight request for removal), and removes pooled
/// requests for that URI. Removing a URI that is not present returns `false`.
#[test]
fn test_remove_uri() {
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let selector = InorderURISelector;
    let mut file = FileEntry::default();
    assert!(file.add_uri("http://example.org/"));
    assert!(file.remove_uri("http://example.org/"));
    assert!(file.get_remaining_uris().is_empty());
    assert!(!file.remove_uri("http://example.org/"));

    assert!(file.add_uri("http://example.org/"));
    let example_org_req = file
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    assert!(!example_org_req.removal_requested());
    assert_eq!(file.get_spent_uris().len(), 1);
    assert!(file.remove_uri("http://example.org/"));
    assert!(file.get_spent_uris().is_empty());
    assert!(example_org_req.removal_requested());
    file.pool_request(&example_org_req);
    assert_eq!(file.count_pooled_request(), 0);

    assert!(file.add_uri("http://example.org/"));
    let example_org_req = file
        .get_request(&selector, true, &used_hosts, "", "")
        .unwrap();
    file.pool_request(&example_org_req);
    assert_eq!(file.count_pooled_request(), 1);
    assert!(file.remove_uri("http://example.org/"));
    assert_eq!(file.count_pooled_request(), 0);
    assert!(file.get_spent_uris().is_empty());

    assert!(file.add_uri("http://example.org/"));
    assert!(!file.remove_uri("http://example.net"));
}

/// C++ `testPutBackRequest`.
///
/// `putBackRequest` returns pooled requests to the remaining-URI list. After
/// spending two URIs and pooling one back, the remaining list is restored to
/// all three URIs in their original relative order.
#[test]
fn test_put_back_request() {
    let mut file_entry = create_file_entry();
    let selector = InorderURISelector;
    let used_hosts: Vec<(usize, String)> = Vec::new();
    let _req1 = file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .unwrap();
    let req2 = file_entry
        .get_request(&selector, false, &used_hosts, "", "")
        .unwrap();
    assert_eq!(file_entry.get_remaining_uris().len(), 1);
    file_entry.pool_request(&req2);
    file_entry.put_back_request();
    let uris = file_entry.get_remaining_uris();
    assert_eq!(uris.len(), 3);
    assert_eq!(uris[0], "http://localhost/aria2.zip");
    assert_eq!(uris[1], "http://mirror/aria2.zip");
    assert_eq!(uris[2], "ftp://localhost/aria2.zip");
}