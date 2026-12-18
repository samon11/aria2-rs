// Migrated from aria2 test/RpcMethodTest.cc.
//
// This is an executable migration of the C++ test suite.  It deliberately
// uses the public crate API rather than documenting stub behavior.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use aria2_rs::aria2_api;
use aria2_rs::bittorrent::bt_registry::BtObject;
use aria2_rs::bittorrent::helper::{self, TorrentAttribute, BT_FILE_MODE_NONE};
use aria2_rs::bt_runtime::BtRuntime;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::download_helper;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::group_id::GroupId;
use aria2_rs::option::Options;
use aria2_rs::request_group::{ErrorCode, RequestGroup};
use aria2_rs::rpc_helper::RpcRequest;
use aria2_rs::rpc_method::{
    all_method_names, all_notifications_names, gather_bittorrent_metadata, gather_progress_common,
    gather_stopped_download, get_method, RpcMethod, PACKAGE_VERSION,
};
use aria2_rs::rpc_response::RpcResponse;
use aria2_rs::session::DownloadEngine;
use aria2_rs::util;
use aria2_rs::value_base::ValueBase;

const SINGLE_TORRENT_INFO_HASH: &str = "0a3893293e27ac0490424c06de4d09242215f0a6";
const METALINK_INFO_HASH: &str = "c908634fbc257fd56f0114912c2772aeeb4064f4";
const ONE_K: i64 = 1024;

fn fixture_path(file_name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("CARGO_MANIFEST_DIR must have a parent")
        .join("aria2-src")
        .join("test")
        .join(file_name)
}

fn read_fixture(file_name: &str) -> Vec<u8> {
    let path = fixture_path(file_name);
    assert!(
        path.exists(),
        "missing C++ test fixture: {}",
        path.display()
    );
    fs::read(&path).unwrap_or_else(|err| panic!("failed to read {}: {}", path.display(), err))
}

fn read_metalink_fixture(file_name: &str) -> Vec<u8> {
    let raw = read_fixture(file_name);
    let mut normalized = Vec::with_capacity(raw.len());
    let mut index = 0;
    while index < raw.len() {
        if raw[index] == b'\r' && raw.get(index + 1) == Some(&b'\n') {
            normalized.push(b'\n');
            index += 2;
        } else {
            normalized.push(raw[index]);
            index += 1;
        }
    }
    normalized
}

fn test_output_dir(test_name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("aria2-rs-rpc-method-test")
        .join(test_name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("failed to create test output directory");
    dir
}

fn setup(test_name: &str) -> (DownloadEngine, PathBuf) {
    let dir = test_output_dir(test_name);
    let mut option = Options::new();
    option.put("dir", &dir.to_string_lossy());
    option.put("piece-length", "1048576");
    option.put("max-download-result", "10");
    (DownloadEngine::new(option), dir)
}

fn create_req(method_name: &str) -> RpcRequest {
    RpcRequest::new(method_name.to_string(), ValueBase::list())
}

fn execute(method_name: &str, e: &DownloadEngine) -> RpcResponse {
    get_method(method_name).execute(create_req(method_name), e)
}

fn string_list(values: &[&str]) -> ValueBase {
    let mut list = ValueBase::list();
    for value in values {
        list.push(ValueBase::string(value));
    }
    list
}

fn assert_code(res: &RpcResponse, expected: i32) {
    assert_eq!(res.code, expected, "unexpected fault: {:?}", res.param);
}

fn as_str(value: &ValueBase) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("expected string value, got {:?}", value))
}

fn as_integer(value: &ValueBase) -> i64 {
    value
        .as_integer()
        .unwrap_or_else(|| panic!("expected integer value, got {:?}", value))
}

fn as_list(value: &ValueBase) -> &[ValueBase] {
    value
        .as_list()
        .unwrap_or_else(|| panic!("expected list value, got {:?}", value))
}

fn as_dict(value: &ValueBase) -> &std::collections::BTreeMap<String, ValueBase> {
    value
        .as_dict()
        .unwrap_or_else(|| panic!("expected dict value, got {:?}", value))
}

fn dict_string(value: &ValueBase, key: &str) -> String {
    as_str(
        as_dict(value)
            .get(key)
            .unwrap_or_else(|| panic!("missing key {}", key)),
    )
    .to_string()
}

fn dict_integer(value: &ValueBase, key: &str) -> i64 {
    as_integer(
        as_dict(value)
            .get(key)
            .unwrap_or_else(|| panic!("missing key {}", key)),
    )
}

fn new_gid() -> u64 {
    GroupId::create()
        .expect("GroupId pool exhausted")
        .get_numeric_id()
}

fn new_request_group(option: &Options) -> Rc<RefCell<RequestGroup>> {
    Rc::new(RefCell::new(RequestGroup::new(
        new_gid() as i64,
        option.clone(),
    )))
}

fn reserved_group(e: &DownloadEngine, index: usize) -> Rc<RefCell<RequestGroup>> {
    let group = e
        .request_group_man
        .borrow()
        .get_reserved_groups()
        .get(index)
        .cloned()
        .unwrap_or_else(|| panic!("reserved group {} does not exist", index));
    group
}

fn reserved_gid(e: &DownloadEngine, index: usize) -> u64 {
    reserved_group(e, index).borrow().get_gid() as u64
}

fn find_group(e: &DownloadEngine, gid: u64) -> Rc<RefCell<RequestGroup>> {
    e.request_group_man
        .borrow()
        .find_group(gid)
        .map(|(group, _reserved)| group)
        .unwrap_or_else(|| panic!("group {} does not exist", GroupId::to_hex(gid)))
}

fn response_gid(res: &RpcResponse) -> u64 {
    GroupId::to_numeric_id(as_str(&res.param))
        .unwrap_or_else(|err| panic!("invalid GID response {:?}: {:?}", res.param, err))
}

