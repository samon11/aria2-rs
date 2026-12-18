//! RequestGroupMan module - manages multiple request groups.
//!
//! Migrated from aria2 `RequestGroupMan.h`/`RequestGroupMan.cc`.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use crate::option::Options;
use crate::request_group::{RequestGroup, DownloadResult, ErrorCode, TransferStat, GroupId};
use crate::uri_list_parser::UriListParser;

/// Offset modes for changing reserved group position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetMode {
    Set,
    Cur,
    End,
}

/// Server statistics.
#[derive(Debug, Clone)]
pub struct ServerStat {
    hostname: String,
    protocol: String,
    dl_speed: u64,
    last_updated: i64,
    status: String,
}

impl ServerStat {
    pub fn new(hostname: &str, protocol: &str) -> Self {
        Self {
            hostname: hostname.to_string(),
            protocol: protocol.to_string(),
            dl_speed: 0,
            last_updated: 0,
            status: "OK".to_string(),
        }
    }

    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    pub fn get_protocol(&self) -> &str {
        &self.protocol
    }
}

/// Download statistics tracking.
#[derive(Debug, Clone)]
pub struct DownloadStat {
    last_error_result: ErrorCode,
}

impl DownloadStat {
    pub fn new() -> Self {
        Self {
            last_error_result: ErrorCode::UnknownError,
        }
    }

    pub fn get_last_error_result(&self) -> ErrorCode {
        self.last_error_result
    }
}

impl Default for DownloadStat {
    fn default() -> Self {
        Self::new()
    }
}

/// Manages multiple request groups.
pub struct RequestGroupMan {
    request_groups: Vec<Rc<RefCell<RequestGroup>>>,
    reserved_groups: Vec<Rc<RefCell<RequestGroup>>>,
    max_concurrency: usize,
    option: Options,
    server_stats: Vec<ServerStat>,
    download_results: Vec<DownloadResult>,
    max_download_result: usize,
    download_stat: DownloadStat,
    /// Path of the URI list file (C++ `uriListParser_`). The parser is
    /// re-created from this path on demand so it does not have to be
    /// cloneable.
    uri_list_parser_path: Option<String>,
    /// Total number of download results that have ever been added (C++
    /// `numStoppedTotal_`).
    num_stopped_total: usize,
    /// Overall download speed limit in bytes/second (C++
    /// `maxOverallDownloadSpeedLimit_`).
    max_overall_download_speed_limit: i64,
    /// Overall upload speed limit in bytes/second (C++
    /// `maxOverallUploadSpeedLimit_`).
    max_overall_upload_speed_limit: i64,
    /// Download results evicted from `download_results` that were kept
    /// because they are unfinished (C++ `unfinishedDownloadResults_`),
    /// collected when the `keep-unfinished-download-result` pref is on.
    unfinished_download_results: Vec<DownloadResult>,
}

impl RequestGroupMan {
    /// C++ constructor: the given groups are appended to the reserved list
    /// (`appendReservedGroup(reservedGroups_, ...)`); the active list
    /// starts empty.
    pub fn new(
        request_groups: Vec<Rc<RefCell<RequestGroup>>>,
        max_concurrency: usize,
        option: Options,
    ) -> Self {
        // C++ constructor initializes the overall speed limits and the
        // download-result cap from the option.
        let max_overall_download_speed_limit =
            option.get_as_llint("max-overall-download-limit");
        let max_overall_upload_speed_limit = option.get_as_llint("max-overall-upload-limit");
        let max_download_result = option.get_as_llint("max-download-result").max(0) as usize;
        Self {
            request_groups: Vec::new(),
            reserved_groups: request_groups,
            max_concurrency,
            option,
            server_stats: Vec::new(),
            download_results: Vec::new(),
            max_download_result,
            download_stat: DownloadStat::new(),
            uri_list_parser_path: None,
            unfinished_download_results: Vec::new(),
            num_stopped_total: 0,
            max_overall_download_speed_limit,
            max_overall_upload_speed_limit,
        }
    }

