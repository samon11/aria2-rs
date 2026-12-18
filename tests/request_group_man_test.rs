//! Integration tests for RequestGroupMan module (migrated from RequestGroupManTest.cc)

use aria2_rs::request_group_man::{RequestGroupMan, ServerStat, OffsetMode};
use aria2_rs::request_group::{RequestGroup, ErrorCode, DownloadResult};
use aria2_rs::download_context::{DownloadContext, FileEntry};
use aria2_rs::group_id::GroupId;
use aria2_rs::option::Options;
use aria2_rs::uri_list_parser::UriListParser;
use std::rc::Rc;
use std::cell::RefCell;

/// Mirrors TestUtil::createDownloadResult for the migrated C++ suite.
fn create_download_result(result: ErrorCode, uri: &str) -> DownloadResult {
    let mut entry = FileEntry::new("/tmp/path", 1, 0);
    entry.set_remaining_uris(vec![uri.to_string()]);
    let mut download_result = DownloadResult::default();
    download_result.gid = GroupId::create()
        .map(|gid| gid.get_numeric_id())
        .unwrap_or(0);
    download_result.file_entries = vec![entry];
    download_result.result = result;
    download_result.belongs_to = 0;
    download_result.in_memory_download = false;
    download_result.option = Options::new();
    download_result
}

#[test]
fn test_is_same_file_being_downloaded() {
    let option = Options::new();
    
    let rg1 = Rc::new(RefCell::new(RequestGroup::new(1, option.clone())));
    let rg2 = Rc::new(RefCell::new(RequestGroup::new(2, option.clone())));
    
    let dctx1 = DownloadContext::with_params(0, 0, "aria2.tar.bz2");
    let dctx2 = DownloadContext::with_params(0, 0, "aria2.tar.bz2");
    
    rg1.borrow_mut().set_download_context(Rc::new(RefCell::new(dctx1)));
    rg2.borrow_mut().set_download_context(Rc::new(RefCell::new(dctx2)));
    
    let mut gm = RequestGroupMan::new(Vec::new(), 1, option);
    
    gm.add_request_group(Rc::clone(&rg1));
    gm.add_request_group(Rc::clone(&rg2));
    
    assert!(gm.is_same_file_being_downloaded(&rg1.borrow()));
    
    rg2.borrow_mut().download_context.as_ref().unwrap().borrow_mut()
        .get_first_file_entry_mut().unwrap().set_path("aria2.tar.gz");
    
    assert!(!gm.is_same_file_being_downloaded(&rg1.borrow()));
}

#[test]
fn test_get_initial_commands() {
    // TODO: implement later
}

#[test]
fn test_save_server_stat() {
    let option = Options::new();
    let mut rm = RequestGroupMan::new(Vec::new(), 0, option);
    
    let ss_localhost = ServerStat::new("localhost", "http");
    rm.add_server_stat(ss_localhost);
    
    let test_path = "test_server_stat.txt";
    
    if std::path::Path::new(test_path).exists() {
        std::fs::remove_file(test_path).unwrap();
    }
    
    assert!(rm.save_server_stat(test_path));
    assert!(std::path::Path::new(test_path).is_file());
    
    std::fs::remove_file(test_path).unwrap();
    std::fs::create_dir(test_path).unwrap();
    assert!(!rm.save_server_stat(test_path));
    
    std::fs::remove_dir(test_path).unwrap();
}

#[test]
fn test_load_server_stat() {
    let option = Options::new();
    let test_path = "test_load_server_stat.txt";
    
    let content = "host=localhost, protocol=http, dl_speed=0, last_updated=1219505257, status=OK";
    std::fs::write(test_path, content).unwrap();
    
    let mut rm = RequestGroupMan::new(Vec::new(), 0, option);
    
    assert!(rm.load_server_stat(test_path));
    
    let ss_localhost = rm.find_server_stat("localhost", "http");
    assert!(ss_localhost.is_some());
    assert_eq!(ss_localhost.unwrap().get_hostname(), "localhost");
    
    std::fs::remove_file(test_path).unwrap();
}

#[test]
fn test_change_reserved_group_position() {
    let option = Options::new();
    
    let gs: Vec<Rc<RefCell<RequestGroup>>> = (0..4)
        .map(|i| Rc::new(RefCell::new(RequestGroup::new(i, option.clone()))))
        .collect();
    
    let mut rm = RequestGroupMan::new(gs.clone(), 0, option);
    
    assert_eq!(rm.change_reserved_group_position(gs[0].borrow().get_gid(), 0, OffsetMode::Set), 0);
    assert_eq!(rm.change_reserved_group_position(gs[0].borrow().get_gid(), 1, OffsetMode::Set), 1);
    assert_eq!(rm.change_reserved_group_position(gs[0].borrow().get_gid(), 10, OffsetMode::Set), 3);
    assert_eq!(rm.change_reserved_group_position(gs[0].borrow().get_gid(), -10, OffsetMode::Set), 0);
    
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), 0, OffsetMode::Cur), 1);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), 1, OffsetMode::Cur), 2);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), -1, OffsetMode::Cur), 1);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), -10, OffsetMode::Cur), 0);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), 1, OffsetMode::Cur), 1);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), 10, OffsetMode::Cur), 3);
    assert_eq!(rm.change_reserved_group_position(gs[1].borrow().get_gid(), -2, OffsetMode::Cur), 1);
    
    assert_eq!(rm.change_reserved_group_position(gs[3].borrow().get_gid(), 0, OffsetMode::End), 3);
    assert_eq!(rm.change_reserved_group_position(gs[3].borrow().get_gid(), -1, OffsetMode::End), 2);
    assert_eq!(rm.change_reserved_group_position(gs[3].borrow().get_gid(), -10, OffsetMode::End), 0);
    assert_eq!(rm.change_reserved_group_position(gs[3].borrow().get_gid(), 10, OffsetMode::End), 3);
    
    assert_eq!(rm.get_reserved_groups().len(), 4);
}