fn response_gid_list(res: &RpcResponse) -> Vec<u64> {
    as_list(&res.param)
        .iter()
        .map(|value| {
            GroupId::to_numeric_id(as_str(value))
                .unwrap_or_else(|err| panic!("invalid GID response {:?}: {:?}", value, err))
        })
        .collect()
}

fn add_uri(e: &DownloadEngine, uri: &str) -> u64 {
    let method = "aria2.addUri";
    let mut req = create_req(method);
    req.params.push(string_list(&[uri]));
    let res = get_method(method).execute(req, e);
    assert_code(&res, 0);
    response_gid(&res)
}

fn add_torrent(e: &DownloadEngine, fixture: &str) -> RpcResponse {
    let method = "aria2.addTorrent";
    let mut req = create_req(method);
    req.params
        .push(ValueBase::string_bytes(&read_fixture(fixture)));
    get_method(method).execute(req, e)
}

fn add_torrent_with_aux_uri(e: &DownloadEngine, fixture: &str, uri: &str) -> RpcResponse {
    let method = "aria2.addTorrent";
    let mut req = create_req(method);
    req.params
        .push(ValueBase::string_bytes(&read_fixture(fixture)));
    req.params.push(string_list(&[uri]));
    get_method(method).execute(req, e)
}

fn add_metalink(e: &DownloadEngine) -> RpcResponse {
    let method = "aria2.addMetalink";
    let mut req = create_req(method);
    req.params
        .push(ValueBase::string_bytes(&read_metalink_fixture(
            "2files.metalink",
        )));
    get_method(method).execute(req, e)
}

fn first_remaining_uri(e: &DownloadEngine, gid: u64) -> String {
    let group = find_group(e, gid);
    let group = group.borrow();
    let ctx = group
        .download_context
        .as_ref()
        .expect("group has no download context");
    let ctx = ctx.borrow();
    let entry = ctx
        .get_first_file_entry()
        .expect("download context has no file entry");
    entry
        .get_remaining_uris()
        .into_iter()
        .next()
        .expect("file entry has no remaining URI")
}

fn file_entry_at(e: &DownloadEngine, gid: u64, index: usize) -> FileEntry {
    let group = find_group(e, gid);
    let ctx = {
        let group = group.borrow();
        group.download_context.as_ref().expect("no context").clone()
    };
    let ctx = ctx.borrow();
    let entries = ctx.get_file_entries().to_vec();
    entries
        .into_iter()
        .nth(index)
        .unwrap_or_else(|| panic!("file entry {} does not exist", index))
}

fn tell_waiting(e: &DownloadEngine, offset: i64, num: i64) -> RpcResponse {
    let method = "aria2.tellWaiting";
    let mut req = create_req(method);
    req.params.push(ValueBase::integer(offset));
    req.params.push(ValueBase::integer(num));
    get_method(method).execute(req, e)
}

fn change_uri_req(gid: u64, file_index: i64) -> RpcRequest {
    let method = "aria2.changeUri";
    let mut req = create_req(method);
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    req.params.push(ValueBase::integer(file_index));
    req.params.push(string_list(&[
        "http://example.org/mustremove1",
        "http://example.org/mustremove2",
        "http://example.org/notexist",
    ]));
    req
}

fn change_uri_empty_req(gid: u64, file_index: i64) -> RpcRequest {
    let method = "aria2.changeUri";
    let mut req = create_req(method);
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    req.params.push(ValueBase::integer(file_index));
    req.params.push(ValueBase::list());
    req.params.push(ValueBase::list());
    req
}

fn assert_all_paused(e: &DownloadEngine, groups: &[Rc<RefCell<RequestGroup>>], paused: bool) {
    for group in groups {
        assert_eq!(group.borrow().is_pause_requested(), paused);
    }
    // Also verify that the registered groups expose the same state.
    let registered = e.request_group_man.borrow().get_reserved_groups().to_vec();
    for group in &registered {
        assert_eq!(group.borrow().is_pause_requested(), paused);
    }
}

#[test]
fn test_authorize() {
    let (e, _dir) = setup("test_authorize");
    let method = get_method("aria2.tellActive");

    let res = method.execute(create_req("aria2.tellActive"), &e);
    assert_code(&res, 0);

    let mut req = create_req("aria2.getVersion");
    req.params.push(ValueBase::string("token:foo"));
    let res = method.execute(req, &e);
    assert_code(&res, 0);

    e.option.borrow_mut().put("rpc-secret", "foo");

    let res = method.execute(create_req("aria2.getVersion"), &e);
    assert_code(&res, 1);

    let mut req = create_req("aria2.getVersion");
    req.params.push(ValueBase::string("token:foo"));
    let res = method.execute(req, &e);
    assert_code(&res, 0);

    let mut req = create_req("aria2.getVersion");
    req.params.push(ValueBase::string("token:foo2"));
    let res = method.execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_uri() {
    let (e, _dir) = setup("test_add_uri");
    let method = "aria2.addUri";

    let mut req = create_req(method);
    req.params.push(string_list(&["http://localhost/"]));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(e.request_group_man.borrow().get_reserved_groups().len(), 1);
    assert_eq!(
        first_remaining_uri(&e, response_gid(&res)),
        "http://localhost/"
    );

    let mut req = create_req(method);
    req.params.push(string_list(&["http://localhost/"]));
    let mut options = ValueBase::dict();
    options.put("dir", ValueBase::string("/sink"));
    req.params.push(options);
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 0);
    let gid = response_gid(&res);
    assert_eq!(
        find_group(&e, gid).borrow().get_option().get_str("dir"),
        "/sink"
    );
}

#[test]
fn test_add_uri_without_uri() {
    let (e, _dir) = setup("test_add_uri_without_uri");
    assert_code(&execute("aria2.addUri", &e), 1);
}