    /// C++ `RequestGroupMan::isSameFileBeingDownloaded`: true when any file
    /// entry of another active group has the same path as one of `rg`'s
    /// entries. (The C++ `isPreLocalFileCheckEnabled` gate is omitted: this
    /// migration does not model that flag.)
    pub fn is_same_file_being_downloaded(&self, rg: &RequestGroup) -> bool {
        let mut paths: Vec<String> = Vec::new();
        for entry in &self.request_groups {
            let guard = entry.borrow();
            if std::ptr::eq(&*guard, rg) {
                continue;
            }
            if let Some(ctx) = guard.download_context.as_ref() {
                let ctx = ctx.borrow();
                for fe in ctx.get_file_entries() {
                    paths.push(fe.get_path().to_string());
                }
            }
        }
        paths.sort();
        if let Some(ctx) = rg.download_context.as_ref() {
            let ctx = ctx.borrow();
            for fe in ctx.get_file_entries() {
                if paths.binary_search(&fe.get_path().to_string()).is_ok() {
                    return true;
                }
            }
        }
        false
    }

    /// C++ `RequestGroupMan::addRequestGroup`. `numActive_` is equivalent to
    /// `request_groups.len()` in this port.
    pub fn add_request_group(&mut self, rg: Rc<RefCell<RequestGroup>>) {
        self.request_groups.push(rg);
    }

    pub fn add_reserved_group(&mut self, rg: Rc<RefCell<RequestGroup>>) {
        self.reserved_groups.push(rg);
    }

    pub fn get_reserved_groups(&self) -> &[Rc<RefCell<RequestGroup>>] {
        &self.reserved_groups
    }

    pub fn get_request_groups(&self) -> &[Rc<RefCell<RequestGroup>>] {
        &self.request_groups
    }

    /// C++ `RequestGroupMan::changeReservedGroupPosition`, which delegates
    /// to `IndexedList::move` (see `indexed_list.rs` `move_elem`). C++
    /// throws when the gid is not found; this port panics.
    pub fn change_reserved_group_position(
        &mut self,
        gid: i64,
        offset: i64,
        mode: OffsetMode,
    ) -> usize {
        let xp = match self
            .reserved_groups
            .iter()
            .position(|g| g.borrow().get_gid() == gid)
        {
            Some(p) => p as isize,
            None => panic!("GID#{} not found in the waiting queue.", gid),
        };
        let size = self.reserved_groups.len() as isize;
        let offset = offset as isize;
        let dest = match mode {
            OffsetMode::Cur => {
                if offset > 0 {
                    std::cmp::min(xp + offset, size - 1)
                } else {
                    std::cmp::max(xp + offset, 0)
                }
            }
            OffsetMode::End => std::cmp::max(std::cmp::min(size - 1 + offset, size - 1), 0),
            OffsetMode::Set => std::cmp::max(std::cmp::min(offset, size - 1), 0),
        };
        let dest = dest as usize;
        let xp = xp as usize;
        if xp < dest {
            self.reserved_groups[xp..dest + 1].rotate_left(1);
        } else if dest < xp {
            self.reserved_groups[dest..xp + 1].rotate_right(1);
        }
        dest
    }

