// Migrated from aria2 MetalinkPostDownloadHandlerTest.cc
//
// The MetalinkPostDownloadHandler expands a downloaded Metalink document
// into the RequestGroups it describes. This port's FileEntry has no
// Content-Type field and RequestGroup has no following/belongsTo links, so
// the content-type side of the criteria is exercised through
// can_handle_with_content_type and the link assertions are omitted.
//
// Test data files (test.xml, base_uri.xml) live in aria2-src/test/ and are
// referenced through test_dir().

use aria2_rs::download_context::DownloadContext;
use aria2_rs::metalink::MetalinkPostDownloadHandler;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    // setUp(): option_.reset(new Option());
    //
    // CPPUNIT_TEST(testCanHandle_extension);
    #[test]
    fn test_can_handle_extension() {
        let option = Options::new();
        let dctx = DownloadContext::with_params(0, 0, "test.metalink");
        let mut rg = RequestGroup::new(1, option);
        rg.set_download_context(Rc::new(std::cell::RefCell::new(dctx)));

        let handler = MetalinkPostDownloadHandler::new();
        // .metalink extension matches
        assert!(handler.can_handle(&rg));

        rg.download_context
            .as_ref()
            .unwrap()
            .borrow_mut()
            .get_first_file_entry_mut()
            .unwrap()
            .set_path("test.metalink2");
        // .metalink2 does not match
        assert!(!handler.can_handle(&rg));
    }

    // CPPUNIT_TEST(testCanHandle_contentType);
    #[test]
    fn test_can_handle_content_type() {
        // The C++ test sets the file entry's Content-Type; this port's
        // FileEntry has no content_type field, so the content-type side of
        // the C++ criteria is exercised through can_handle_with_content_type.
        let option = Options::new();
        let dctx = DownloadContext::with_params(0, 0, "test");
        let mut rg = RequestGroup::new(1, option);
        rg.set_download_context(Rc::new(std::cell::RefCell::new(dctx)));

        let handler = MetalinkPostDownloadHandler::new();
        // metalink content type matches
        assert!(handler.can_handle_with_content_type(
            &rg,
            "application/metalink+xml"
        ));
        assert!(!handler.can_handle_with_content_type(
            &rg,
            "application/octet-stream"
        ));
    }

    // CPPUNIT_TEST(testGetNextRequestGroups);
    #[test]
    fn test_get_next_request_groups() {
        let option = Options::new();
        // The downloaded file is the metalink document itself.
        let dctx = DownloadContext::with_params(1024, 0, &test_dir("test.xml"));
        let mut rg = RequestGroup::new(1, option);
        rg.set_download_context(Rc::new(std::cell::RefCell::new(dctx)));

        let handler = MetalinkPostDownloadHandler::new();
        let mut groups: Vec<RequestGroup> = Vec::new();
        handler.get_next_request_groups(&mut groups, &rg).unwrap();
        // test.xml yields 5 entries; with ENABLE_BITTORRENT (always on in
        // this port) one extra group is created to download the .torrent
        // metaurl.
        assert_eq!(6, groups.len());
        // Note: the C++ test asserts that every generated group's
        // following() equals the source group's GID; this port's
        // RequestGroup does not model following/belongsTo links.
    }

    // CPPUNIT_TEST(testGetNextRequestGroups_withBaseUri);
    #[test]
    fn test_get_next_request_groups_with_base_uri() {
        let option = Options::new();
        let mut dctx = DownloadContext::with_params(1024, 0, &test_dir("base_uri.xml"));
        dctx.get_first_file_entry_mut()
            .unwrap()
            .remaining_uris
            .push("http://base/dir/base_uri.xml".to_string());
        let mut rg = RequestGroup::new(1, option);
        rg.set_download_context(Rc::new(std::cell::RefCell::new(dctx)));

        let handler = MetalinkPostDownloadHandler::new();
        let mut groups: Vec<RequestGroup> = Vec::new();
        handler.get_next_request_groups(&mut groups, &rg).unwrap();
        assert_eq!(1, groups.len());
        // The relative resource URI is resolved against the base URI.
        let dctx = groups[0].download_context.as_ref().unwrap().borrow();
        assert_eq!(
            "http://base/dir/example.ext",
            dctx.get_first_file_entry().unwrap().remaining_uris[0]
        );
    }
}