#[test]
fn test_add_uri_not_uri() {
    let (e, _dir) = setup("test_add_uri_not_uri");
    let mut req = create_req("aria2.addUri");
    req.params.push(string_list(&["not uri"]));
    let res = get_method("aria2.addUri").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_uri_with_bad_option() {
    let (e, _dir) = setup("test_add_uri_with_bad_option");
    let mut req = create_req("aria2.addUri");
    req.params.push(string_list(&["http://localhost"]));
    let mut options = ValueBase::dict();
    options.put("file-allocation", ValueBase::string("badvalue"));
    req.params.push(options);
    let res = get_method("aria2.addUri").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_uri_with_position() {
    let (e, _dir) = setup("test_add_uri_with_position");
    let method = "aria2.addUri";

    let mut req = create_req(method);
    req.params.push(string_list(&["http://uri1"]));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 0);

    let mut req = create_req(method);
    req.params.push(string_list(&["http://uri2"]));
    req.params.push(ValueBase::dict());
    req.params.push(ValueBase::integer(0));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(first_remaining_uri(&e, reserved_gid(&e, 0)), "http://uri2");
}

#[test]
fn test_add_uri_with_bad_position() {
    let (e, _dir) = setup("test_add_uri_with_bad_position");
    let mut req = create_req("aria2.addUri");
    req.params.push(string_list(&["http://localhost/"]));
    req.params.push(ValueBase::dict());
    req.params.push(ValueBase::integer(-1));
    let res = get_method("aria2.addUri").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_torrent() {
    let (e, dir) = setup("test_add_torrent");
    let metadata_path = dir.join(format!("{}.torrent", SINGLE_TORRENT_INFO_HASH));
    let _ = fs::remove_file(&metadata_path);

    let res =
        add_torrent_with_aux_uri(&e, "single.torrent", "http://localhost/aria2-0.8.2.tar.bz2");
    assert!(!metadata_path.exists());
    assert_code(&res, 0);
    assert_eq!(as_str(&res.param).len(), std::mem::size_of::<u64>() * 2);

    e.option
        .borrow_mut()
        .put("rpc-save-upload-metadata", "true");
    let res =
        add_torrent_with_aux_uri(&e, "single.torrent", "http://localhost/aria2-0.8.2.tar.bz2");
    assert!(metadata_path.exists());
    assert_code(&res, 0);
    let gid = response_gid(&res);
    let group = find_group(&e, gid);
    assert_eq!(
        Path::new(&group.borrow().get_first_file_path()),
        dir.join("aria2-0.8.2.tar.bz2")
    );
    let remaining = {
        let ctx = {
            let group = group.borrow();
            group.download_context.as_ref().unwrap().clone()
        };
        let ctx = ctx.borrow();
        ctx.get_first_file_entry().unwrap().get_remaining_uris()
    };
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0], "http://localhost/aria2-0.8.2.tar.bz2");

    let custom_dir = std::env::temp_dir()
        .join("aria2-rs-rpc-method-test")
        .join("test_add_torrent_custom");
    let _ = fs::remove_dir_all(&custom_dir);
    fs::create_dir_all(&custom_dir).unwrap();
    let custom_metadata = custom_dir.join(format!("{}.torrent", SINGLE_TORRENT_INFO_HASH));
    let _ = fs::remove_file(&custom_metadata);

    let mut req = create_req("aria2.addTorrent");
    req.params
        .push(ValueBase::string_bytes(&read_fixture("single.torrent")));
    req.params
        .push(string_list(&["http://localhost/aria2-0.8.2.tar.bz2"]));
    let mut options = ValueBase::dict();
    options.put("dir", ValueBase::string(&custom_dir.to_string_lossy()));
    req.params.push(options);
    let res = get_method("aria2.addTorrent").execute(req, &e);
    assert_code(&res, 0);
    let gid = response_gid(&res);
    assert_eq!(
        Path::new(&find_group(&e, gid).borrow().get_first_file_path()),
        custom_dir.join("aria2-0.8.2.tar.bz2")
    );
    assert!(custom_metadata.exists());
}

#[test]
fn test_add_torrent_without_torrent() {
    let (e, _dir) = setup("test_add_torrent_without_torrent");
    assert_code(&execute("aria2.addTorrent", &e), 1);
}

