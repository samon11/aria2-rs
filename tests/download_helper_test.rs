// Migrated from aria2 test/DownloadHelperTest.cc

use aria2_rs::download_helper::{
    create_request_group_for_bit_torrent, create_request_group_for_metalink,
    create_request_group_for_uri, create_request_group_for_uri_list,
};
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

/// Resolves a fixture under the sibling `aria2-src/test/` directory.
fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

/// Returns the first file entry's URIs (spent + remaining) of `group`.
fn first_uris(group: &RequestGroup) -> Vec<String> {
    let dctx = group.download_context.as_ref().unwrap().borrow();
    dctx.get_first_file_entry().unwrap().get_uris()
}

/// Returns the base path of `group`'s download context.
fn base_path(group: &RequestGroup) -> String {
    let dctx = group.download_context.as_ref().unwrap().borrow();
    dctx.get_base_path()
}

/// C++ `testCreateRequestGroupForUri`.
///
/// Given three URIs and `split = N`, `createRequestGroupForUri` builds a single
/// request group whose file entry holds `min(N, 3)` URIs replicated round-robin
/// from the input list, with `numConcurrentCommand == N` (capped by
/// max-connection-per-server) and base path `<dir>/<out>`. With
/// `force-sequential = true`, instead it produces one group per host, each
/// holding only that host's URIs.
#[test]
fn test_create_request_group_for_uri() {
    let uris: Vec<String> = vec![
        "http://alpha/file".to_string(),
        "http://bravo/file".to_string(),
        "http://charlie/file".to_string(),
    ];
    let mut option = Options::new();
    option.put("split", "7");
    option.put("max-connection-per-server", "2");
    option.put("dir", "/tmp");
    option.put("out", "file.out");

    // split = 7: min(7, 3) -> 6 URIs (2 full copies), ncc = 7.
    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
        assert_eq!(1, result.len());
        let group = &result[0];
        let xuris = first_uris(group);
        assert_eq!(6, xuris.len());
        for i in 0..6 {
            assert_eq!(uris[i % 3], xuris[i]);
        }
        assert_eq!(7, group.get_num_concurrent_command());
        assert_eq!("/tmp/file.out", base_path(group));
    }
    // split = 5: 5 URIs (1 full copy + first 2).
    option.put("split", "5");
    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
        assert_eq!(1, result.len());
        let group = &result[0];
        let xuris = first_uris(group);
        assert_eq!(5, xuris.len());
        for i in 0..5 {
            assert_eq!(uris[i % 3], xuris[i]);
        }
    }
    // split = 2: num_uris(3) >= split(2) -> all 3 URIs once.
    option.put("split", "2");
    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
        assert_eq!(1, result.len());
        let group = &result[0];
        let xuris = first_uris(group);
        assert_eq!(3, xuris.len());
        for i in 0..3 {
            assert_eq!(uris[i % 3], xuris[i]);
        }
    }
    // force-sequential: one group per URI, each holding min(maxConn, split)
    // copies of that URI; base path is empty (out not used).
    option.put("force-sequential", "true");
    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
        assert_eq!(3, result.len());
        // alpha group
        let alpha_group = &result[0];
        let alpha_uris = first_uris(alpha_group);
        assert_eq!(2, alpha_uris.len());
        for i in 0..2 {
            assert_eq!(uris[0], alpha_uris[i]);
        }
        assert_eq!(2, alpha_group.get_num_concurrent_command());
        // See C++ comment: filename is not assigned yet.
        assert_eq!("", base_path(alpha_group));
    }
}

/// C++ `testCreateRequestGroupForUri_parameterized`.
///
/// With `parameterized-uri = true`, a URI using brace expansion
/// (`http://{alpha, bravo}/file`) is expanded into separate hosts. The result is
/// a single group holding the expanded URIs plus the plain ones, in order.
#[test]
fn test_create_request_group_for_uri_parameterized() {
    let uris: Vec<String> = vec![
        "http://{alpha, bravo}/file".to_string(),
        "http://charlie/file".to_string(),
    ];
    let mut option = Options::new();
    option.put("max-connection-per-server", "1");
    option.put("split", "3");
    option.put("dir", "/tmp");
    option.put("out", "file.out");
    option.put("parameterized-uri", "true");

    let mut result: Vec<RequestGroup> = Vec::new();
    create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
    assert_eq!(1, result.len());
    let group = &result[0];
    let expanded = first_uris(group);
    assert_eq!(3, expanded.len());
    assert_eq!("http://alpha/file", expanded[0]);
    assert_eq!("http://bravo/file", expanded[1]);
    assert_eq!("http://charlie/file", expanded[2]);
    assert_eq!(3, group.get_num_concurrent_command());
    assert_eq!("/tmp/file.out", base_path(group));
}

