// Migrated from aria2-src/test/BtDependencyTest.cc

use std::sync::atomic::{AtomicI64, Ordering};

use aria2_rs::bittorrent::bt_dependency::BtDependency;
use aria2_rs::bittorrent::helper::{self, TorrentAttribute};
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use aria2_rs::request_group::RequestGroup;

const SINGLE_TORRENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test/single.torrent"
);
const MULTI_TORRENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test/test.torrent"
);

static NEXT_GID: AtomicI64 = AtomicI64::new(1);

fn next_gid() -> i64 {
    NEXT_GID.fetch_add(1, Ordering::Relaxed)
}

fn create_options() -> Options {
    let mut option = Options::new();
    option.put("dir", "/tmp");
    option
}

fn create_dependant(option: &Options) -> RequestGroup {
    let mut rg = RequestGroup::new(next_gid(), option.clone());
    let mut dctx = DownloadContext::with_params(0, 0, "/tmp/outfile.path");
    {
        let entry = dctx.get_first_file_entry_mut().unwrap();
        entry.set_uris(&["http://localhost/outfile.path".to_string()]);
        entry.set_original_name("aria2-0.8.2.tar.bz2".to_string());
    }
    rg.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(dctx)));
    rg
}

fn create_dependee(option: &Options, torrent_file: &str, length: u64) -> RequestGroup {
    let mut rg = RequestGroup::new(next_gid(), option.clone());
    let dctx = DownloadContext::with_params(1024 * 1024, length, torrent_file);
    rg.set_download_context(std::rc::Rc::new(std::cell::RefCell::new(dctx)));
    rg.init_piece_storage();
    rg
}

fn file_size(path: &str) -> u64 {
    std::fs::metadata(path)
        .expect("torrent fixture should exist")
        .len()
}

/// Mirrors BtDependencyTest::testResolve.
#[test]
fn test_resolve() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let mut dependee = create_dependee(&option, SINGLE_TORRENT, file_size(SINGLE_TORRENT));
    dependee.mark_all_pieces_done();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());

    let dctx = dependant.download_context.as_ref().unwrap().borrow();
    assert_eq!(
        helper::get_info_hash_string(&dctx),
        "cd41c7fdddfd034a15a04d7ff881216e01c4ceaf"
    );
    let first = dctx.get_first_file_entry().unwrap();
    assert_eq!(first.get_path(), "/tmp/outfile.path");
    assert_eq!(first.get_remaining_uris().len(), 1);
    assert!(first.is_requested());
}

/// Mirrors BtDependencyTest::testResolve_nullDependee.
#[test]
fn test_resolve_null_dependee() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let mut dep = BtDependency::new(&mut dependant, None);
    assert!(dep.resolve());
}

/// Mirrors BtDependencyTest::testResolve_originalNameNoMatch.
#[test]
fn test_resolve_original_name_no_match() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .get_first_file_entry_mut()
        .unwrap()
        .set_original_name("aria2-1.1.0.tar.bz2".to_string());

    let mut dependee = create_dependee(&option, SINGLE_TORRENT, file_size(SINGLE_TORRENT));
    dependee.mark_all_pieces_done();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());
    assert!(!dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow()
        .has_torrent_attrs());
}

/// Mirrors BtDependencyTest::testResolve_singleFileWithoutOriginalName.
#[test]
fn test_resolve_single_file_without_original_name() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .get_first_file_entry_mut()
        .unwrap()
        .set_original_name(String::new());

    let mut dependee = create_dependee(&option, SINGLE_TORRENT, file_size(SINGLE_TORRENT));
    dependee.mark_all_pieces_done();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());
    assert!(dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow()
        .has_torrent_attrs());
}

/// Mirrors BtDependencyTest::testResolve_multiFile.
#[test]
fn test_resolve_multi_file() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .get_first_file_entry_mut()
        .unwrap()
        .set_original_name("aria2-test/aria2/src/aria2c".to_string());

    let mut dependee = create_dependee(&option, MULTI_TORRENT, file_size(MULTI_TORRENT));
    dependee.mark_all_pieces_done();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());

    let dctx = dependant.download_context.as_ref().unwrap().borrow();
    assert!(dctx.has_torrent_attrs());
    let entries = dctx.get_file_entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].get_path(), "/tmp/outfile.path");
    assert!(entries[0].is_requested());
    assert_eq!(
        entries[1].get_path(),
        "/tmp/aria2-test/aria2-0.2.2.tar.bz2"
    );
    assert!(!entries[1].is_requested());
}

/// Mirrors BtDependencyTest::testResolve_metadata.
#[test]
fn test_resolve_metadata() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let dependee = create_dependee(&option, "metadata", 0);
    dependee.set_in_memory_content(
        b"d4:name19:aria2-0.8.2.tar.bz26:lengthi384e12:piece lengthi128e6:pieces60:\
          AAAAAAAAAAAAAAAAAAAABBBBBBBBBBBBBBBBBBBBCCCCCCCCCCCCCCCCCCCCe"
            .to_vec(),
    );
    dependee.mark_download_finished();
    dependee
        .download_context
        .as_ref()
        .unwrap()
        .borrow_mut()
        .set_torrent_attrs(TorrentAttribute::default());

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());

    let dctx = dependant.download_context.as_ref().unwrap().borrow();
    assert_eq!(
        helper::get_info_hash_string(&dctx),
        "cd41c7fdddfd034a15a04d7ff881216e01c4ceaf"
    );
    assert!(dctx.get_first_file_entry().unwrap().is_requested());
}

/// Mirrors BtDependencyTest::testResolve_loadError.
#[test]
fn test_resolve_load_error() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let mut dependee = create_dependee(&option, "notExist", 40);
    dependee.mark_all_pieces_done();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());
    assert!(!dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow()
        .has_torrent_attrs());
    assert_eq!(dependant.get_first_file_path(), "/tmp/outfile.path");
}

/// Mirrors BtDependencyTest::testResolve_dependeeFailure.
#[test]
fn test_resolve_dependee_failure() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let dependee = create_dependee(&option, "notExist", 40);

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(dep.resolve());
    assert!(!dependant
        .download_context
        .as_ref()
        .unwrap()
        .borrow()
        .has_torrent_attrs());
    assert_eq!(dependant.get_first_file_path(), "/tmp/outfile.path");
}

/// Mirrors BtDependencyTest::testResolve_dependeeInProgress.
#[test]
fn test_resolve_dependee_in_progress() {
    let option = create_options();
    let mut dependant = create_dependant(&option);
    let dependee = create_dependee(&option, SINGLE_TORRENT, file_size(SINGLE_TORRENT));
    dependee.increase_num_command();

    let mut dep = BtDependency::new(&mut dependant, Some(&dependee));
    assert!(!dep.resolve());
    assert_eq!(dependant.get_first_file_path(), "/tmp/outfile.path");
}