#[test]
fn test_add_torrent_not_base64_torrent() {
    let (e, _dir) = setup("test_add_torrent_not_base64_torrent");
    let mut req = create_req("aria2.addTorrent");
    req.params.push(ValueBase::string("not torrent"));
    let res = get_method("aria2.addTorrent").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_torrent_with_position() {
    let (e, _dir) = setup("test_add_torrent_with_position");

    let mut req = create_req("aria2.addTorrent");
    req.params
        .push(ValueBase::string_bytes(&read_fixture("test.torrent")));
    req.params.push(ValueBase::list());
    req.params.push(ValueBase::dict());
    let res = get_method("aria2.addTorrent").execute(req, &e);
    assert_code(&res, 0);
    let ctx = reserved_group(&e, 0)
        .borrow()
        .download_context
        .as_ref()
        .unwrap()
        .clone();
    assert!(ctx.borrow().get_file_entries().len() > 1);

    let mut req = create_req("aria2.addTorrent");
    req.params
        .push(ValueBase::string_bytes(&read_fixture("single.torrent")));
    req.params.push(ValueBase::list());
    req.params.push(ValueBase::dict());
    req.params.push(ValueBase::integer(0));
    let res = get_method("aria2.addTorrent").execute(req, &e);
    assert_code(&res, 0);

    let ctx = reserved_group(&e, 0)
        .borrow()
        .download_context
        .as_ref()
        .unwrap()
        .clone();
    assert_eq!(ctx.borrow().get_file_entries().len(), 1);
}

#[test]
fn test_add_metalink() {
    let (e, dir) = setup("test_add_metalink");
    let metadata_path = dir.join(format!("{}.meta4", METALINK_INFO_HASH));
    let _ = fs::remove_file(&metadata_path);

    let res = add_metalink(&e);
    assert_code(&res, 0);
    let gids = response_gid_list(&res);
    assert_eq!(gids.len(), 2);
    assert!(!metadata_path.exists());

    e.option
        .borrow_mut()
        .put("rpc-save-upload-metadata", "true");
    let res = add_metalink(&e);
    assert_code(&res, 0);
    let gids = response_gid_list(&res);
    assert_eq!(gids.len(), 2);
    assert!(metadata_path.exists());
    assert_eq!(
        Path::new(&find_group(&e, gids[0]).borrow().get_first_file_path()),
        dir.join("aria2-5.0.0.tar.bz2")
    );
    assert_eq!(
        Path::new(&find_group(&e, gids[1]).borrow().get_first_file_path()),
        dir.join("aria2-5.0.0.deb")
    );

    let custom_dir = std::env::temp_dir()
        .join("aria2-rs-rpc-method-test")
        .join("test_add_metalink_custom");
    let _ = fs::remove_dir_all(&custom_dir);
    fs::create_dir_all(&custom_dir).unwrap();
    let custom_metadata = custom_dir.join(format!("{}.meta4", METALINK_INFO_HASH));
    let _ = fs::remove_file(&custom_metadata);

    let mut req = create_req("aria2.addMetalink");
    req.params
        .push(ValueBase::string_bytes(&read_metalink_fixture(
            "2files.metalink",
        )));
    let mut options = ValueBase::dict();
    options.put("dir", ValueBase::string(&custom_dir.to_string_lossy()));
    req.params.push(options);
    let res = get_method("aria2.addMetalink").execute(req, &e);
    assert_code(&res, 0);
    let gids = response_gid_list(&res);
    assert_eq!(gids.len(), 2);
    assert_eq!(
        Path::new(&find_group(&e, gids[0]).borrow().get_first_file_path()),
        custom_dir.join("aria2-5.0.0.tar.bz2")
    );
    assert!(custom_metadata.exists());
}

#[test]
fn test_add_metalink_without_metalink() {
    let (e, _dir) = setup("test_add_metalink_without_metalink");
    assert_code(&execute("aria2.addMetalink", &e), 1);
}

#[test]
fn test_add_metalink_not_base64_metalink() {
    let (e, _dir) = setup("test_add_metalink_not_base64_metalink");
    let mut req = create_req("aria2.addMetalink");
    req.params.push(ValueBase::string("not metalink"));
    let res = get_method("aria2.addMetalink").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_add_metalink_with_position() {
    let (e, dir) = setup("test_add_metalink_with_position");
    let mut req = create_req("aria2.addUri");
    req.params.push(string_list(&["http://uri"]));
    let res = get_method("aria2.addUri").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(e.request_group_man.borrow().get_reserved_groups().len(), 1);

    let mut req = create_req("aria2.addMetalink");
    req.params
        .push(ValueBase::string_bytes(&read_metalink_fixture(
            "2files.metalink",
        )));
    req.params.push(ValueBase::dict());
    req.params.push(ValueBase::integer(0));
    let res = get_method("aria2.addMetalink").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(
        Path::new(&reserved_group(&e, 0).borrow().get_first_file_path()),
        dir.join("aria2-5.0.0.tar.bz2")
    );
}

#[test]
fn test_get_option() {
    let (e, _dir) = setup("test_get_option");
    let option = e.option.borrow().clone();
    let group = new_request_group(&option);
    group.borrow_mut().option_mut().put("dir", "alpha");
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(Rc::clone(&group));

    let mut result = aria2_api::create_download_result(ErrorCode::FINISHED, "http://host/fin");
    result.option.put("dir", "bravo");
    e.request_group_man.borrow_mut().add_download_result(result);
    let result_gid = e.request_group_man.borrow().get_download_results()[0].gid;

    let mut req = create_req("aria2.getOption");
    req.params.push(ValueBase::string(&GroupId::to_hex(
        group.borrow().get_gid() as u64,
    )));
    let res = get_method("aria2.getOption").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(dict_string(&res.param, "dir"), "alpha");

    let mut req = create_req("aria2.getOption");
    req.params
        .push(ValueBase::string(&GroupId::to_hex(result_gid)));
    let res = get_method("aria2.getOption").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(dict_string(&res.param, "dir"), "bravo");

    let mut req = create_req("aria2.getOption");
    req.params
        .push(ValueBase::string(&GroupId::to_hex(new_gid())));
    let res = get_method("aria2.getOption").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_change_option() {
    let (e, _dir) = setup("test_change_option");
    let option = e.option.borrow().clone();
    let group = new_request_group(&option);
    let gid = group.borrow().get_gid() as u64;
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(Rc::clone(&group));

    e.bt_registry.borrow_mut().put(gid as u32, BtObject::new());
    e.bt_runtimes
        .borrow_mut()
        .insert(gid as u32, BtRuntime::new());

    let mut req = create_req("aria2.changeOption");
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    let mut options = ValueBase::dict();
    options.put("max-download-limit", ValueBase::string("100K"));
    options.put("bt-max-peers", ValueBase::string("100"));
    options.put("bt-request-peer-speed-limit", ValueBase::string("300K"));
    options.put("max-upload-limit", ValueBase::string("50K"));
    req.params.push(options);
    let res = get_method("aria2.changeOption").execute(req, &e);
    assert_code(&res, 0);

    assert_eq!(group.borrow().get_max_download_speed_limit(), 100 * ONE_K);
    assert_eq!(
        group.borrow().get_option().get_str("max-download-limit"),
        "102400"
    );
    assert_eq!(
        group
            .borrow()
            .get_option()
            .get_str("bt-request-peer-speed-limit"),
        "307200"
    );
    assert_eq!(group.borrow().get_option().get_str("bt-max-peers"), "100");
    assert_eq!(
        e.bt_runtimes
            .borrow()
            .get(&(gid as u32))
            .unwrap()
            .get_max_peers(),
        100
    );
    assert_eq!(group.borrow().get_max_upload_speed_limit(), 50 * ONE_K);
    assert_eq!(
        group.borrow().get_option().get_str("max-upload-limit"),
        "51200"
    );
}

#[test]
fn test_change_option_with_bad_option() {
    let (e, _dir) = setup("test_change_option_with_bad_option");
    let option = e.option.borrow().clone();
    let group = new_request_group(&option);
    let gid = group.borrow().get_gid() as u64;
    e.request_group_man.borrow_mut().add_reserved_group(group);

    let mut req = create_req("aria2.changeOption");
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    let mut options = ValueBase::dict();
    options.put("max-download-limit", ValueBase::string("badvalue"));
    req.params.push(options);
    let res = get_method("aria2.changeOption").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_change_option_with_not_allowed_option() {
    let (e, _dir) = setup("test_change_option_with_not_allowed_option");
    let option = e.option.borrow().clone();
    let group = new_request_group(&option);
    let gid = group.borrow().get_gid() as u64;
    e.request_group_man.borrow_mut().add_reserved_group(group);

    let mut req = create_req("aria2.changeOption");
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    let mut options = ValueBase::dict();
    options.put("max-overall-download-limit", ValueBase::string("100K"));
    req.params.push(options);
    let res = get_method("aria2.changeOption").execute(req, &e);
    assert_code(&res, 0);
}

#[test]
fn test_change_option_without_gid() {
    let (e, _dir) = setup("test_change_option_without_gid");
    assert_code(&execute("aria2.changeOption", &e), 1);
}

#[test]
fn test_change_global_option() {
    let (e, _dir) = setup("test_change_global_option");
    let mut req = create_req("aria2.changeGlobalOption");
    let mut options = ValueBase::dict();
    options.put("max-overall-download-limit", ValueBase::string("100K"));
    options.put("max-overall-upload-limit", ValueBase::string("50K"));
    req.params.push(options);
    let res = get_method("aria2.changeGlobalOption").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(
        e.request_group_man
            .borrow()
            .get_max_overall_download_speed_limit(),
        100 * ONE_K
    );
    assert_eq!(
        e.option.borrow().get_str("max-overall-download-limit"),
        "102400"
    );
    assert_eq!(
        e.request_group_man
            .borrow()
            .get_max_overall_upload_speed_limit(),
        50 * ONE_K
    );
    assert_eq!(
        e.option.borrow().get_str("max-overall-upload-limit"),
        "51200"
    );
}

#[test]
fn test_change_global_option_with_bad_option() {
    let (e, _dir) = setup("test_change_global_option_with_bad_option");
    let mut req = create_req("aria2.changeGlobalOption");
    let mut options = ValueBase::dict();
    options.put("max-overall-download-limit", ValueBase::string("badvalue"));
    req.params.push(options);
    let res = get_method("aria2.changeGlobalOption").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_change_global_option_with_not_allowed_option() {
    let (e, _dir) = setup("test_change_global_option_with_not_allowed_option");
    let mut req = create_req("aria2.changeGlobalOption");
    let mut options = ValueBase::dict();
    options.put("enable-rpc", ValueBase::string("100K"));
    req.params.push(options);
    let res = get_method("aria2.changeGlobalOption").execute(req, &e);
    assert_code(&res, 0);
}

#[test]
fn test_tell_status_without_gid() {
    let (e, _dir) = setup("test_tell_status_without_gid");
    assert_code(&execute("aria2.tellStatus", &e), 1);
}

#[test]
fn test_tell_waiting() {
    let (e, _dir) = setup("test_tell_waiting");
    add_uri(&e, "http://1/");
    add_uri(&e, "http://2/");
    add_uri(&e, "http://3/");
    let res = add_torrent(&e, "single.torrent");
    assert_code(&res, 0);

    let res = tell_waiting(&e, 1, 2);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 2);
    assert_eq!(
        dict_string(&as_list(&res.param)[0], "gid"),
        GroupId::to_hex(reserved_gid(&e, 1))
    );
    assert_eq!(
        dict_string(&as_list(&res.param)[1], "gid"),
        GroupId::to_hex(reserved_gid(&e, 2))
    );

    let res = tell_waiting(&e, 1, 3);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 3);

    let res = tell_waiting(&e, 1, 4);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 3);

    let res = tell_waiting(&e, i32::MAX as i64, 1);
    assert_code(&res, 0);
    assert!(as_list(&res.param).is_empty());

    let res = tell_waiting(&e, 1, i32::MAX as i64);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 3);

    let res = tell_waiting(&e, i32::MAX as i64, i32::MAX as i64);
    assert_code(&res, 0);
    assert!(as_list(&res.param).is_empty());

    let res = tell_waiting(&e, i32::MIN as i64, i32::MAX as i64);
    assert_code(&res, 0);
    assert!(as_list(&res.param).is_empty());

    let res = tell_waiting(&e, -1, 2);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 2);
    assert_eq!(
        dict_string(&as_list(&res.param)[0], "gid"),
        GroupId::to_hex(reserved_gid(&e, 3))
    );
    assert_eq!(
        dict_string(&as_list(&res.param)[1], "gid"),
        GroupId::to_hex(reserved_gid(&e, 2))
    );

    let res = tell_waiting(&e, -1, 100);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 4);

    let res = tell_waiting(&e, -5, 100);
    assert_code(&res, 0);
    assert!(as_list(&res.param).is_empty());

    let res = tell_waiting(&e, -4, 100);
    assert_code(&res, 0);
    assert_eq!(as_list(&res.param).len(), 1);
}