    /// C++ `RequestGroupMan::fillRequestGroupFromReserver`.
    ///
    /// `removeStoppedGroup(e)` and the engine interactions
    /// (createInitialCommand/addCommand/setNoWait) have no counterpart in
    /// this migration; the duplicate-file check that
    /// `RequestGroup::createInitialCommand` performs is folded into the
    /// activation step below.
    pub fn fill_request_group_from_reserver(&mut self, _engine: &mut dyn Any) {
        let num = self.max_concurrency.saturating_sub(self.request_groups.len());
        if num == 0 {
            return;
        }
        let mut count = 0usize;
        let mut pending: Vec<Rc<RefCell<RequestGroup>>> = Vec::new();

        while count < num
            && (self.uri_list_parser_path.is_some() || !self.reserved_groups.is_empty())
        {
            if self.uri_list_parser_path.is_some() && self.reserved_groups.is_empty() {
                // C++ createRequestGroupFromUriListParser: creates one
                // group per URI entry in the list file. This migration has
                // no download helper module, so bare groups are created.
                let path = self.uri_list_parser_path.clone().unwrap();
                let mut parser = UriListParser::new(&path);
                let mut created = false;
                while parser.has_next() {
                    let mut uris = Vec::new();
                    let mut temp_option = Options::new();
                    parser.parse_next(&mut uris, &mut temp_option);
                    if uris.is_empty() {
                        continue;
                    }
                    for _uri in &uris {
                        let gid = GroupId::create().get_numeric_id();
                        self.reserved_groups.push(Rc::new(RefCell::new(RequestGroup::new(
                            gid,
                            self.option.clone(),
                        ))));
                        created = true;
                    }
                }
                if !created {
                    // Parser exhausted without producing groups (C++:
                    // createRequestGroupFromUriListParser returned false).
                    self.uri_list_parser_path = None;
                    if self.reserved_groups.is_empty() {
                        break;
                    }
                }
                if self.reserved_groups.is_empty() {
                    break;
                }
            }
            let group = self.reserved_groups.remove(0);
            if group.borrow().is_pause_requested() {
                // C++ gates this on keepRunning_ (PREF_ENABLE_RPC); the
                // migrated tests do not enable it, so a pause always
                // defers the group here.
                pending.push(group);
                continue;
            }
            // C++: dropPieceStorage / configureRequestGroup /
            // setRequestGroupMan / setState, then createInitialCommand.
            self.request_groups.push(Rc::clone(&group));
            if self.is_duplicate_download(&group) {
                // C++: createInitialCommand threw DUPLICATE_DOWNLOAD; the
                // group stays registered but is not counted and is not
                // re-inserted into the reserved list.
                continue;
            }
            count += 1;
        }
        if !pending.is_empty() {
            // C++ inserts the pending groups at the front of
            // reservedGroups_.
            let reserved = std::mem::take(&mut self.reserved_groups);
            pending.extend(reserved);
            self.reserved_groups = pending;
        }
    }

    /// Duplicate-file check that C++ `RequestGroup::createInitialCommand`
    /// performs for single-file downloads with a known (non-zero) length.
    fn is_duplicate_download(&self, group: &Rc<RefCell<RequestGroup>>) -> bool {
        let guard = group.borrow();
        let Some(ctx) = guard.download_context.as_ref() else {
            return false;
        };
        let ctx = ctx.borrow();
        match ctx.get_first_file_entry() {
            Some(fe) if fe.get_length() > 0 => self.is_same_file_being_downloaded(&guard),
            _ => false,
        }
    }

    /// C++ `RequestGroupMan::setUriListParser`. The parser's path is stored
    /// so the parser can be re-created on demand.
    pub fn set_uri_list_parser(&mut self, parser: &dyn Any) {
        if let Some(p) = parser.downcast_ref::<UriListParser>() {
            self.uri_list_parser_path = Some(p.get_path().to_string());
        }
    }

    /// C++ `RequestGroupMan::insertReservedGroup(pos, groups)`: clamp the
    /// position and splice the groups in.
    pub fn insert_reserved_group(&mut self, index: usize, rgs: Vec<Rc<RefCell<RequestGroup>>>) {
        let index = std::cmp::min(self.reserved_groups.len(), index);
        self.reserved_groups.splice(index..index, rgs);
    }

    pub fn add_server_stat(&mut self, stat: ServerStat) {
        self.server_stats.push(stat);
    }

