//! JSON-RPC and XML-RPC method dispatch.
//!
//! Migrated from aria2 `RpcMethod.cc`, `RpcMethodImpl.cc`, and
//! `RpcMethodFactory.cc`. This module intentionally exposes the same public
//! dispatch surface used by the migrated integration tests: method lookup,
//! method execution, notification names, and the three gather helpers.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::base64;
use crate::bittorrent::helper::{self, TorrentAttribute, BT_FILE_MODE_NONE};
use crate::download_helper;
use crate::exception::Exception;
use crate::feature_config::{str_supported_feature, Feature};
use crate::group_id::{GroupId, GroupIdError};
use crate::message_digest::MessageDigest;
use crate::option::Options;
use crate::option_handler::{
    ArgType, BooleanOptionHandler, DefaultOptionHandler, NumberOptionHandler, OptionHandler,
    ParameterOptionHandler, UnitNumberOptionHandler,
};
use crate::option_parser::OptionParser;
use crate::request_group::{DownloadResult, ErrorCode, HaltReason, RequestGroup};
use crate::request_group_man::OffsetMode;
use crate::rpc_helper::RpcRequest;
use crate::rpc_response::{not_authorized, Authorization, RpcResponse};
use crate::session::DownloadEngine;
use crate::session_serializer::SessionSerializer;
use crate::util;
use crate::value_base::ValueBase;

/// Version string reported by `aria2.getVersion`.
pub const PACKAGE_VERSION: &str = "1.37.0";

const KEY_GID: &str = "gid";
const KEY_ERROR_CODE: &str = "errorCode";
const KEY_ERROR_MESSAGE: &str = "errorMessage";
const KEY_STATUS: &str = "status";
const KEY_TOTAL_LENGTH: &str = "totalLength";
const KEY_COMPLETED_LENGTH: &str = "completedLength";
const KEY_DOWNLOAD_SPEED: &str = "downloadSpeed";
const KEY_UPLOAD_SPEED: &str = "uploadSpeed";
const KEY_UPLOAD_LENGTH: &str = "uploadLength";
const KEY_CONNECTIONS: &str = "connections";
const KEY_BITFIELD: &str = "bitfield";
const KEY_PIECE_LENGTH: &str = "pieceLength";
const KEY_NUM_PIECES: &str = "numPieces";
const KEY_FOLLOWED_BY: &str = "followedBy";
const KEY_FOLLOWING: &str = "following";
const KEY_BELONGS_TO: &str = "belongsTo";
const KEY_INFO_HASH: &str = "infoHash";
const KEY_NUM_SEEDERS: &str = "numSeeders";
const KEY_SEEDER: &str = "seeder";
const KEY_INDEX: &str = "index";
const KEY_PATH: &str = "path";
const KEY_SELECTED: &str = "selected";
const KEY_LENGTH: &str = "length";
const KEY_URI: &str = "uri";
const KEY_VERSION: &str = "version";
const KEY_ENABLED_FEATURES: &str = "enabledFeatures";
const KEY_METHOD_NAME: &str = "methodName";
const KEY_PARAMS: &str = "params";
const KEY_SESSION_ID: &str = "sessionId";
const KEY_FILES: &str = "files";
const KEY_DIR: &str = "dir";
const KEY_URIS: &str = "uris";
const KEY_BITTORRENT: &str = "bittorrent";
const KEY_INFO: &str = "info";
const KEY_NAME: &str = "name";
const KEY_ANNOUNCE_LIST: &str = "announceList";
const KEY_COMMENT: &str = "comment";
const KEY_CREATION_DATE: &str = "creationDate";
const KEY_MODE: &str = "mode";
const KEY_SERVERS: &str = "servers";
const KEY_NUM_WAITING: &str = "numWaiting";
const KEY_NUM_STOPPED: &str = "numStopped";
const KEY_NUM_ACTIVE: &str = "numActive";
const KEY_NUM_STOPPED_TOTAL: &str = "numStoppedTotal";

const VLB_ACTIVE: &str = "active";
const VLB_WAITING: &str = "waiting";
const VLB_PAUSED: &str = "paused";
const VLB_REMOVED: &str = "removed";
const VLB_ERROR: &str = "error";
const VLB_COMPLETE: &str = "complete";
const VLB_USED: &str = "used";

fn requested_key(keys: &[String], key: &str) -> bool {
    keys.is_empty() || keys.iter().any(|item| item == key)
}

fn strings_from_list(list: &[ValueBase]) -> Vec<String> {
    let mut result = Vec::new();
    for item in list {
        if let Some(text) = item.as_str() {
            result.push(text.to_string());
        }
    }
    result
}

fn missing_param(index: usize) -> String {
    format!("The parameter at {} is required but missing.", index)
}

fn wrong_param_type(index: usize) -> String {
    format!("The parameter at {} has wrong type.", index)
}

fn required_string(req: &RpcRequest, index: usize) -> Result<String, String> {
    let value = req
        .params
        .get_index(index)
        .ok_or_else(|| missing_param(index))?;
    value
        .as_str()
        .map(|text| text.to_string())
        .ok_or_else(|| wrong_param_type(index))
}

fn required_list(req: &RpcRequest, index: usize) -> Result<&[ValueBase], String> {
    let value = req
        .params
        .get_index(index)
        .ok_or_else(|| missing_param(index))?;
    value
        .as_list()
        .ok_or_else(|| wrong_param_type(index))
}

fn optional_list(req: &RpcRequest, index: usize) -> Result<Option<&[ValueBase]>, String> {
    match req.params.get_index(index) {
        None => Ok(None),
        Some(value) => value
            .as_list()
            .map(Some)
            .ok_or_else(|| wrong_param_type(index)),
    }
}

fn required_dict(req: &RpcRequest, index: usize) -> Result<&BTreeMap<String, ValueBase>, String> {
    let value = req
        .params
        .get_index(index)
        .ok_or_else(|| missing_param(index))?;
    value
        .as_dict()
        .ok_or_else(|| wrong_param_type(index))
}

fn optional_dict(req: &RpcRequest, index: usize) -> Result<Option<&BTreeMap<String, ValueBase>>, String> {
    match req.params.get_index(index) {
        None => Ok(None),
        Some(value) => value
            .as_dict()
            .map(Some)
            .ok_or_else(|| wrong_param_type(index)),
    }
}

fn required_integer(req: &RpcRequest, index: usize) -> Result<i64, String> {
    let value = req
        .params
        .get_index(index)
        .ok_or_else(|| missing_param(index))?;
    value
        .as_integer()
        .ok_or_else(|| wrong_param_type(index))
}

fn required_integer_ge(req: &RpcRequest, index: usize, min: i64) -> Result<i64, String> {
    let value = required_integer(req, index)?;
    if value >= min {
        Ok(value)
    } else {
        Err(format!(
            "The integer parameter at {} has invalid value: the value must be greater than or equal to {}.",
            index, min
        ))
    }
}

fn optional_integer(req: &RpcRequest, index: usize) -> Result<Option<i64>, String> {
    match req.params.get_index(index) {
        None => Ok(None),
        Some(value) => value
            .as_integer()
            .map(Some)
            .ok_or_else(|| wrong_param_type(index)),
    }
}

fn check_position(req: &RpcRequest, index: usize) -> Result<(bool, i64), String> {
    match optional_integer(req, index)? {
        Some(position) if position >= 0 => Ok((true, position)),
        Some(_) => Err("Position must be greater than or equal to 0.".to_string()),
        None => Ok((false, 0)),
    }
}

fn str2gid(text: &str) -> Result<u64, String> {
    if text.len() > std::mem::size_of::<u64>() * 2 {
        return Err(format!("Invalid GID {}", text));
    }
    match GroupId::expand_unique(text) {
        Ok(gid) => Ok(gid),
        Err(GroupIdError::NotUnique) => Err(format!("GID {} is not unique", text)),
        Err(GroupIdError::NotFound) => Err(format!("GID {} is not found", text)),
        Err(GroupIdError::Invalid) => Err(format!("Invalid GID {}", text)),
    }
}

fn create_ok_response() -> ValueBase {
    ValueBase::string("OK")
}

fn create_gid_response(gid: u64) -> ValueBase {
    ValueBase::string(&GroupId::to_hex(gid))
}