#[test]
fn test_tell_waiting_fail() {
    let (e, _dir) = setup("test_tell_waiting_fail");
    assert_code(&execute("aria2.tellWaiting", &e), 1);
}

#[test]
fn test_get_version() {
    let (e, _dir) = setup("test_get_version");
    let res = execute("aria2.getVersion", &e);
    assert_code(&res, 0);
    assert_eq!(dict_string(&res.param, "version"), PACKAGE_VERSION);
    let features = as_list(
        res.param
            .get("enabledFeatures")
            .expect("missing enabledFeatures"),
    );
    let mut joined = String::new();
    for feature in features {
        joined.push_str(as_str(feature));
        joined.push_str(", ");
    }
    assert_eq!(
        joined,
        format!("{}, ", aria2_rs::feature_config::feature_summary())
    );
}

#[test]
fn test_no_such_method() {
    let (e, _dir) = setup("test_no_such_method");
    let res = get_method("make.hamburger").execute(create_req("make.hamburger"), &e);
    assert_code(&res, 1);
    assert_eq!(
        dict_string(&res.param, "faultString"),
        "No such method: make.hamburger"
    );
}

#[test]
fn test_gather_stopped_download() {
    let mut result = aria2_api::create_download_result(ErrorCode::FINISHED, "http://host/fin");
    result.file_entries.clear();
    result.session_download_length = u64::MAX;
    result.session_time = 1;
    result.followed_by = vec![3, 4];
    result.following = 1;
    result.belongs_to = 2;

    let mut entry = ValueBase::dict();
    gather_stopped_download(&mut entry, &result, Vec::new());
    let followed_by = as_list(entry.get("followedBy").expect("missing followedBy"));
    assert_eq!(as_str(&followed_by[0]), GroupId::to_hex(3));
    assert_eq!(as_str(&followed_by[1]), GroupId::to_hex(4));
    assert_eq!(
        as_str(entry.get("following").expect("missing following")),
        GroupId::to_hex(1)
    );
    assert_eq!(
        as_str(entry.get("belongsTo").expect("missing belongsTo")),
        GroupId::to_hex(2)
    );

    let mut entry = ValueBase::dict();
    gather_stopped_download(&mut entry, &result, vec!["gid".to_string()]);
    assert_eq!(entry.size(), 1);
    assert!(entry.contains_key("gid"));
}