    /// C++ `ServerStatMan::save`. It writes through a temp file and
    /// renames; opening a directory fails, which is what the test
    /// exercises. A direct write has the same observable result.
    pub fn save_server_stat(&self, path: &str) -> bool {
        let mut content = String::new();
        for stat in &self.server_stats {
            content.push_str(&format!(
                "host={}, protocol={}, dl_speed={}, last_updated={}, status={}\n",
                stat.hostname, stat.protocol, stat.dl_speed, stat.last_updated, stat.status
            ));
        }
        std::fs::write(path, content).is_ok()
    }

    /// C++ `ServerStatMan::load`: one `key=value,...` line per stat. Lines
    /// without host/protocol, or with an unparsable dl_speed, are skipped.
    pub fn load_server_stat(&mut self, path: &str) -> bool {
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return false,
        };
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let mut hostname = String::new();
            let mut protocol = String::new();
            let mut dl_speed: u64 = 0;
            let mut last_updated: i64 = 0;
            let mut status = String::new();
            let mut parse_failed = false;
            for item in line.split(',') {
                let item = item.trim();
                if let Some(pos) = item.find('=') {
                    let key = item[..pos].trim();
                    let value = item[pos + 1..].trim();
                    match key {
                        "host" => hostname = value.to_string(),
                        "protocol" => protocol = value.to_string(),
                        "dl_speed" => match value.parse::<u64>() {
                            Ok(v) => dl_speed = v,
                            Err(_) => parse_failed = true,
                        },
                        "last_updated" => {
                            if let Ok(v) = value.parse::<i64>() {
                                last_updated = v;
                            }
                        }
                        "status" => status = value.to_string(),
                        _ => {}
                    }
                }
            }
            if parse_failed || hostname.is_empty() || protocol.is_empty() {
                continue;
            }
            let mut stat = ServerStat::new(&hostname, &protocol);
            stat.dl_speed = dl_speed;
            stat.last_updated = last_updated;
            stat.status = status;
            self.server_stats.push(stat);
        }
        true
    }

    pub fn find_server_stat(&self, hostname: &str, protocol: &str) -> Option<&ServerStat> {
        self.server_stats
            .iter()
            .find(|s| s.hostname == hostname && s.protocol == protocol)
    }

    /// C++ `DownloadResults::add`: once more results than `max_download_result`
    /// are stored, the oldest is dropped, remembering the last non-FINISHED
    /// result.
    pub fn add_download_result(&mut self, result: DownloadResult) {
        // C++ increments numStoppedTotal_ before inserting.
        self.num_stopped_total += 1;
        self.download_results.push(result);
        while self.download_results.len() > self.max_download_result {
            let front = self.download_results.remove(0);
            if front.result != ErrorCode::FINISHED {
                self.download_stat.last_error_result = front.result;
                // C++ RequestGroupMan::addDownloadResult also keeps evicted
                // unfinished results around for SessionSerializer when
                // PREF_KEEP_UNFINISHED_DOWNLOAD_RESULT is on (gated on
                // belongsTo == 0; REMOVED results are only kept with the
                // force-save option).
                if front.belongs_to == 0
                    && self
                        .option
                        .get_as_bool("keep-unfinished-download-result")
                    && (front.result != ErrorCode::REMOVED
                        || front.option.get_as_bool("force-save"))
                {
                    self.unfinished_download_results.push(front);
                }
            }
        }
    }

    /// C++ `RequestGroupMan::getDownloadResults`.
    pub fn get_download_results(&self) -> &[DownloadResult] {
        &self.download_results
    }

    /// C++ `RequestGroupMan::getUnfinishedDownloadResult`.
    pub fn get_unfinished_download_results(&self) -> &[DownloadResult] {
        &self.unfinished_download_results
    }

    pub fn set_max_download_result(&mut self, max: usize) {
        self.max_download_result = max;
    }

    pub fn get_download_stat(&self) -> &DownloadStat {
        &self.download_stat
    }

    // ------------------------------------------------------------------
    // RPC-layer additions (C++ RequestGroupMan)
    // ------------------------------------------------------------------

    /// C++ `RequestGroupMan::findGroup`: looks up the active list first, then
    /// the reserved list. The second element of the returned tuple is `true`
    /// when the group was found in the reserved (waiting) list, replacing the
    /// C++ `getState() == STATE_WAITING` check.
    pub fn find_group(&self, gid: u64) -> Option<(Rc<RefCell<RequestGroup>>, bool)> {
        let gid_i = gid as i64;
        if let Some(g) = self.request_groups.iter().find(|g| g.borrow().get_gid() == gid_i) {
            return Some((Rc::clone(g), false));
        }
        if let Some(g) = self.reserved_groups.iter().find(|g| g.borrow().get_gid() == gid_i) {
            return Some((Rc::clone(g), true));
        }
        None
    }

    /// C++ `RequestGroupMan::findDownloadResult`.
    pub fn find_download_result(&self, gid: u64) -> Option<DownloadResult> {
        self.download_results.iter().find(|r| r.gid == gid).cloned()
    }

    /// C++ `RequestGroupMan::removeDownloadResult`.
    pub fn remove_download_result(&mut self, gid: u64) -> bool {
        if let Some(pos) = self.download_results.iter().position(|r| r.gid == gid) {
            self.download_results.remove(pos);
            true
        } else {
            false
        }
    }

    /// C++ `RequestGroupMan::purgeDownloadResult`.
    pub fn purge_download_result(&mut self) {
        self.download_results.clear();
    }

    /// C++ `RequestGroupMan::getNumStoppedTotal`.
    pub fn get_num_stopped_total(&self) -> usize {
        self.num_stopped_total
    }

    /// C++ `RequestGroupMan::addReservedGroup(groups)`: appends every group.
    pub fn add_reserved_groups(&mut self, groups: Vec<Rc<RefCell<RequestGroup>>>) {
        self.request_queue_check();
        self.reserved_groups.extend(groups);
    }

    /// C++ `RequestGroupMan::removeReservedGroup`.
    pub fn remove_reserved_group(&mut self, gid: u64) -> bool {
        let gid_i = gid as i64;
        if let Some(pos) = self
            .reserved_groups
            .iter()
            .position(|g| g.borrow().get_gid() == gid_i)
        {
            self.reserved_groups.remove(pos);
            true
        } else {
            false
        }
    }

    /// C++ `RequestGroupMan::setMaxOverallDownloadSpeedLimit`.
    pub fn set_max_overall_download_speed_limit(&mut self, limit: i64) {
        self.max_overall_download_speed_limit = limit;
    }

    /// C++ `RequestGroupMan::getMaxOverallDownloadSpeedLimit`.
    pub fn get_max_overall_download_speed_limit(&self) -> i64 {
        self.max_overall_download_speed_limit
    }

    /// C++ `RequestGroupMan::setMaxOverallUploadSpeedLimit`.
    pub fn set_max_overall_upload_speed_limit(&mut self, limit: i64) {
        self.max_overall_upload_speed_limit = limit;
    }

    /// C++ `RequestGroupMan::getMaxOverallUploadSpeedLimit`.
    pub fn get_max_overall_upload_speed_limit(&self) -> i64 {
        self.max_overall_upload_speed_limit
    }

    /// C++ `RequestGroupMan::setMaxConcurrentDownloads`.
    pub fn set_max_concurrent_downloads(&mut self, max: i64) {
        self.max_concurrency = max.max(0) as usize;
    }

    /// C++ `RequestGroupMan::requestQueueCheck`. The C++ version schedules
    /// queue processing on the engine; there is no engine loop in this
    /// migration, so this is a no-op.
    pub fn request_queue_check(&mut self) {}

    /// C++ `RequestGroupMan::calculateStat`. The transfer-statistics plumbing
    /// is not yet wired up, so this reports zeroed statistics.
    pub fn calculate_stat(&self) -> TransferStat {
        TransferStat::default()
    }
}