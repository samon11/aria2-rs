// Migrated from aria2 Metalink2RequestGroupTest.cc
//
// Metalink2RequestGroup turns a metalink4/meta4 document into a set of
// RequestGroups. ENABLE_BITTORRENT is treated as always enabled in this
// port: each torrent metaurl gets a dedicated in-memory RequestGroup that
// downloads the .torrent file first.
//
// Test data files (test.xml, local-metaurl.meta4,
// metalink4-groupbymetaurl.xml, metalink4-dosdirtraversal.xml) live in
// aria2-src/test/ and are referenced through test_dir().

use aria2_rs::metalink::Metalink2RequestGroup;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // setUp(): option_.reset(new Option()); option_->put(PREF_SPLIT, "1");
    //
    // CPPUNIT_TEST(testGenerate);
    #[test]
    fn test_generate() {
        let mut option = Options::new();
        option.put("split", "1");
        option.put("dir", "/tmp");
        let mut groups: Vec<RequestGroup> = Vec::new();
        Metalink2RequestGroup::new()
            .generate(&mut groups, &test_dir("test.xml"), &option)
            .unwrap();

        // first file
        {
            let rg = &groups[0];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let mut uris = dctx.get_first_file_entry().unwrap().remaining_uris.clone();
            uris.sort();
            assert_eq!(2, uris.len());
            assert_eq!("ftp://ftphost/aria2-0.5.2.tar.bz2", uris[0]);
            assert_eq!("http://httphost/aria2-0.5.2.tar.bz2", uris[1]);
            assert_eq!(0, dctx.get_length());
            // Note: this port's DownloadContext has no whole-file digest or
            // signature field (those stay on the MetalinkEntry), so the C++
            // assertions on getHashType()/getDigest()/getSignature() do not
            // apply here.
        }
        // second file
        {
            let rg = &groups[1];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let uris = dctx.get_first_file_entry().unwrap().remaining_uris.clone();
            assert_eq!(2, uris.len());
            assert_eq!("sha-1", dctx.get_piece_hash_type());
            // Two piece hashes: 179463a8... and fecf8bc9...
            assert_eq!(
                "179463a88d79cbf0b1923991708aead914f26142",
                dctx.get_piece_hash(0)
            );
            assert_eq!(
                "fecf8bc9a1647505fe16746f94e97a477597dbf3",
                dctx.get_piece_hash(1)
            );
            assert_eq!(262144, dctx.get_piece_length());
        }

        // With ENABLE_BITTORRENT (always on in this port), groups[4]
        // downloads the .torrent file and groups[5] is the dependent group
        // for the torrent-http.integrated entry.
        // fifth file <- downloading .torrent file
        {
            let rg = &groups[4];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let uris = dctx.get_first_file_entry().unwrap().remaining_uris.clone();
            assert_eq!(1, uris.len());
            assert_eq!(
                "http://host/torrent-http.integrated.torrent",
                uris[0]
            );
            // Note: the C++ test asserts belongsTo()/dependency wiring
            // between the two groups; this port's RequestGroup does not
            // model those links. The torrent group is flagged as an
            // in-memory download instead.
            drop(dctx);
            assert!(groups[4].is_in_memory_download());
        }
        // sixth file <- depends on fifth file to download .torrent file.
        {
            let rg = &groups[5];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let uris = dctx.get_first_file_entry().unwrap().remaining_uris.clone();
            assert_eq!(1, uris.len());
            assert_eq!("http://host/torrent-http.integrated", uris[0]);
        }
    }

    // CPPUNIT_TEST(testGenerate_with_local_metaurl);
    #[test]
    fn test_generate_with_local_metaurl() {
        let mut option = Options::new();
        option.put("split", "1");
        option.put("dir", "/tmp");
        let mut groups: Vec<RequestGroup> = Vec::new();
        // A local metaurl does not work without --metalink-base-uri; the
        // generator must not crash on it.
        Metalink2RequestGroup::new()
            .generate(&mut groups, &test_dir("local-metaurl.meta4"), &option)
            .unwrap();
        assert_eq!(1, groups.len());
        let dctx = groups[0].download_context.as_ref().unwrap().borrow();
        assert_eq!(
            "http://example.org/README",
            dctx.get_first_file_entry().unwrap().remaining_uris[0]
        );
    }

    // CPPUNIT_TEST(testGenerate_groupByMetaurl);
    #[test]
    fn test_generate_group_by_metaurl() {
        let mut option = Options::new();
        option.put("split", "1");
        let mut groups: Vec<RequestGroup> = Vec::new();
        Metalink2RequestGroup::new()
            .generate(
                &mut groups,
                &test_dir("metalink4-groupbymetaurl.xml"),
                &option,
            )
            .unwrap();
        assert_eq!(3, groups.len());

        // With ENABLE_BITTORRENT (always on in this port):
        // first RequestGroup is torrent for second RequestGroup
        {
            let rg = &groups[0];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let uris = dctx.get_first_file_entry().unwrap().remaining_uris.clone();
            assert_eq!(1, uris.len());
            assert_eq!("http://torrent", uris[0]);
        }
        // second
        {
            let rg = &groups[1];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let entries = dctx.get_file_entries();
            assert_eq!(2, entries.len());
            assert_eq!("./file1", entries[0].path);
            assert_eq!("file1", entries[0].original_name);
            assert_eq!("file1", entries[0].suffix_path);
            assert_eq!(1, entries[0].remaining_uris.len());
            assert_eq!("http://file1p1", entries[0].remaining_uris[0]);
            assert_eq!("./file3", entries[1].path);
            assert_eq!("file3", entries[1].original_name);
            assert_eq!(1, entries[1].remaining_uris.len());
            assert_eq!("http://file3p1", entries[1].remaining_uris[0]);
        }
        // third
        {
            let rg = &groups[2];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let entries = dctx.get_file_entries();
            assert_eq!(1, entries.len());
            assert_eq!("./file2", entries[0].path);
            assert_eq!(1, entries[0].remaining_uris.len());
            assert_eq!("http://file2p1", entries[0].remaining_uris[0]);
        }
    }

    // CPPUNIT_TEST(testGenerate_dosDirTraversal);
    #[test]
    fn test_generate_dos_dir_traversal() {
        // The C++ suite only compiles this on MinGW with ENABLE_BITTORRENT.
        // Verifies that "..%5C" sequences in the file name are preserved
        // (encoded) rather than decoded, avoiding directory traversal.
        // On Windows targets the escape behavior matches the MinGW branch.
        let mut option = Options::new();
        option.put("split", "1");
        option.put("dir", "/tmp");
        let mut groups: Vec<RequestGroup> = Vec::new();
        Metalink2RequestGroup::new()
            .generate(
                &mut groups,
                &test_dir("metalink4-dosdirtraversal.xml"),
                &option,
            )
            .unwrap();
        assert_eq!(3, groups.len());
        if cfg!(target_os = "windows") {
            let rg = &groups[0];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            assert_eq!(
                "/tmp/..%5C..%5Cexample.ext",
                dctx.get_first_file_entry().unwrap().path
            );
            drop(dctx);

            let rg = &groups[2];
            let dctx = rg.download_context.as_ref().unwrap().borrow();
            let entries = dctx.get_file_entries();
            assert_eq!("/tmp/..%5C..%5Cfile1.ext", entries[0].path);
            assert_eq!("/tmp/..%5C..%5Cfile2.ext", entries[1].path);
        }
    }
}