#[test]
fn test_gather_stopped_download_bt() {
    let mut result = aria2_api::create_download_result(ErrorCode::FINISHED, "");
    result.info_hash = util::from_hex("2089b05ecca3d829cee5497d2703803b52216d19").unwrap();
    result.torrent_attrs = Some(TorrentAttribute {
        creation_date: 1_000_000_007,
        ..TorrentAttribute::default()
    });

    let mut entry = ValueBase::dict();
    gather_stopped_download(&mut entry, &result, Vec::new());
    let bt_dict = entry.get("bittorrent").expect("missing bittorrent");
    assert_eq!(dict_integer(bt_dict, "creationDate"), 1_000_000_007);
}

#[test]
fn test_gather_progress_common() {
    let (e, dir) = setup("test_gather_progress_common");
    let option = e.option.borrow().clone();
    let mut dctx = DownloadContext::with_params(0, 0, "aria2.tar.bz2");
    dctx.get_first_file_entry_mut()
        .unwrap()
        .add_uri("http://localhost/aria2.tar.bz2");
    let group = RequestGroup::new(new_gid() as i64, option);
    let followed_by: Vec<i64> = (0..2).map(|_| new_gid() as i64).collect();
    let leader = new_gid();
    let parent = new_gid();

    let mut group = RequestGroup::new(group.get_gid(), group.get_option().clone());
    group.set_download_context(Rc::new(RefCell::new(dctx)));
    for gid in &followed_by {
        group.add_followed_by(*gid);
    }
    group.set_following(leader as i64);
    group.set_belongs_to(parent as i64);

    let mut entry = ValueBase::dict();
    gather_progress_common(&mut entry, &group, Vec::new());
    let followed_by_res = as_list(entry.get("followedBy").expect("missing followedBy"));
    assert_eq!(
        as_str(&followed_by_res[0]),
        GroupId::to_hex(followed_by[0] as u64)
    );
    assert_eq!(
        as_str(&followed_by_res[1]),
        GroupId::to_hex(followed_by[1] as u64)
    );
    assert_eq!(
        as_str(entry.get("following").expect("missing following")),
        GroupId::to_hex(leader)
    );
    assert_eq!(
        as_str(entry.get("belongsTo").expect("missing belongsTo")),
        GroupId::to_hex(parent)
    );

    let files = as_list(entry.get("files").expect("missing files"));
    assert_eq!(files.len(), 1);
    assert_eq!(dict_string(&files[0], "path"), "aria2.tar.bz2");
    let uris = as_list(files[0].get("uris").expect("missing uris"));
    assert_eq!(
        dict_string(&uris[0], "uri"),
        "http://localhost/aria2.tar.bz2"
    );
    assert_eq!(dict_string(&entry, "dir"), dir.to_string_lossy());

    let mut entry = ValueBase::dict();
    gather_progress_common(&mut entry, &group, vec!["gid".to_string()]);
    assert_eq!(entry.size(), 1);
    assert!(entry.contains_key("gid"));
}