#[test]
fn test_fill_request_group_from_reserver() {
    let option = Options::new();
    
    let rgs: Vec<Rc<RefCell<RequestGroup>>> = (0..6)
        .map(|i| {
            let mut rg = RequestGroup::new(i, option.clone());
            let mut dctx = DownloadContext::with_params(0, 0, &format!("foo{}", i));
            // Intentionally same path as the first group, with an explicit
            // non-zero length, to trigger the duplicate filename check
            // (C++ fixture: createRequestGroup(0, 10, "foo1",
            // "http://host/foo1", ...)).
            let path = if i == 3 {
                "http://host/foo0".to_string()
            } else {
                format!("http://host/foo{}", i)
            };
            let length: u64 = if i == 3 { 10 } else { 0 };
            dctx.set_file_entries(vec![FileEntry::new(&path, length, 0)]);
            rg.set_download_context(Rc::new(RefCell::new(dctx)));
            Rc::new(RefCell::new(rg))
        })
        .collect();
    
    rgs[1].borrow_mut().set_pause_requested(true);
    
    let mut rm = RequestGroupMan::new(Vec::new(), 3, option);
    
    for rg in &rgs {
        rm.add_reserved_group(Rc::clone(rg));
    }
    
    rm.fill_request_group_from_reserver(&mut ());
    
    assert_eq!(rm.get_reserved_groups().len(), 2);
}

#[test]
fn test_fill_request_group_from_reserver_uri_parser() {
    let option = Options::new();
    
    let rgs: Vec<Rc<RefCell<RequestGroup>>> = (0..2)
        .map(|i| {
            let mut rg = RequestGroup::new(i, option.clone());
            let mut dctx = DownloadContext::with_params(0, 0, &format!("mem{}", i));
            dctx.set_file_entries(vec![
                FileEntry::new(&format!("http://mem{}", i), 0, 0)
            ]);
            rg.set_download_context(Rc::new(RefCell::new(dctx)));
            Rc::new(RefCell::new(rg))
        })
        .collect();
    
    rgs[0].borrow_mut().set_pause_requested(true);
    
    let mut rm = RequestGroupMan::new(Vec::new(), 3, option);
    
    for rg in &rgs {
        rm.add_reserved_group(Rc::clone(rg));
    }
    
    // The C++ fixture uses A2_TEST_DIR "/filelist2.txt"; point at the
    // migrated fixture inside this crate.
    let parser_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/filelist2.txt");
    let parser = UriListParser::new(parser_path);
    rm.set_uri_list_parser(&parser);
    
    rm.fill_request_group_from_reserver(&mut ());
    
    assert_eq!(rm.get_reserved_groups().len(), 1);
    assert_eq!(rm.get_reserved_groups()[0].borrow().get_gid(), rgs[0].borrow().get_gid());
    assert_eq!(rm.get_request_groups().len(), 3);
}

#[test]
fn test_insert_reserved_group() {
    let option = Options::new();
    
    let rgs1: Vec<Rc<RefCell<RequestGroup>>> = (0..2)
        .map(|i| Rc::new(RefCell::new(RequestGroup::new(i, option.clone()))))
        .collect();
    
    let rgs2: Vec<Rc<RefCell<RequestGroup>>> = (2..4)
        .map(|i| Rc::new(RefCell::new(RequestGroup::new(i, option.clone()))))
        .collect();
    
    let mut rm = RequestGroupMan::new(Vec::new(), 3, option);
    
    rm.insert_reserved_group(0, rgs1.clone());
    assert_eq!(rm.get_reserved_groups().len(), 2);
    assert_eq!(rm.get_reserved_groups()[0].borrow().get_gid(), rgs1[0].borrow().get_gid());
    assert_eq!(rm.get_reserved_groups()[1].borrow().get_gid(), rgs1[1].borrow().get_gid());
    
    rm.insert_reserved_group(1, rgs2.clone());
    assert_eq!(rm.get_reserved_groups().len(), 4);
    assert_eq!(rm.get_reserved_groups()[1].borrow().get_gid(), rgs2[0].borrow().get_gid());
    assert_eq!(rm.get_reserved_groups()[2].borrow().get_gid(), rgs2[1].borrow().get_gid());
}

#[test]
fn test_add_download_result() {
    let option = Options::new();
    let mut rm = RequestGroupMan::new(Vec::new(), 3, option);
    
    rm.set_max_download_result(3);
    
    let uri = "http://example.org";
    
    rm.add_download_result(create_download_result(ErrorCode::TIME_OUT, uri));
    
    rm.add_download_result(create_download_result(ErrorCode::FINISHED, uri));
    
    rm.add_download_result(create_download_result(ErrorCode::FINISHED, uri));
    
    rm.add_download_result(create_download_result(ErrorCode::FINISHED, uri));
    
    rm.add_download_result(create_download_result(ErrorCode::FINISHED, uri));
    
    assert_eq!(rm.get_download_stat().get_last_error_result(), ErrorCode::TIME_OUT);
}