/// C++ `testCreateRequestGroupForUriList`.
///
/// `createRequestGroupForUriList` reads the input file and builds one group per
/// line/section. The first group uses the URIs and output name from the input
/// file; a second group (e.g. an ISO/file list section) ignores the global
/// `out` preference.
#[test]
fn test_create_request_group_for_uri_list() {
    let mut option = Options::new();
    option.put("max-connection-per-server", "3");
    option.put("split", "3");
    option.put("input-file", &test_dir("input_uris.txt"));
    option.put("dir", "/tmp");
    option.put("out", "file.out");

    let mut result: Vec<RequestGroup> = Vec::new();
    create_request_group_for_uri_list(&mut result, &option).unwrap();
    assert_eq!(2, result.len());

    // First group: the three tab-separated URIs with out=myfile.out,
    // dir=/mydownloads from the input file.
    let file_group = &result[0];
    let file_uris = first_uris(file_group);
    assert_eq!("http://alpha/file", file_uris[0]);
    assert_eq!("http://bravo/file", file_uris[1]);
    assert_eq!("http://charlie/file", file_uris[2]);
    assert_eq!(3, file_group.get_num_concurrent_command());
    assert_eq!("/mydownloads/myfile.out", base_path(file_group));

    // Second group: http://delta/file.iso. The global out=file.out must be
    // ignored (it is a one-shot option removed before re-applying the
    // per-entry options, and the entry defines no out).
    let file_iso_group = &result[1];
    assert_eq!("", base_path(file_iso_group));
}

/// C++ `testCreateRequestGroupForUri_BitTorrent` (requires ENABLE_BITTORRENT).
///
/// When one of the supplied URIs is a local `.torrent` file, that URI is split
/// off into its own BitTorrent request group (with no auxiliary URIs and the
/// torrent's base path), while the remaining HTTP URIs form a separate group.
#[test]
fn test_create_request_group_for_uri_bit_torrent() {
    let uris: Vec<String> = vec![
        "http://alpha/file".to_string(),
        test_dir("test.torrent"),
        "http://bravo/file".to_string(),
        "http://charlie/file".to_string(),
    ];
    let mut option = Options::new();
    option.put("max-connection-per-server", "1");
    option.put("split", "3");
    option.put("dir", "/tmp");
    option.put("out", "file.out");

    let mut result: Vec<RequestGroup> = Vec::new();
    create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();
    assert_eq!(2, result.len());

    // The HTTP URIs form the first group.
    let group = &result[0];
    let xuris = first_uris(group);
    assert_eq!(3, xuris.len());
    assert_eq!(uris[0], xuris[0]);
    assert_eq!(uris[2], xuris[1]);
    assert_eq!(uris[3], xuris[2]);
    assert_eq!(3, group.get_num_concurrent_command());
    assert_eq!("/tmp/file.out", base_path(group));

    // The .torrent URI becomes its own BitTorrent group with no aux URIs.
    let torrent_group = &result[1];
    let aux_uris = first_uris(torrent_group);
    assert!(aux_uris.is_empty());
    assert_eq!(3, torrent_group.get_num_concurrent_command());
    assert_eq!("/tmp/aria2-test", base_path(torrent_group));
}

/// C++ `testCreateRequestGroupForBitTorrent` (requires ENABLE_BITTORRENT).
///
/// `createRequestGroupForBitTorrent` builds a single BitTorrent group from the
/// torrent file, attaching the supplied auxiliary URIs (suffixed with the
/// torrent's file path). Ignoring `split`, it honors `bt-exclude-tracker` to
/// prune announce entries. With `force-sequential` set, it still produces a
/// single group (the preference is ignored).
#[test]
fn test_create_request_group_for_bit_torrent() {
    let aux_uris: Vec<String> = vec![
        "http://alpha/file".to_string(),
        "http://bravo/file".to_string(),
        "http://charlie/file".to_string(),
    ];
    let torrent_file = test_dir("test.torrent");

    let mut option = Options::new();
    option.put("max-connection-per-server", "2");
    option.put("split", "5");
    option.put("torrent-file", &torrent_file);
    option.put("dir", "/tmp");
    option.put("out", "file.out");
    option.put("bt-exclude-tracker", "http://tracker1");

    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_bit_torrent(
            &mut result,
            &option,
            &aux_uris,
            &torrent_file,
            &[],
            true,
        )
        .unwrap();
        assert_eq!(1, result.len());

        let group = &result[0];
        let mut uris = first_uris(group);
        uris.sort();
        // See C++ comment: the -s option is ignored. See processRootDictionary()
        // in bittorrent_helper.cc.
        assert_eq!(3, uris.len());
        for i in 0..aux_uris.len() {
            assert_eq!(
                format!("{}/aria2-test/aria2/src/aria2c", aux_uris[i]),
                uris[i]
            );
        }
        assert_eq!(5, group.get_num_concurrent_command());
        let dctx = group.download_context.as_ref().unwrap().borrow();
        let attrs = dctx.get_torrent_attrs().unwrap();
        // http://tracker1 was deleted.
        assert_eq!(2, attrs.announce_list.len());
    }
    {
        // No URIs are given.
        let mut result: Vec<RequestGroup> = Vec::new();
        let empty_uris: Vec<String> = Vec::new();
        create_request_group_for_bit_torrent(
            &mut result,
            &option,
            &empty_uris,
            &torrent_file,
            &[],
            true,
        )
        .unwrap();
        assert_eq!(1, result.len());
        let group = &result[0];
        let uris = first_uris(group);
        assert_eq!(0, uris.len());
    }
    option.put("force-sequential", "true");
    {
        let mut result: Vec<RequestGroup> = Vec::new();
        create_request_group_for_bit_torrent(
            &mut result,
            &option,
            &aux_uris,
            &torrent_file,
            &[],
            true,
        )
        .unwrap();
        // See C++ comment: --force-sequential is ignored.
        assert_eq!(1, result.len());
    }
}