#[test]
fn test_gather_bittorrent_metadata() {
    let mut option = Options::new();
    option.put("dir", ".");
    let mut dctx = DownloadContext::default();
    helper::load(
        fixture_path("test.torrent").to_str().unwrap(),
        &mut dctx,
        &option,
        None,
    )
    .expect("failed to load test.torrent");

    let mut bt_dict = ValueBase::dict();
    gather_bittorrent_metadata(&mut bt_dict, &helper::get_torrent_attrs(&dctx));
    assert_eq!(dict_string(&bt_dict, "comment"), "REDNOAH.COM RULES");
    assert_eq!(dict_integer(&bt_dict, "creationDate"), 1_123_456_789);
    assert_eq!(dict_string(&bt_dict, "mode"), "multi");
    assert_eq!(
        dict_string(bt_dict.get("info").expect("missing info"), "name"),
        "aria2-test"
    );

    let announce_list = as_list(bt_dict.get("announceList").expect("missing announceList"));
    assert_eq!(announce_list.len(), 3);
    assert_eq!(as_str(&as_list(&announce_list[0])[0]), "http://tracker1");
    assert_eq!(as_str(&as_list(&announce_list[1])[0]), "http://tracker2");
    assert_eq!(as_str(&as_list(&announce_list[2])[0]), "http://tracker3");

    let mut attrs = helper::get_torrent_attrs(&dctx);
    attrs.comment.clear();
    attrs.creation_date = 0;
    attrs.mode = BT_FILE_MODE_NONE;
    attrs.metadata.clear();
    let mut bt_dict = ValueBase::dict();
    gather_bittorrent_metadata(&mut bt_dict, &attrs);
    assert!(!bt_dict.contains_key("comment"));
    assert!(!bt_dict.contains_key("creationDate"));
    assert!(!bt_dict.contains_key("mode"));
    assert!(!bt_dict.contains_key("info"));
    assert!(bt_dict.contains_key("announceList"));
}

#[test]
fn test_change_position() {
    let (e, _dir) = setup("test_change_position");
    let option = e.option.borrow().clone();
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(new_request_group(&option));
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(new_request_group(&option));
    let gid = reserved_gid(&e, 0);

    let mut req = create_req("aria2.changePosition");
    req.params.push(ValueBase::string(&GroupId::to_hex(gid)));
    req.params.push(ValueBase::integer(1));
    req.params.push(ValueBase::string("POS_SET"));
    let res = get_method("aria2.changePosition").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(as_integer(&res.param), 1);
    assert_eq!(reserved_gid(&e, 1), gid);
}

#[test]
fn test_change_position_fail() {
    let (e, _dir) = setup("test_change_position_fail");
    assert_code(&execute("aria2.changePosition", &e), 1);

    let mut req = create_req("aria2.changePosition");
    req.params.push(ValueBase::string("1"));
    req.params.push(ValueBase::integer(2));
    req.params.push(ValueBase::string("bad keyword"));
    let res = get_method("aria2.changePosition").execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_get_session_info() {
    let (e, _dir) = setup("test_get_session_info");
    let res = execute("aria2.getSessionInfo", &e);
    assert_code(&res, 0);
    assert_eq!(
        dict_string(&res.param, "sessionId"),
        util::to_hex(&e.session_id)
    );
}

#[test]
fn test_change_uri() {
    let (e, _dir) = setup("test_change_uri");
    let option = e.option.borrow().clone();
    let mut entries = vec![FileEntry::default(); 3];
    entries[1].add_uri("http://example.org/aria2.tar.bz2");
    entries[1].add_uri("http://example.org/mustremove1");
    entries[1].add_uri("http://example.org/mustremove2");
    let mut dctx = DownloadContext::default();
    dctx.set_file_entries(entries);
    let mut group = RequestGroup::new(new_gid() as i64, option);
    group.set_download_context(Rc::new(RefCell::new(dctx)));
    let gid = group.get_gid() as u64;
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(Rc::new(RefCell::new(group)));

    let mut req = change_uri_req(gid, 2);
    req.params.push(string_list(&[
        "http://example.org/added1",
        "http://example.org/added2",
        "baduri",
        "http://example.org/added3",
    ]));
    let res = get_method("aria2.changeUri").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(as_integer(&as_list(&res.param)[0]), 2);
    assert_eq!(as_integer(&as_list(&res.param)[1]), 3);
    assert!(file_entry_at(&e, gid, 0).get_remaining_uris().is_empty());
    assert!(file_entry_at(&e, gid, 2).get_remaining_uris().is_empty());
    assert_eq!(
        file_entry_at(&e, gid, 1).get_remaining_uris(),
        vec![
            "http://example.org/aria2.tar.bz2",
            "http://example.org/added1",
            "http://example.org/added2",
            "http://example.org/added3",
        ]
    );

    let mut req = change_uri_req(gid, 2);
    req.params.push(string_list(&[
        "http://example.org/added1-1",
        "http://example.org/added1-2",
    ]));
    req.params.push(ValueBase::integer(2));
    let res = get_method("aria2.changeUri").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(as_integer(&as_list(&res.param)[0]), 0);
    assert_eq!(as_integer(&as_list(&res.param)[1]), 2);
    let uris = file_entry_at(&e, gid, 1).get_remaining_uris();
    assert_eq!(uris.len(), 6);
    assert_eq!(uris[2], "http://example.org/added1-1");
    assert_eq!(uris[3], "http://example.org/added1-2");

    let mut req = change_uri_req(gid, 1);
    req.params.push(string_list(&[
        "http://example.org/added1-1",
        "http://example.org/added1-2",
    ]));
    req.params.push(ValueBase::integer(1000));
    let res = get_method("aria2.changeUri").execute(req, &e);
    assert_code(&res, 0);
    assert_eq!(as_integer(&as_list(&res.param)[0]), 0);
    assert_eq!(as_integer(&as_list(&res.param)[1]), 2);
    assert_eq!(
        file_entry_at(&e, gid, 0).get_remaining_uris(),
        vec!["http://example.org/added1-1", "http://example.org/added1-2",]
    );
}

#[test]
fn test_change_uri_fail() {
    let (e, _dir) = setup("test_change_uri_fail");
    let option = e.option.borrow().clone();
    let mut dctx = DownloadContext::default();
    dctx.set_file_entries(vec![FileEntry::default(); 3]);
    let mut group = RequestGroup::new(new_gid() as i64, option);
    group.set_download_context(Rc::new(RefCell::new(dctx)));
    let gid = group.get_gid() as u64;
    e.request_group_man
        .borrow_mut()
        .add_reserved_group(Rc::new(RefCell::new(group)));

    let method = "aria2.changeUri";
    let res = get_method(method).execute(change_uri_empty_req(gid, 1), &e);
    assert_code(&res, 0);

    let res = get_method(method).execute(change_uri_empty_req(gid, 0), &e);
    assert_code(&res, 1);

    let res = get_method(method).execute(change_uri_empty_req(new_gid(), 1), &e);
    assert_code(&res, 1);

    let res = get_method(method).execute(change_uri_empty_req(gid, 4), &e);
    assert_code(&res, 1);

    let mut req = change_uri_empty_req(gid, 1);
    req.params.set_index(1, ValueBase::string("0"));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 1);

    let mut req = change_uri_empty_req(gid, 1);
    req.params.set_index(2, ValueBase::string("http://url"));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 1);

    let mut req = change_uri_empty_req(gid, 1);
    req.params.set_index(2, ValueBase::list());
    req.params.set_index(3, ValueBase::string("http://url"));
    let res = get_method(method).execute(req, &e);
    assert_code(&res, 1);
}

