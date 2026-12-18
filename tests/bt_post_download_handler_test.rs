// Migrated from aria2 test/BtPostDownloadHandlerTest.cc

use aria2_rs::bittorrent::bt_post_download_handler::BtPostDownloadHandler;
use aria2_rs::bittorrent::helper;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

const TEST_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test"
);

fn test_torrent_path(file_name: &str) -> String {
    format!("{}/{}", TEST_DIR, file_name)
}

#[test]
fn test_can_handle_extension() {
    let dctx = DownloadContext::with_params(0, 0, &test_torrent_path("test.torrent"));
    // DownloadContext::with_params creates the file entry; keep a reference
    // to the same context in the RequestGroup.
    let mut rg = RequestGroup::new(1, Options::new());
    rg.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(dctx.clone())));

    let handler = BtPostDownloadHandler::new();
    assert!(handler.can_handle(&rg));

    rg.download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .get_first_file_entry_mut()
        .unwrap()
        .set_path(&test_torrent_path("test.torrent2"));
    assert!(!handler.can_handle(&rg));
}

#[test]
fn test_can_handle_content_type() {
    let mut dctx = DownloadContext::with_params(0, 0, "test");
    dctx.set_content_type("application/x-bittorrent");
    let mut rg = RequestGroup::new(2, Options::new());
    rg.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(dctx)));

    let handler = BtPostDownloadHandler::new();
    assert!(handler.can_handle(&rg));

    rg.download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .set_content_type("application/octet-stream");
    assert!(!handler.can_handle(&rg));
}

#[test]
fn test_get_next_request_groups() {
    let torrent_path = test_torrent_path("test.torrent");
    let dctx = DownloadContext::with_params(1024, 0, &torrent_path);
    let original_gid = 3;
    let mut rg = RequestGroup::new(original_gid, Options::new());
    rg.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(dctx)));
    rg.init_piece_storage();

    let handler = BtPostDownloadHandler::new();
    let mut groups = Vec::new();
    handler
        .get_next_request_groups(&mut groups, &rg)
        .expect("failed to create BitTorrent RequestGroup");

    assert_eq!(groups.len(), 1);
    let new_dctx = groups[0]
        .download_context
        .as_ref()
        .unwrap()
        .borrow();
    assert_eq!(
        helper::get_info_hash_string(&new_dctx),
        "248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
    drop(new_dctx);

    assert_eq!(groups[0].following(), Some(original_gid));
    assert!(rg.followed_by().contains(&groups[0].get_gid()));
}