/// C++ `testCreateRequestGroupForUri_Metalink` (requires ENABLE_METALINK).
///
/// When one of the supplied URIs is a local metalink file, the metalink's file
/// entries each become their own request group (plus a group for the metalink
/// itself when BitTorrent support is enabled), while the plain HTTP URIs form
/// the first group. The `maxconnections` attribute caps a group's concurrent
/// command count.
#[test]
fn test_create_request_group_for_uri_metalink() {
    let uris: Vec<String> = vec![
        "http://alpha/file".to_string(),
        "http://bravo/file".to_string(),
        "http://charlie/file".to_string(),
        test_dir("test.xml"),
    ];
    let mut option = Options::new();
    option.put("max-connection-per-server", "1");
    option.put("split", "2");
    option.put("dir", "/tmp");
    option.put("out", "file.out");

    let mut result: Vec<RequestGroup> = Vec::new();
    create_request_group_for_uri(&mut result, &option, &uris, false, false, true).unwrap();

    // group1: http://alpha/file, ...
    // group2-7: 6 file entries in Metalink and 1 torrent file download
    // (ENABLE_BITTORRENT is always on in this port).
    assert_eq!(7, result.len());

    // The HTTP URIs form the first group.
    let group = &result[0];
    let xuris = first_uris(group);
    assert_eq!(3, xuris.len());
    for i in 0..3 {
        assert_eq!(uris[i], xuris[i]);
    }
    assert_eq!(2, group.get_num_concurrent_command());
    assert_eq!("/tmp/file.out", base_path(group));

    // aria2-0.5.2: numConcurrentCommand is 1 because of the maxconnections
    // attribute.
    let aria2052_group = &result[1];
    assert_eq!(1, aria2052_group.get_num_concurrent_command());
    assert_eq!("/tmp/aria2-0.5.2.tar.bz2", base_path(aria2052_group));

    // aria2-0.5.1: no maxconnections attribute -> numConcurrentCommand = split.
    let aria2051_group = &result[2];
    assert_eq!(2, aria2051_group.get_num_concurrent_command());
}

/// C++ `testCreateRequestGroupForMetalink` (requires ENABLE_METALINK).
///
/// `createRequestGroupForMetalink` builds one request group per file entry
/// described by the metalink. Each group's file entry holds that entry's URIs,
/// and the `maxconnections` attribute determines `numConcurrentCommand`.
#[test]
fn test_create_request_group_for_metalink() {
    let mut option = Options::new();
    option.put("split", "5");
    option.put("metalink-file", &test_dir("test.xml"));
    option.put("dir", "/tmp");
    option.put("out", "file.out");

    let mut result: Vec<RequestGroup> = Vec::new();
    // Empty metalink_data -> read from the metalink-file option.
    create_request_group_for_metalink(&mut result, &option, &[]).unwrap();

    // ENABLE_BITTORRENT is always on in this port: 5 file entries + 1 torrent
    // download group = 6.
    assert_eq!(6, result.len());

    let group = &result[0];
    let mut uris = first_uris(group);
    uris.sort();
    assert_eq!(2, uris.len());
    assert_eq!("ftp://ftphost/aria2-0.5.2.tar.bz2", uris[0]);
    assert_eq!("http://httphost/aria2-0.5.2.tar.bz2", uris[1]);
    // numConcurrentCommand is 1 because of the maxconnections attribute.
    assert_eq!(1, group.get_num_concurrent_command());
}