#[test]
fn test_pause() {
    let (e, _dir) = setup("test_pause");
    let mut option = e.option.borrow().clone();
    option.put("force-sequential", "true");
    let uris = vec![
        "http://url1".to_string(),
        "http://url2".to_string(),
        "http://url3".to_string(),
    ];
    let mut created = Vec::new();
    download_helper::create_request_group_for_uri(
        &mut created,
        &option,
        &uris,
        false,
        false,
        false,
    )
    .expect("failed to create request groups");
    assert_eq!(created.len(), 3);
    let groups: Vec<Rc<RefCell<RequestGroup>>> = created
        .into_iter()
        .map(|group| Rc::new(RefCell::new(group)))
        .collect();
    e.request_group_man
        .borrow_mut()
        .add_reserved_groups(groups.clone());

    let gid = GroupId::to_hex(groups[0].borrow().get_gid() as u64);
    let mut req = create_req("aria2.pause");
    req.params.push(ValueBase::string(&gid));
    let res = get_method("aria2.pause").execute(req, &e);
    assert_code(&res, 0);
    assert!(groups[0].borrow().is_pause_requested());

    let mut req = create_req("aria2.unpause");
    req.params.push(ValueBase::string(&gid));
    let res = get_method("aria2.unpause").execute(req, &e);
    assert_code(&res, 0);
    assert!(!groups[0].borrow().is_pause_requested());

    let res = execute("aria2.pauseAll", &e);
    assert_code(&res, 0);
    assert_all_paused(&e, &groups, true);

    let res = execute("aria2.unpauseAll", &e);
    assert_code(&res, 0);
    assert_all_paused(&e, &groups, false);

    let res = execute("aria2.forcePauseAll", &e);
    assert_code(&res, 0);
    assert_all_paused(&e, &groups, true);
}

#[test]
fn test_system_multicall() {
    let (e, _dir) = setup("test_system_multicall");
    let mut req = create_req("system.multicall");
    let mut requests = ValueBase::list();

    for i in 0..2 {
        let mut call = ValueBase::dict();
        call.put("methodName", ValueBase::string("aria2.addUri"));
        let mut params = ValueBase::list();
        params.push(string_list(&[&format!("http://localhost/{}", i)]));
        call.put("params", params);
        requests.push(call);
    }

    let mut call = ValueBase::dict();
    call.put("methodName", ValueBase::string("not exists"));
    call.put("params", ValueBase::list());
    requests.push(call);

    requests.push(ValueBase::string("not struct"));

    let mut call = ValueBase::dict();
    call.put("methodName", ValueBase::string("system.multicall"));
    call.put("params", ValueBase::list());
    requests.push(call);

    let mut call = ValueBase::dict();
    call.put("methodName", ValueBase::string("aria2.getVersion"));
    requests.push(call);

    let mut call = ValueBase::dict();
    call.put("methodName", ValueBase::string("aria2.getVersion"));
    call.put("params", ValueBase::list());
    requests.push(call);

    req.params.push(requests);
    let res = get_method("system.multicall").execute(req, &e);
    assert_code(&res, 0);
    let results = as_list(&res.param);
    assert_eq!(results.len(), 7);
    assert_eq!(
        as_str(&as_list(&results[0])[0]),
        GroupId::to_hex(reserved_gid(&e, 0))
    );
    assert_eq!(
        as_str(&as_list(&results[1])[0]),
        GroupId::to_hex(reserved_gid(&e, 1))
    );
    assert_eq!(dict_integer(&results[2], "faultCode"), 1);
    assert_eq!(dict_integer(&results[3], "faultCode"), 1);
    assert_eq!(dict_integer(&results[4], "faultCode"), 1);
    assert!(matches!(results[5], ValueBase::List(_)));
    assert!(matches!(results[6], ValueBase::List(_)));
}

#[test]
fn test_system_multicall_fail() {
    let (e, _dir) = setup("test_system_multicall_fail");
    assert_code(&execute("system.multicall", &e), 1);
}

#[test]
fn test_system_list_methods() {
    let (e, _dir) = setup("test_system_list_methods");
    let res = execute("system.listMethods", &e);
    assert_code(&res, 0);
    let names = as_list(&res.param);
    let expected = all_method_names();
    assert_eq!(names.len(), expected.len());
    for (actual, expected) in names.iter().zip(expected) {
        assert_eq!(as_str(actual), expected);
    }
}

#[test]
fn test_system_list_notifications() {
    let (e, _dir) = setup("test_system_list_notifications");
    let res = execute("system.listNotifications", &e);
    assert_code(&res, 0);
    let names = as_list(&res.param);
    let expected = all_notifications_names();
    assert_eq!(names.len(), expected.len());
    for (actual, expected) in names.iter().zip(expected) {
        assert_eq!(as_str(actual), expected);
    }
}