fn create_error_response(req: &RpcRequest, msg: &str) -> ValueBase {
    let mut result = ValueBase::dict();
    if req.json_rpc {
        result.put("code", ValueBase::integer(1));
        result.put("message", ValueBase::string(msg));
    } else {
        result.put("faultCode", ValueBase::integer(1));
        result.put("faultString", ValueBase::string(msg));
    }
    result
}

fn hex_sha1(data: &[u8]) -> String {
    let mut digest = MessageDigest::sha1();
    digest.update(data);
    util::to_hex(&digest.digest())
}

fn save_metadata(filename: &str, data: &[u8]) -> bool {
    std::fs::write(filename, data).is_ok()
}

fn option_parser() -> OptionParser {
    let mut parser = OptionParser::new();

    let mut handler = ParameterOptionHandler::new_with_args(
        "file-allocation",
        "",
        "prealloc",
        vec![
            "none".to_string(),
            "prealloc".to_string(),
            "trunc".to_string(),
            "falloc".to_string(),
        ],
        '\0',
    );
    handler.set_initial_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = DefaultOptionHandler::new_with_args("dir", "", "", "", ArgType::ReqArg, '\0');
    handler.set_initial_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = DefaultOptionHandler::new_with_args(
        "out",
        "",
        "",
        "",
        ArgType::ReqArg,
        'o',
    );
    handler.set_initial_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = BooleanOptionHandler::new_with_args(
        "pause",
        "",
        "false",
        ArgType::OptArg,
        '\0',
    );
    handler.set_initial_option(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = NumberOptionHandler::new_with_args("split", "", "5", 1, -1, '\0');
    handler.set_initial_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler =
        NumberOptionHandler::new_with_args("max-connection-per-server", "", "1", 1, 16, '\0');
    handler.set_initial_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler =
        NumberOptionHandler::new_with_args("max-download-result", "", "1000", 0, -1, '\0');
    handler.set_change_global_option(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = UnitNumberOptionHandler::new_with_args("max-download-limit", "", "0", 0, -1, '\0');
    handler.set_initial_option(true);
    handler.set_change_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = UnitNumberOptionHandler::new_with_args("max-upload-limit", "", "0", 0, -1, '\0');
    handler.set_initial_option(true);
    handler.set_change_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = NumberOptionHandler::new_with_args("bt-max-peers", "", "55", 0, -1, '\0');
    handler.set_initial_option(true);
    handler.set_change_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = UnitNumberOptionHandler::new_with_args(
        "bt-request-peer-speed-limit",
        "",
        "50K",
        0,
        -1,
        '\0',
    );
    handler.set_initial_option(true);
    handler.set_change_option(true);
    handler.set_change_global_option(true);
    handler.set_change_option_for_reserved(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = UnitNumberOptionHandler::new_with_args(
        "max-overall-download-limit",
        "",
        "0",
        0,
        -1,
        '\0',
    );
    handler.set_change_global_option(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler =
        UnitNumberOptionHandler::new_with_args("max-overall-upload-limit", "", "0", 0, -1, '\0');
    handler.set_change_global_option(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = BooleanOptionHandler::new_with_args(
        "rpc-save-upload-metadata",
        "",
        "true",
        ArgType::OptArg,
        '\0',
    );
    handler.set_initial_option(true);
    handler.set_change_global_option(true);
    parser.add_option_handler(Box::new(handler));

    let mut handler = NumberOptionHandler::new_with_args(
        "max-concurrent-downloads",
        "",
        "5",
        1,
        -1,
        '\0',
    );
    handler.set_change_global_option(true);
    parser.add_option_handler(Box::new(handler));

    parser
}

fn gather_option<F>(
    option: &mut Options,
    dict: Option<&BTreeMap<String, ValueBase>>,
    mut predicate: F,
) -> Result<(), String>
where
    F: FnMut(&dyn OptionHandler) -> bool,
{
    let Some(dict) = dict else {
        return Ok(());
    };
    let parser = option_parser();
    for (name, value) in dict {
        let Some(handler) = parser.find(name) else {
            continue;
        };
        if !predicate(handler) {
            continue;
        }
        match value {
            ValueBase::String(_) => {
                let text = value.as_str().unwrap_or_default();
                handler
                    .parse(option, text)
                    .map_err(|exception: Exception| exception.msg)?;
            }
            ValueBase::List(items) if handler.get_cumulative() => {
                for item in items {
                    if let Some(text) = item.as_str() {
                        handler
                            .parse(option, text)
                            .map_err(|exception: Exception| exception.msg)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn gather_request_option(option: &mut Options, dict: Option<&BTreeMap<String, ValueBase>>) -> Result<(), String> {
    gather_option(option, dict, |handler| handler.get_initial_option())
}

/// C++ `RpcMethod::gatherChangeableOption`: an option goes to the immediate
/// option set when changeable, otherwise to the reserved/pending option set.
fn gather_changeable_option(
    option: &mut Options,
    pending_option: &mut Options,
    dict: Option<&BTreeMap<String, ValueBase>>,
) -> Result<(), String> {
    let Some(dict) = dict else {
        return Ok(());
    };
    let parser = option_parser();
    for (name, value) in dict {
        let Some(handler) = parser.find(name) else {
            continue;
        };
        let target: &mut Options = if handler.get_change_option() {
            &mut *option
        } else if handler.get_change_option_for_reserved() {
            &mut *pending_option
        } else {
            continue;
        };
        match value {
            ValueBase::String(_) => {
                let text = value.as_str().unwrap_or_default();
                handler
                    .parse(target, text)
                    .map_err(|exception: Exception| exception.msg)?;
            }
            ValueBase::List(items) if handler.get_cumulative() => {
                for item in items {
                    if let Some(text) = item.as_str() {
                        handler
                            .parse(target, text)
                            .map_err(|exception: Exception| exception.msg)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn gather_changeable_option_for_reserved(option: &mut Options, dict: Option<&BTreeMap<String, ValueBase>>) -> Result<(), String> {
    gather_option(option, dict, |handler| handler.get_change_option_for_reserved())
}

fn gather_changeable_global_option(option: &mut Options, dict: Option<&BTreeMap<String, ValueBase>>) -> Result<(), String> {
    gather_option(option, dict, |handler| handler.get_change_global_option())
}

fn add_request_group(
    group: RequestGroup,
    engine: &DownloadEngine,
    pos_given: bool,
    pos: i64,
) -> Result<ValueBase, String> {
    let gid = group.get_gid() as u64;
    let group = Rc::new(RefCell::new(group));
    let mut manager = engine.request_group_man.borrow_mut();
    if pos_given {
        manager.insert_reserved_group(pos as usize, vec![Rc::clone(&group)]);
    } else {
        manager.add_reserved_group(group);
    }
    manager.request_queue_check();
    Ok(create_gid_response(gid))
}

fn pause_request_group(group: &Rc<RefCell<RequestGroup>>, reserved: bool, force_pause: bool) -> bool {
    let proceed = {
        let group = group.borrow();
        (reserved && !group.is_pause_requested())
            || (!reserved
                && !group.is_force_halt_requested()
                && ((force_pause && group.is_halt_requested() && group.is_pause_requested())
                    || (!group.is_halt_requested() && !group.is_pause_requested())))
    };
    if !proceed {
        return false;
    }
    let mut group = group.borrow_mut();
    if !reserved {
        if force_pause {
            group.set_force_halt_requested(true, HaltReason::None);
        } else {
            group.set_halt_requested(true, HaltReason::None);
        }
    }
    group.set_pause_requested(true);
    true
}

fn pause_all(engine: &DownloadEngine, force_pause: bool) -> ValueBase {
    let active: Vec<Rc<RefCell<RequestGroup>>> = engine
        .request_group_man
        .borrow()
        .get_request_groups()
        .to_vec();
    for group in active {
        pause_request_group(&group, false, force_pause);
    }
    let reserved: Vec<Rc<RefCell<RequestGroup>>> = engine
        .request_group_man
        .borrow()
        .get_reserved_groups()
        .to_vec();
    for group in reserved {
        pause_request_group(&group, true, force_pause);
    }
    create_ok_response()
}

fn create_uri_entries(list: &mut ValueBase, file: &crate::file_entry::FileEntry) {
    for uri in file.get_spent_uris() {
        let mut entry = ValueBase::dict();
        entry.put(KEY_URI, ValueBase::string(uri));
        entry.put(KEY_STATUS, ValueBase::string(VLB_USED));
        list.push(entry);
    }
    for uri in file.get_remaining_uris() {
        let mut entry = ValueBase::dict();
        entry.put(KEY_URI, ValueBase::string(&uri));
        entry.put(KEY_STATUS, ValueBase::string(VLB_WAITING));
        list.push(entry);
    }
}

fn create_file_entries(list: &mut ValueBase, files: &[crate::file_entry::FileEntry]) {
    for (index, file) in files.iter().enumerate() {
        let mut entry = ValueBase::dict();
        entry.put(KEY_INDEX, ValueBase::string(&util::uitos((index + 1) as i64, false)));
        entry.put(KEY_PATH, ValueBase::string(file.get_path()));
        entry.put(
            KEY_SELECTED,
            ValueBase::string(if file.is_requested() { "true" } else { "false" }),
        );
        entry.put(KEY_LENGTH, ValueBase::string(&util::itos(file.get_length() as i64, false)));
        entry.put(KEY_COMPLETED_LENGTH, ValueBase::string("0"));
        let mut uris = ValueBase::list();
        create_uri_entries(&mut uris, file);
        entry.put(KEY_URIS, uris);
        list.push(entry);
    }
}

fn error_code_to_i64(code: ErrorCode) -> i64 {
    crate::aria2_api::error_code_to_i32(code) as i64
}

/// Fills `entry` with the stopped-download fields requested by `keys`.
pub fn gather_stopped_download(entry: &mut ValueBase, result: &DownloadResult, keys: Vec<String>) {
    if requested_key(&keys, KEY_GID) {
        entry.put(KEY_GID, ValueBase::string(&GroupId::to_hex(result.gid)));
    }
    if requested_key(&keys, KEY_ERROR_CODE) {
        entry.put(KEY_ERROR_CODE, ValueBase::string(&util::itos(error_code_to_i64(result.result), false)));
    }
    if requested_key(&keys, KEY_ERROR_MESSAGE) {
        entry.put(KEY_ERROR_MESSAGE, ValueBase::string(&result.result_message));
    }
    if requested_key(&keys, KEY_STATUS) {
        let status = match result.result {
            ErrorCode::REMOVED => VLB_REMOVED,
            ErrorCode::FINISHED => VLB_COMPLETE,
            _ => VLB_ERROR,
        };
        entry.put(KEY_STATUS, ValueBase::string(status));
    }
    if requested_key(&keys, KEY_FOLLOWED_BY) && !result.followed_by.is_empty() {
        let mut list = ValueBase::list();
        for gid in &result.followed_by {
            list.push(ValueBase::string(&GroupId::to_hex(*gid)));
        }
        entry.put(KEY_FOLLOWED_BY, list);
    }
    if requested_key(&keys, KEY_FOLLOWING) && result.following != 0 {
        entry.put(KEY_FOLLOWING, ValueBase::string(&GroupId::to_hex(result.following)));
    }
    if requested_key(&keys, KEY_BELONGS_TO) && result.belongs_to != 0 {
        entry.put(KEY_BELONGS_TO, ValueBase::string(&GroupId::to_hex(result.belongs_to)));
    }
    if requested_key(&keys, KEY_FILES) {
        let mut files = ValueBase::list();
        create_file_entries(&mut files, &result.file_entries);
        entry.put(KEY_FILES, files);
    }
    if requested_key(&keys, KEY_TOTAL_LENGTH) {
        entry.put(KEY_TOTAL_LENGTH, ValueBase::string(&util::itos(result.total_length, false)));
    }
    if requested_key(&keys, KEY_COMPLETED_LENGTH) {
        entry.put(KEY_COMPLETED_LENGTH, ValueBase::string(&util::itos(result.completed_length, false)));
    }
    if requested_key(&keys, KEY_UPLOAD_LENGTH) {
        entry.put(KEY_UPLOAD_LENGTH, ValueBase::string(&util::itos(result.upload_length, false)));
    }
    if requested_key(&keys, KEY_BITFIELD) && !result.bitfield.is_empty() {
        entry.put(KEY_BITFIELD, ValueBase::string(&util::to_hex(&result.bitfield)));
    }
    if requested_key(&keys, KEY_DOWNLOAD_SPEED) {
        entry.put(KEY_DOWNLOAD_SPEED, ValueBase::string("0"));
    }
    if requested_key(&keys, KEY_UPLOAD_SPEED) {
        entry.put(KEY_UPLOAD_SPEED, ValueBase::string("0"));
    }
    if !result.info_hash.is_empty() {
        if requested_key(&keys, KEY_INFO_HASH) {
            entry.put(KEY_INFO_HASH, ValueBase::string(&util::to_hex(&result.info_hash)));
        }
        if requested_key(&keys, KEY_NUM_SEEDERS) {
            entry.put(KEY_NUM_SEEDERS, ValueBase::string("0"));
        }
    }
    if requested_key(&keys, KEY_PIECE_LENGTH) {
        entry.put(KEY_PIECE_LENGTH, ValueBase::string(&util::itos(result.piece_length, false)));
    }
    if requested_key(&keys, KEY_NUM_PIECES) {
        entry.put(KEY_NUM_PIECES, ValueBase::string(&util::uitos(result.num_pieces as i64, false)));
    }
    if requested_key(&keys, KEY_CONNECTIONS) {
        entry.put(KEY_CONNECTIONS, ValueBase::string("0"));
    }
    if requested_key(&keys, KEY_DIR) {
        entry.put(KEY_DIR, ValueBase::string(&result.dir));
    }
    if let Some(attrs) = &result.torrent_attrs {
        if requested_key(&keys, KEY_BITTORRENT) {
            let mut bt = ValueBase::dict();
            gather_bittorrent_metadata(&mut bt, attrs);
            entry.put(KEY_BITTORRENT, bt);
        }
    }
}

/// Fills `entry` with the active/reserved group progress fields requested by `keys`.
pub fn gather_progress_common(entry: &mut ValueBase, group: &RequestGroup, keys: Vec<String>) {
    if requested_key(&keys, KEY_GID) {
        entry.put(KEY_GID, ValueBase::string(&GroupId::to_hex(group.get_gid() as u64)));
    }
    if requested_key(&keys, KEY_TOTAL_LENGTH) {
        entry.put(KEY_TOTAL_LENGTH, ValueBase::string(&util::itos(group.get_total_length(), false)));
    }
    if requested_key(&keys, KEY_COMPLETED_LENGTH) {
        entry.put(KEY_COMPLETED_LENGTH, ValueBase::string(&util::itos(group.get_completed_length(), false)));
    }
    let stat = group.calculate_stat();
    if requested_key(&keys, KEY_DOWNLOAD_SPEED) {
        entry.put(KEY_DOWNLOAD_SPEED, ValueBase::string(&util::itos(stat.download_speed, false)));
    }
    if requested_key(&keys, KEY_UPLOAD_SPEED) {
        entry.put(KEY_UPLOAD_SPEED, ValueBase::string(&util::itos(stat.upload_speed, false)));
    }
    if requested_key(&keys, KEY_UPLOAD_LENGTH) {
        entry.put(KEY_UPLOAD_LENGTH, ValueBase::string(&util::itos(stat.all_time_upload_length, false)));
    }
    if requested_key(&keys, KEY_CONNECTIONS) {
        entry.put(KEY_CONNECTIONS, ValueBase::string(&util::itos(group.get_num_connection(), false)));
    }
    if let Some(context) = &group.download_context {
        let context = context.borrow();
        if requested_key(&keys, KEY_PIECE_LENGTH) {
            entry.put(KEY_PIECE_LENGTH, ValueBase::string(&util::itos(context.get_piece_length() as i64, false)));
        }
        if requested_key(&keys, KEY_NUM_PIECES) {
            entry.put(KEY_NUM_PIECES, ValueBase::string(&util::uitos(context.get_num_pieces() as i64, false)));
        }
    }
    let followed_by = group.followed_by();
    if requested_key(&keys, KEY_FOLLOWED_BY) && !followed_by.is_empty() {
        let mut list = ValueBase::list();
        for gid in followed_by {
            list.push(ValueBase::string(&GroupId::to_hex(gid as u64)));
        }
        entry.put(KEY_FOLLOWED_BY, list);
    }
    if requested_key(&keys, KEY_FOLLOWING) {
        if let Some(gid) = group.following() {
            entry.put(KEY_FOLLOWING, ValueBase::string(&GroupId::to_hex(gid as u64)));
        }
    }
    if requested_key(&keys, KEY_BELONGS_TO) && group.belongs_to() != 0 {
        entry.put(KEY_BELONGS_TO, ValueBase::string(&GroupId::to_hex(group.belongs_to() as u64)));
    }
    if requested_key(&keys, KEY_FILES) {
        let mut files = ValueBase::list();
        if let Some(context) = &group.download_context {
            let context = context.borrow();
            create_file_entries(&mut files, context.get_file_entries());
        }
        entry.put(KEY_FILES, files);
    }
    if requested_key(&keys, KEY_DIR) {
        entry.put(KEY_DIR, ValueBase::string(&group.get_option().get_str(KEY_DIR)));
    }
}

/// Fills `entry` with BitTorrent metadata, mirroring C++ `gatherBitTorrentMetadata`.
pub fn gather_bittorrent_metadata(entry: &mut ValueBase, attrs: &TorrentAttribute) {
    if !attrs.comment.is_empty() {
        entry.put(KEY_COMMENT, ValueBase::string(&attrs.comment));
    }
    if attrs.creation_date != 0 {
        entry.put(KEY_CREATION_DATE, ValueBase::integer(attrs.creation_date));
    }
    if attrs.mode != BT_FILE_MODE_NONE {
        entry.put(KEY_MODE, ValueBase::string(helper::get_mode_string(attrs.mode)));
    }
    let mut announce_list = ValueBase::list();
    for tier in &attrs.announce_list {
        let mut dest = ValueBase::list();
        for uri in tier {
            dest.push(ValueBase::string(uri));
        }
        announce_list.push(dest);
    }
    entry.put(KEY_ANNOUNCE_LIST, announce_list);
    if !attrs.metadata.is_empty() {
        let mut info = ValueBase::dict();
        info.put(KEY_NAME, ValueBase::string(&attrs.name));
        entry.put(KEY_INFO, info);
    }
}

fn gather_progress_bittorrent(
    entry: &mut ValueBase,
    engine: &DownloadEngine,
    group: &RequestGroup,
    keys: &[String],
) {
    let context = match &group.download_context {
        Some(context) => context.clone(),
        None => return,
    };
    let attrs = {
        let context = context.borrow();
        match context.get_torrent_attrs() {
            Some(attrs) => attrs.clone(),
            None => return,
        }
    };
    if requested_key(keys, KEY_INFO_HASH) {
        entry.put(KEY_INFO_HASH, ValueBase::string(&util::to_hex(&attrs.info_hash)));
    }
    if requested_key(keys, KEY_BITTORRENT) {
        let mut bt = ValueBase::dict();
        gather_bittorrent_metadata(&mut bt, &attrs);
        entry.put(KEY_BITTORRENT, bt);
    }
    if requested_key(keys, KEY_NUM_SEEDERS) {
        let _ = engine.bt_registry.borrow().get(group.get_gid() as u32);
        entry.put(KEY_NUM_SEEDERS, ValueBase::string("0"));
    }
    if requested_key(keys, KEY_SEEDER) {
        entry.put(
            KEY_SEEDER,
            ValueBase::string(if group.is_seeder() { "true" } else { "false" }),
        );
    }
}

fn gather_progress(
    entry: &mut ValueBase,
    engine: &DownloadEngine,
    group: &RequestGroup,
    keys: &[String],
) {
    gather_progress_common(entry, group, keys.to_vec());
    gather_progress_bittorrent(entry, engine, group, keys);
}

fn pagination_range(items_len: i64, offset: i64, num: i64) -> Option<(i64, i64)> {
    // C++ uses `int64_t` arithmetic. Widen to `i128` here so malformed
    // RPC values cannot panic the debug build; the returned range is still
    // clamped to the input collection length and therefore fits `i64`.
    let items_len = items_len as i128;
    let mut offset = offset as i128;
    let mut num = num as i128;
    if num <= 0 {
        return Some((items_len as i64, items_len as i64));
    }
    if offset < 0 {
        let temp_offset = offset + items_len;
        if temp_offset < 0 {
            return Some((items_len as i64, items_len as i64));
        }
        offset = temp_offset - (num - 1);
        if offset < 0 {
            offset = 0;
            num = temp_offset + 1;
        }
    } else if items_len <= offset {
        return Some((items_len as i64, items_len as i64));
    }
    let last = if items_len < offset + num { items_len } else { offset + num };
    Some((offset as i64, last as i64))
}

fn change_option(group: &Rc<RefCell<RequestGroup>>, option: &Options, engine: &DownloadEngine) {
    {
        let mut guard = group.borrow_mut();
        guard.option_mut().merge(option);
        if option.defined_local("split") {
            let split = guard.get_option().get_as_int("split");
            guard.set_num_concurrent_command(split);
        }
        if option.defined_local("max-connection-per-server") {
            let max = guard.get_option().get_as_int("max-connection-per-server");
            if let Some(context) = &guard.download_context {
                let mut context = context.borrow_mut();
                for file in context.get_file_entries_mut() {
                    file.set_max_connection_per_server(max);
                }
            }
        }
        if option.defined_local("dir") || option.defined_local("out") {
            if let Some(context) = &guard.download_context {
                let mut context = context.borrow_mut();
                if let Some(file) = context.get_first_file_entry_mut() {
                    if !guard.get_option().blank("out") {
                        let path = util::apply_dir(
                            &guard.get_option().get_str("dir"),
                            &guard.get_option().get_str("out"),
                        );
                        file.set_path(&path);
                        file.set_suffix_path(String::new());
                    } else if file.get_suffix_path().is_empty() {
                        file.set_path("");
                    } else {
                        let path = util::apply_dir(
                            &guard.get_option().get_str("dir"),
                            &file.get_suffix_path(),
                        );
                        file.set_path(&path);
                    }
                }
            }
        }
        if option.defined_local("max-download-limit") {
            let limit = guard.get_option().get_as_llint("max-download-limit");
            guard.set_max_download_speed_limit(limit);
        }
        if option.defined_local("max-upload-limit") {
            let limit = guard.get_option().get_as_llint("max-upload-limit");
            guard.set_max_upload_speed_limit(limit);
        }
    }

    let gid = group.borrow().get_gid() as u32;
    if option.defined_local("bt-max-peers") {
        let max_peers = group.borrow().get_option().get_as_llint("bt-max-peers") as i32;
        if let Some(runtime) = engine.bt_runtimes.borrow_mut().get_mut(&gid) {
            runtime.set_max_peers(max_peers);
        }
    }
}

fn change_global_option(option: &Options, engine: &DownloadEngine) {
    engine.option.borrow_mut().merge(option);
    if option.defined_local("max-overall-download-limit") {
        let limit = option.get_as_llint("max-overall-download-limit");
        engine.request_group_man.borrow_mut().set_max_overall_download_speed_limit(limit);
    }
    if option.defined_local("max-overall-upload-limit") {
        let limit = option.get_as_llint("max-overall-upload-limit");
        engine.request_group_man.borrow_mut().set_max_overall_upload_speed_limit(limit);
    }
    if option.defined_local("max-concurrent-downloads") {
        let max = option.get_as_llint("max-concurrent-downloads");
        engine.request_group_man.borrow_mut().set_max_concurrent_downloads(max);
        engine.request_group_man.borrow_mut().request_queue_check();
    }
    if option.defined_local("max-download-result") {
        let max = option.get_as_llint("max-download-result").max(0) as usize;
        engine.request_group_man.borrow_mut().set_max_download_result(max);
    }
}

fn extract_torrent_bytes(req: &RpcRequest, index: usize) -> Result<Vec<u8>, String> {
    let value = req.params.get_index(index).ok_or_else(|| missing_param(index))?;
    let bytes = value.as_bytes().ok_or_else(|| wrong_param_type(index))?;
    if req.json_rpc {
        let text = std::str::from_utf8(bytes).map_err(|_| wrong_param_type(index))?;
        base64::decode(text).ok_or_else(|| "Base64 decoding failed".to_string())
    } else {
        Ok(bytes.to_vec())
    }
}

/// C++ `SystemMulticallRpcMethod::execute`: outer authorization is replaced by
/// per-call authorization, while the outer response remains a successful list.
fn execute_system_multicall(req: RpcRequest, engine: &DownloadEngine) -> RpcResponse {
    let id = req.id.clone().unwrap_or(ValueBase::Null);
    let mut authorized = Authorization::Authorized;
    let specs = match required_list(&req, 0) {
        Ok(specs) => specs,
        Err(message) => {
            return RpcResponse::new(
                1,
                authorized,
                create_error_response(&req, &message),
                id,
            )
        }
    };
    let mut result = ValueBase::list();
    for spec in specs {
        let dict = match spec.as_dict() {
            Some(dict) => dict,
            None => {
                result.push(create_error_response(
                    &req,
                    "system.multicall expected struct.",
                ));
                continue;
            }
        };
        let method_name = match dict.get(KEY_METHOD_NAME).and_then(|value| value.as_str()) {
            Some(name) => name.to_string(),
            None => {
                result.push(create_error_response(&req, "Missing methodName."));
                continue;
            }
        };
        if method_name == "system.multicall" {
            result.push(create_error_response(
                &req,
                "Recursive system.multicall forbidden.",
            ));
            continue;
        }
        let params = dict
            .get(KEY_PARAMS)
            .and_then(|value| value.as_list())
            .map(|items| ValueBase::List(items.to_vec()))
            .unwrap_or_else(ValueBase::list);
        let mut nested = RpcRequest::new(method_name, params);
        nested.json_rpc = req.json_rpc;
        let response = get_method(&nested.method_name).execute(nested, engine);
        if not_authorized(&response) {
            authorized = Authorization::NotAuthorized;
        }
        if response.code == 0 {
            let mut wrapper = ValueBase::list();
            wrapper.push(response.param);
            result.push(wrapper);
        } else {
            result.push(response.param);
        }
    }
    RpcResponse::new(0, authorized, result, id)
}

mod rpc_method_seal {
    use super::{DownloadEngine, RpcRequest, ValueBase};

    /// Keeps the authorization-bypassing `process` hook crate-private while
    /// preserving the public, dispatch-only `RpcMethod` API used by callers.
    pub trait Sealed {
        fn method_name(&self) -> &'static str;
        fn process(&self, req: &RpcRequest, engine: &DownloadEngine)
            -> Result<ValueBase, String>;
    }
}

/// The RPC method interface (C++ `rpc::RpcMethod`).
pub trait RpcMethod: rpc_method_seal::Sealed {
    /// Authorizes the request, dispatches it, and converts errors to faults.
    fn execute(&self, mut req: RpcRequest, engine: &DownloadEngine) -> RpcResponse {
        match self.method_name() {
            "system.multicall" => return execute_system_multicall(req, engine),
            "system.listMethods" | "system.listNotifications" => {
                let id = req.id.clone().unwrap_or(ValueBase::Null);
                return match self.process(&req, engine) {
                    Ok(param) => RpcResponse::new(0, Authorization::Authorized, param, id),
                    Err(message) => RpcResponse::new(
                        1,
                        Authorization::Authorized,
                        create_error_response(&req, &message),
                        id,
                    ),
                };
            }
            _ => {}
        }

        let token = req
            .params
            .as_list()
            .and_then(|list| list.first())
            .and_then(|first| first.as_str())
            .and_then(|first| first.strip_prefix("token:"))
            .map(|token| token.to_string());
        let authorized = match token {
            Some(token) => {
                if let Some(list) = req.params.as_list_mut() {
                    list.remove(0);
                }
                engine.validate_token(&token)
            }
            None => engine.validate_token(""),
        };
        if !authorized {
            let id = req.id.clone().unwrap_or(ValueBase::Null);
            return RpcResponse::new(
                1,
                Authorization::NotAuthorized,
                create_error_response(&req, "Unauthorized"),
                id,
            );
        }

        let id = req.id.clone().unwrap_or(ValueBase::Null);
        match self.process(&req, engine) {
            Ok(param) => RpcResponse::new(0, Authorization::Authorized, param, id),
            Err(message) => RpcResponse::new(
                1,
                Authorization::Authorized,
                create_error_response(&req, &message),
                id,
            ),
        }
    }
}

/// Concrete dispatcher for every registered RPC method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpcMethodImpl {
    AddUri,
    AddTorrent,
    GetPeers,
    AddMetalink,
    Remove,
    Pause,
    ForcePause,
    PauseAll,
    ForcePauseAll,
    Unpause,
    UnpauseAll,
    ForceRemove,
    ChangePosition,
    TellStatus,
    GetUris,
    GetFiles,
    GetServers,
    TellActive,
    TellWaiting,
    TellStopped,
    GetOption,
    ChangeUri,
    ChangeOption,
    GetGlobalOption,
    ChangeGlobalOption,
    PurgeDownloadResult,
    RemoveDownloadResult,
    GetVersion,
    GetSessionInfo,
    Shutdown,
    ForceShutdown,
    GetGlobalStat,
    SaveSession,
    SystemMulticall,
    SystemListMethods,
    SystemListNotifications,
    NoSuchMethod,
}

impl rpc_method_seal::Sealed for RpcMethodImpl {
    fn method_name(&self) -> &'static str {
        match self {
            Self::AddUri => "aria2.addUri",
            Self::AddTorrent => "aria2.addTorrent",
            Self::GetPeers => "aria2.getPeers",
            Self::AddMetalink => "aria2.addMetalink",
            Self::Remove => "aria2.remove",
            Self::Pause => "aria2.pause",
            Self::ForcePause => "aria2.forcePause",
            Self::PauseAll => "aria2.pauseAll",
            Self::ForcePauseAll => "aria2.forcePauseAll",
            Self::Unpause => "aria2.unpause",
            Self::UnpauseAll => "aria2.unpauseAll",
            Self::ForceRemove => "aria2.forceRemove",
            Self::ChangePosition => "aria2.changePosition",
            Self::TellStatus => "aria2.tellStatus",
            Self::GetUris => "aria2.getUris",
            Self::GetFiles => "aria2.getFiles",
            Self::GetServers => "aria2.getServers",
            Self::TellActive => "aria2.tellActive",
            Self::TellWaiting => "aria2.tellWaiting",
            Self::TellStopped => "aria2.tellStopped",
            Self::GetOption => "aria2.getOption",
            Self::ChangeUri => "aria2.changeUri",
            Self::ChangeOption => "aria2.changeOption",
            Self::GetGlobalOption => "aria2.getGlobalOption",
            Self::ChangeGlobalOption => "aria2.changeGlobalOption",
            Self::PurgeDownloadResult => "aria2.purgeDownloadResult",
            Self::RemoveDownloadResult => "aria2.removeDownloadResult",
            Self::GetVersion => "aria2.getVersion",
            Self::GetSessionInfo => "aria2.getSessionInfo",
            Self::Shutdown => "aria2.shutdown",
            Self::ForceShutdown => "aria2.forceShutdown",
            Self::GetGlobalStat => "aria2.getGlobalStat",
            Self::SaveSession => "aria2.saveSession",
            Self::SystemMulticall => "system.multicall",
            Self::SystemListMethods => "system.listMethods",
            Self::SystemListNotifications => "system.listNotifications",
            Self::NoSuchMethod => "",
        }
    }

    fn process(&self, req: &RpcRequest, engine: &DownloadEngine) -> Result<ValueBase, String> {
        match self {
            Self::AddUri => {
                let uris = strings_from_list(required_list(req, 0)?);
                if uris.is_empty() {
                    return Err("URI is not provided.".to_string());
                }
                let options = optional_dict(req, 1)?;
                let (pos_given, pos) = check_position(req, 2)?;
                let mut request_option = engine.option.borrow().clone();
                gather_request_option(&mut request_option, options)?;
                let mut groups = Vec::new();
                download_helper::create_request_group_for_uri(
                    &mut groups,
                    &request_option,
                    &uris,
                    true,
                    true,
                    true,
                )
                .map_err(|message| message)?;
                if groups.is_empty() {
                    return Err("No URI to download.".to_string());
                }
                add_request_group(groups.remove(0), engine, pos_given, pos)
            }
            Self::AddTorrent => {
                let torrent = extract_torrent_bytes(req, 0)?;
                let uris = optional_list(req, 1)?.map(strings_from_list).unwrap_or_default();
                let options = optional_dict(req, 2)?;
                let (pos_given, pos) = check_position(req, 3)?;
                let mut request_option = engine.option.borrow().clone();
                gather_request_option(&mut request_option, options)?;
                let mut meta_info_uri = String::new();
                if request_option.get_as_bool("rpc-save-upload-metadata") {
                    meta_info_uri = util::apply_dir(
                        &request_option.get_str("dir"),
                        &format!("{}.torrent", hex_sha1(&torrent)),
                    );
                    if save_metadata(&meta_info_uri, &torrent) {
                        request_option.put("torrent-file", &meta_info_uri);
                    } else {
                        meta_info_uri.clear();
                    }
                }
                let mut groups = Vec::new();
                download_helper::create_request_group_for_bit_torrent(
                    &mut groups,
                    &request_option,
                    &uris,
                    &meta_info_uri,
                    &torrent,
                    true,
                )?;
                if groups.is_empty() {
                    return Err("No Torrent to download.".to_string());
                }
                add_request_group(groups.remove(0), engine, pos_given, pos)
            }
            Self::AddMetalink => {
                let metalink = extract_torrent_bytes(req, 0)?;
                let options = optional_dict(req, 1)?;
                let (pos_given, pos) = check_position(req, 2)?;
                let mut request_option = engine.option.borrow().clone();
                gather_request_option(&mut request_option, options)?;
                let mut groups = Vec::new();
                if request_option.get_as_bool("rpc-save-upload-metadata") {
                    let filename = util::apply_dir(
                        &request_option.get_str("dir"),
                        &format!("{}.meta4", hex_sha1(&metalink)),
                    );
                    if save_metadata(&filename, &metalink) {
                        request_option.put("metalink-file", &filename);
                        download_helper::create_request_group_for_metalink(
                            &mut groups,
                            &request_option,
                            &[],
                        )
                        .map_err(|error| error.to_string())?;
                    } else {
                        download_helper::create_request_group_for_metalink(
                            &mut groups,
                            &request_option,
                            &metalink,
                        )
                        .map_err(|error| error.to_string())?;
                    }
                } else {
                    download_helper::create_request_group_for_metalink(
                        &mut groups,
                        &request_option,
                        &metalink,
                    )
                    .map_err(|error| error.to_string())?;
                }
                let gids: Vec<u64> = groups.iter().map(|group| group.get_gid() as u64).collect();
                let groups: Vec<Rc<RefCell<RequestGroup>>> = groups
                    .into_iter()
                    .map(|group| Rc::new(RefCell::new(group)))
                    .collect();
                {
                    let mut manager = engine.request_group_man.borrow_mut();
                    if pos_given {
                        manager.insert_reserved_group(pos as usize, groups);
                    } else {
                        manager.add_reserved_groups(groups);
                    }
                    manager.request_queue_check();
                }
                let mut result = ValueBase::list();
                for gid in gids {
                    result.push(create_gid_response(gid));
                }
                Ok(result)
            }
            Self::Remove | Self::ForceRemove => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let found = engine.request_group_man.borrow().find_group(gid);
                let (group, reserved) = found.ok_or_else(|| {
                    format!("Active Download not found for GID#{}", GroupId::to_hex(gid))
                })?;
                if reserved {
                    engine.request_group_man.borrow_mut().remove_reserved_group(gid);
                } else {
                    let mut guard = group.borrow_mut();
                    if *self == Self::ForceRemove {
                        guard.set_force_halt_requested(true, HaltReason::UserRequest);
                    } else {
                        guard.set_halt_requested(true, HaltReason::UserRequest);
                    }
                }
                Ok(create_gid_response(gid))
            }
            Self::Pause | Self::ForcePause => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let found = engine.request_group_man.borrow().find_group(gid);
                let (group, reserved) = found.ok_or_else(|| {
                    format!("GID#{} cannot be paused now", GroupId::to_hex(gid))
                })?;
                if pause_request_group(&group, reserved, *self == Self::ForcePause) {
                    Ok(create_gid_response(gid))
                } else {
                    Err(format!("GID#{} cannot be paused now", GroupId::to_hex(gid)))
                }
            }
            Self::PauseAll | Self::ForcePauseAll => Ok(pause_all(engine, *self == Self::ForcePauseAll)),
            Self::Unpause => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let found = engine.request_group_man.borrow().find_group(gid);
                match found {
                    Some((group, true)) if group.borrow().is_pause_requested() => {
                        group.borrow_mut().set_pause_requested(false);
                        engine.request_group_man.borrow_mut().request_queue_check();
                        Ok(create_gid_response(gid))
                    }
                    _ => Err(format!("GID#{} cannot be unpaused now", GroupId::to_hex(gid))),
                }
            }
            Self::UnpauseAll => {
                let groups: Vec<Rc<RefCell<RequestGroup>>> = engine
                    .request_group_man
                    .borrow()
                    .get_reserved_groups()
                    .to_vec();
                for group in groups {
                    group.borrow_mut().set_pause_requested(false);
                }
                engine.request_group_man.borrow_mut().request_queue_check();
                Ok(create_ok_response())
            }
            Self::ChangePosition => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let pos = required_integer(req, 1)?;
                let how = required_string(req, 2)?;
                let mode = match how.as_str() {
                    "POS_SET" => OffsetMode::Set,
                    "POS_CUR" => OffsetMode::Cur,
                    "POS_END" => OffsetMode::End,
                    _ => return Err("Illegal argument.".to_string()),
                };
                let reserved_exists = engine
                    .request_group_man
                    .borrow()
                    .get_reserved_groups()
                    .iter()
                    .any(|group| group.borrow().get_gid() == gid as i64);
                if !reserved_exists {
                    return Err(format!("GID#{} not found in the waiting queue.", gid));
                }
                let destination = engine
                    .request_group_man
                    .borrow_mut()
                    .change_reserved_group_position(gid as i64, pos, mode);
                Ok(ValueBase::integer(destination as i64))
            }
            Self::TellStatus => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let keys = optional_list(req, 1)?.map(strings_from_list).unwrap_or_default();
                let mut entry = ValueBase::dict();
                if let Some((group, reserved)) = engine.request_group_man.borrow().find_group(gid) {
                    if requested_key(&keys, KEY_STATUS) {
                        if reserved {
                            let status = if group.borrow().is_pause_requested() {
                                VLB_PAUSED
                            } else {
                                VLB_WAITING
                            };
                            entry.put(KEY_STATUS, ValueBase::string(status));
                        } else {
                            entry.put(KEY_STATUS, ValueBase::string(VLB_ACTIVE));
                        }
                    }
                    gather_progress(&mut entry, engine, &group.borrow(), &keys);
                    Ok(entry)
                } else {
                    let result = engine
                        .request_group_man
                        .borrow()
                        .find_download_result(gid)
                        .ok_or_else(|| format!("No such download for GID#{}", GroupId::to_hex(gid)))?;
                    gather_stopped_download(&mut entry, &result, keys);
                    Ok(entry)
                }
            }
            Self::GetUris => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let (group, _) = engine
                    .request_group_man
                    .borrow()
                    .find_group(gid)
                    .ok_or_else(|| format!("No URI data is available for GID#{}", GroupId::to_hex(gid)))?;
                let mut result = ValueBase::list();
                let group = group.borrow();
                if let Some(context) = &group.download_context {
                    let context = context.borrow();
                    if let Some(file) = context.get_first_file_entry() {
                        create_uri_entries(&mut result, file);
                    }
                }
                Ok(result)
            }
            Self::GetFiles => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let mut result = ValueBase::list();
                if let Some((group, _)) = engine.request_group_man.borrow().find_group(gid) {
                    let group = group.borrow();
                    if let Some(context) = &group.download_context {
                        let context = context.borrow();
                        create_file_entries(&mut result, context.get_file_entries());
                    }
                } else {
                    let download = engine
                        .request_group_man
                        .borrow()
                        .find_download_result(gid)
                        .ok_or_else(|| format!("No file data is available for GID#{}", GroupId::to_hex(gid)))?;
                    create_file_entries(&mut result, &download.file_entries);
                }
                Ok(result)
            }
            Self::GetServers => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let (group, reserved) = engine
                    .request_group_man
                    .borrow()
                    .find_group(gid)
                    .ok_or_else(|| format!("No active download for GID#{}", GroupId::to_hex(gid)))?;
                if reserved {
                    return Err(format!("No active download for GID#{}", GroupId::to_hex(gid)));
                }
                let mut result = ValueBase::list();
                let group = group.borrow();
                if let Some(context) = &group.download_context {
                    let context = context.borrow();
                    for (index, file) in context.get_file_entries().iter().enumerate() {
                        let mut entry = ValueBase::dict();
                        entry.put(KEY_INDEX, ValueBase::string(&util::uitos((index + 1) as i64, false)));
                        entry.put(KEY_SERVERS, ValueBase::list());
                        let _ = file;
                        result.push(entry);
                    }
                }
                Ok(result)
            }
            Self::GetPeers => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                if engine.request_group_man.borrow().find_group(gid).is_none() {
                    return Err(format!("No peer data is available for GID#{}", GroupId::to_hex(gid)));
                }
                Ok(ValueBase::list())
            }
            Self::TellActive => {
                let keys = optional_list(req, 0)?.map(strings_from_list).unwrap_or_default();
                let groups: Vec<Rc<RefCell<RequestGroup>>> = engine
                    .request_group_man
                    .borrow()
                    .get_request_groups()
                    .to_vec();
                let mut result = ValueBase::list();
                for group in groups {
                    let mut entry = ValueBase::dict();
                    if requested_key(&keys, KEY_STATUS) {
                        entry.put(KEY_STATUS, ValueBase::string(VLB_ACTIVE));
                    }
                    gather_progress(&mut entry, engine, &group.borrow(), &keys);
                    result.push(entry);
                }
                Ok(result)
            }
            Self::TellWaiting => {
                let offset = required_integer(req, 0)?;
                let num = required_integer_ge(req, 1, 0)?;
                let keys = optional_list(req, 2)?.map(strings_from_list).unwrap_or_default();
                let groups: Vec<Rc<RefCell<RequestGroup>>> = engine
                    .request_group_man
                    .borrow()
                    .get_reserved_groups()
                    .to_vec();
                let (first, last) = pagination_range(groups.len() as i64, offset, num)
                    .unwrap_or((groups.len() as i64, groups.len() as i64));
                let mut result = ValueBase::list();
                for group in groups.iter().skip(first as usize).take((last - first) as usize) {
                    let mut entry = ValueBase::dict();
                    if requested_key(&keys, KEY_STATUS) {
                        let status = if group.borrow().is_pause_requested() {
                            VLB_PAUSED
                        } else {
                            VLB_WAITING
                        };
                        entry.put(KEY_STATUS, ValueBase::string(status));
                    }
                    gather_progress(&mut entry, engine, &group.borrow(), &keys);
                    result.push(entry);
                }
                if offset < 0 {
                    if let Some(items) = result.as_list_mut() {
                        items.reverse();
                    }
                }
                Ok(result)
            }
            Self::TellStopped => {
                let offset = required_integer(req, 0)?;
                let num = required_integer_ge(req, 1, 0)?;
                let keys = optional_list(req, 2)?.map(strings_from_list).unwrap_or_default();
                let results: Vec<DownloadResult> = engine
                    .request_group_man
                    .borrow()
                    .get_download_results()
                    .to_vec();
                let (first, last) = pagination_range(results.len() as i64, offset, num)
                    .unwrap_or((results.len() as i64, results.len() as i64));
                let mut result = ValueBase::list();
                for download in results.iter().skip(first as usize).take((last - first) as usize) {
                    let mut entry = ValueBase::dict();
                    gather_stopped_download(&mut entry, download, keys.clone());
                    result.push(entry);
                }
                if offset < 0 {
                    if let Some(items) = result.as_list_mut() {
                        items.reverse();
                    }
                }
                Ok(result)
            }
            Self::GetOption => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let parser = option_parser();
                let mut result = ValueBase::dict();
                if let Some((group, _)) = engine.request_group_man.borrow().find_group(gid) {
                    let option = group.borrow().get_option().clone();
                    push_request_option(&mut result, &option, &parser);
                } else {
                    let download = engine
                        .request_group_man
                        .borrow()
                        .find_download_result(gid)
                        .ok_or_else(|| format!("Cannot get option for GID#{}", GroupId::to_hex(gid)))?;
                    push_request_option(&mut result, &download.option, &parser);
                }
                Ok(result)
            }
            Self::ChangeUri => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let index = required_integer_ge(req, 1, 1)? - 1;
                let del_uris = strings_from_list(required_list(req, 2)?);
                let add_uris = strings_from_list(required_list(req, 3)?);
                let (pos_given, pos) = check_position(req, 4)?;
                let (group, _) = engine
                    .request_group_man
                    .borrow()
                    .find_group(gid)
                    .ok_or_else(|| format!("Cannot remove URIs from GID#{}", GroupId::to_hex(gid)))?;
                let context = {
                    let group = group.borrow();
                    group.download_context.clone().ok_or_else(|| "fileIndex is out of range".to_string())?
                };
                let mut delete_count = 0i64;
                let mut add_count = 0i64;
                let mut position = pos as usize;
                {
                    let mut context = context.borrow_mut();
                    let files = context.get_file_entries_mut();
                    let Some(file) = files.get_mut(index as usize) else {
                        return Err("fileIndex is out of range".to_string());
                    };
                    for uri in &del_uris {
                        if file.remove_uri(uri) {
                            delete_count += 1;
                        }
                    }
                    if pos_given {
                        for uri in &add_uris {
                            if file.insert_uri(uri, position) {
                                add_count += 1;
                                position += 1;
                            }
                        }
                    } else {
                        for uri in &add_uris {
                            if file.add_uri(uri) {
                                add_count += 1;
                            }
                        }
                    }
                }
                let mut result = ValueBase::list();
                result.push(ValueBase::integer(delete_count));
                result.push(ValueBase::integer(add_count));
                Ok(result)
            }
            Self::ChangeOption => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                let options = required_dict(req, 1)?;
                let found = engine.request_group_man.borrow().find_group(gid);
                let (group, reserved) = found.ok_or_else(|| {
                    format!("Cannot change option for GID#{}", GroupId::to_hex(gid))
                })?;
                let mut option = Options::new();
                if reserved {
                    gather_changeable_option_for_reserved(&mut option, Some(options))?;
                } else {
                    let mut pending = Options::new();
                    gather_changeable_option(&mut option, &mut pending, Some(options))?;
                    if !pending.empty_local() {
                        group.borrow().set_pending_option(pending);
                        if pause_request_group(&group, false, false) {
                            group.borrow_mut().set_restart_requested(true);
                        }
                    }
                }
                change_option(&group, &option, engine);
                Ok(create_ok_response())
            }
            Self::GetGlobalOption => {
                let parser = option_parser();
                let engine_option = engine.option.borrow();
                let mut result = ValueBase::dict();
                for handler in parser.find_all() {
                    let name = handler.get_name();
                    if name == "rpc-secret" || !engine_option.defined(name) {
                        continue;
                    }
                    result.put(name, ValueBase::string(&engine_option.get_str(name)));
                }
                Ok(result)
            }
            Self::ChangeGlobalOption => {
                let options = required_dict(req, 0)?;
                let mut option = Options::new();
                gather_changeable_global_option(&mut option, Some(options))?;
                change_global_option(&option, engine);
                Ok(create_ok_response())
            }
            Self::PurgeDownloadResult => {
                engine.request_group_man.borrow_mut().purge_download_result();
                Ok(create_ok_response())
            }
            Self::RemoveDownloadResult => {
                let text = required_string(req, 0)?;
                let gid = str2gid(&text)?;
                if engine.request_group_man.borrow_mut().remove_download_result(gid) {
                    Ok(create_ok_response())
                } else {
                    Err(format!(
                        "Could not remove download result of GID#{}",
                        GroupId::to_hex(gid)
                    ))
                }
            }
            Self::GetVersion => {
                let mut result = ValueBase::dict();
                result.put(KEY_VERSION, ValueBase::string(PACKAGE_VERSION));
                let mut features = ValueBase::list();
                for feature in [
                    Feature::AsyncDns,
                    Feature::Bittorrent,
                    Feature::Firefox3Cookie,
                    Feature::GZip,
                    Feature::Https,
                    Feature::MessageDigest,
                    Feature::Metalink,
                    Feature::XmlRpc,
                    Feature::Sftp,
                ] {
                    if let Some(name) = str_supported_feature(feature) {
                        features.push(ValueBase::string(name));
                    }
                }
                result.put(KEY_ENABLED_FEATURES, features);
                Ok(result)
            }
            Self::GetSessionInfo => {
                let mut result = ValueBase::dict();
                result.put(KEY_SESSION_ID, ValueBase::string(&util::to_hex(&engine.session_id)));
                Ok(result)
            }
            Self::Shutdown => {
                engine.request_shutdown();
                Ok(create_ok_response())
            }
            Self::ForceShutdown => {
                engine.request_force_shutdown();
                Ok(create_ok_response())
            }
            Self::GetGlobalStat => {
                let stat = engine.request_group_man.borrow().calculate_stat();
                let manager = engine.request_group_man.borrow();
                let mut result = ValueBase::dict();
                result.put(KEY_DOWNLOAD_SPEED, ValueBase::string(&util::itos(stat.download_speed, false)));
                result.put(KEY_UPLOAD_SPEED, ValueBase::string(&util::itos(stat.upload_speed, false)));
                result.put(KEY_NUM_WAITING, ValueBase::string(&util::uitos(manager.get_reserved_groups().len() as i64, false)));
                result.put(KEY_NUM_STOPPED, ValueBase::string(&util::uitos(manager.get_download_results().len() as i64, false)));
                result.put(KEY_NUM_STOPPED_TOTAL, ValueBase::string(&util::uitos(manager.get_num_stopped_total() as i64, false)));
                result.put(KEY_NUM_ACTIVE, ValueBase::string(&util::uitos(manager.get_request_groups().len() as i64, false)));
                Ok(result)
            }
            Self::SaveSession => {
                let filename = engine.option.borrow().get_str("save-session");
                if filename.is_empty() {
                    return Err("Filename is not given.".to_string());
                }
                let manager = engine.request_group_man.borrow();
                if SessionSerializer::new(&manager).save(&filename) {
                    Ok(create_ok_response())
                } else {
                    Err(format!("Failed to serialize session to '{}'.", filename))
                }
            }
            Self::SystemMulticall => {
                // C++ keeps this method's execution logic in `execute`, because
                // multicall must bypass outer authorization and aggregate nested
                // authorization. Keeping a second implementation here would risk
                // silent drift, so make accidental direct dispatch impossible.
                unreachable!("system.multicall is handled by RpcMethod::execute")
            }
            Self::SystemListMethods => {
                let mut result = ValueBase::list();
                for name in all_method_names() {
                    result.push(ValueBase::string(name));
                }
                Ok(result)
            }
            Self::SystemListNotifications => {
                let mut result = ValueBase::list();
                for name in all_notifications_names() {
                    result.push(ValueBase::string(name));
                }
                Ok(result)
            }
            Self::NoSuchMethod => Err(format!("No such method: {}", req.method_name)),
        }
    }
}

impl RpcMethod for RpcMethodImpl {}

fn push_request_option(result: &mut ValueBase, option: &Options, parser: &OptionParser) {
    for handler in parser.find_all() {
        if !handler.get_initial_option() {
            continue;
        }
        let name = handler.get_name();
        if option.defined(name) {
            result.put(name, ValueBase::string(&option.get_str(name)));
        }
    }
}

/// Returns all registered RPC method names in C++ factory order.
pub fn all_method_names() -> Vec<&'static str> {
    vec![
        "aria2.addUri",
        "aria2.addTorrent",
        "aria2.getPeers",
        "aria2.addMetalink",
        "aria2.remove",
        "aria2.pause",
        "aria2.forcePause",
        "aria2.pauseAll",
        "aria2.forcePauseAll",
        "aria2.unpause",
        "aria2.unpauseAll",
        "aria2.forceRemove",
        "aria2.changePosition",
        "aria2.tellStatus",
        "aria2.getUris",
        "aria2.getFiles",
        "aria2.getServers",
        "aria2.tellActive",
        "aria2.tellWaiting",
        "aria2.tellStopped",
        "aria2.getOption",
        "aria2.changeUri",
        "aria2.changeOption",
        "aria2.getGlobalOption",
        "aria2.changeGlobalOption",
        "aria2.purgeDownloadResult",
        "aria2.removeDownloadResult",
        "aria2.getVersion",
        "aria2.getSessionInfo",
        "aria2.shutdown",
        "aria2.forceShutdown",
        "aria2.getGlobalStat",
        "aria2.saveSession",
        "system.multicall",
        "system.listMethods",
        "system.listNotifications",
    ]
}

/// Returns all RPC notification names in C++ factory order.
pub fn all_notifications_names() -> Vec<&'static str> {
    vec![
        "aria2.onDownloadStart",
        "aria2.onDownloadPause",
        "aria2.onDownloadStop",
        "aria2.onDownloadComplete",
        "aria2.onDownloadError",
        "aria2.onBtDownloadComplete",
    ]
}

/// Returns the implementation for `name`; unknown names become `NoSuchMethod`.
pub fn get_method(name: &str) -> RpcMethodImpl {
    match name {
        "aria2.addUri" => RpcMethodImpl::AddUri,
        "aria2.addTorrent" => RpcMethodImpl::AddTorrent,
        "aria2.getPeers" => RpcMethodImpl::GetPeers,
        "aria2.addMetalink" => RpcMethodImpl::AddMetalink,
        "aria2.remove" => RpcMethodImpl::Remove,
        "aria2.pause" => RpcMethodImpl::Pause,
        "aria2.forcePause" => RpcMethodImpl::ForcePause,
        "aria2.pauseAll" => RpcMethodImpl::PauseAll,
        "aria2.forcePauseAll" => RpcMethodImpl::ForcePauseAll,
        "aria2.unpause" => RpcMethodImpl::Unpause,
        "aria2.unpauseAll" => RpcMethodImpl::UnpauseAll,
        "aria2.forceRemove" => RpcMethodImpl::ForceRemove,
        "aria2.changePosition" => RpcMethodImpl::ChangePosition,
        "aria2.tellStatus" => RpcMethodImpl::TellStatus,
        "aria2.getUris" => RpcMethodImpl::GetUris,
        "aria2.getFiles" => RpcMethodImpl::GetFiles,
        "aria2.getServers" => RpcMethodImpl::GetServers,
        "aria2.tellActive" => RpcMethodImpl::TellActive,
        "aria2.tellWaiting" => RpcMethodImpl::TellWaiting,
        "aria2.tellStopped" => RpcMethodImpl::TellStopped,
        "aria2.getOption" => RpcMethodImpl::GetOption,
        "aria2.changeUri" => RpcMethodImpl::ChangeUri,
        "aria2.changeOption" => RpcMethodImpl::ChangeOption,
        "aria2.getGlobalOption" => RpcMethodImpl::GetGlobalOption,
        "aria2.changeGlobalOption" => RpcMethodImpl::ChangeGlobalOption,
        "aria2.purgeDownloadResult" => RpcMethodImpl::PurgeDownloadResult,
        "aria2.removeDownloadResult" => RpcMethodImpl::RemoveDownloadResult,
        "aria2.getVersion" => RpcMethodImpl::GetVersion,
        "aria2.getSessionInfo" => RpcMethodImpl::GetSessionInfo,
        "aria2.shutdown" => RpcMethodImpl::Shutdown,
        "aria2.forceShutdown" => RpcMethodImpl::ForceShutdown,
        "aria2.getGlobalStat" => RpcMethodImpl::GetGlobalStat,
        "aria2.saveSession" => RpcMethodImpl::SaveSession,
        "system.multicall" => RpcMethodImpl::SystemMulticall,
        "system.listMethods" => RpcMethodImpl::SystemListMethods,
        "system.listNotifications" => RpcMethodImpl::SystemListNotifications,
        _ => RpcMethodImpl::NoSuchMethod,
    }
}
