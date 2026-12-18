//! Migrated from aria2 `src/aria2api.h` / `src/aria2api.cc` and the public
//! C API in `src/includes/aria2/aria2.h`.
//!
//! This module provides a thin, Rustic surface over the already-landed core
//! types ([`RequestGroupMan`], [`RequestGroup`], [`DownloadResult`],
//! [`Options`], [`OptionParser`]) that mirrors the libaria2 session API:
//! a [`Session`] owns the global option set, the option parser (with the
//! handlers the C++ `OptionHandlerFactory` would register) and the
//! [`RequestGroupMan`]; the free-function-style methods (`add_uri`,
//! `add_torrent`, `add_metalink`, `pause_download`, ...) return C-API-style
//! codes (`0` success, `-1` failure) and hand GIDs back through out-params.
//!
//! Deviations from C++ (all documented at the call sites):
//! - There is no [`DownloadEngine`] in this migration, so downloads added
//!   through the API stay in the reserved (waiting) queue; they are never
//!   promoted to "active". [`DownloadHandle::get_status`] therefore never
//!   reports [`DownloadStatus::Active`] for a live group.
//! - `changePosition` on an unknown GID returns `-1` instead of panicking
//!   (the underlying [`RequestGroupMan::change_reserved_group_position`]
//!   panics); the GID is probed first.
//! - The `OptionParser` singleton is built from a minimal handler set covering
//!   the options the migrated tests exercise (file-allocation, dir, split,
//!   max-connection-per-server, max-download-result and the hidden
//!   startup-idle-time). Unknown options are ignored, matching C++.
//! - `position`-based queue insertion is supported, but the migrated tests
//!   always use the default (`-1`, append).

use std::cell::RefCell;
use std::rc::Rc;

use crate::download_helper;
use crate::file_entry::FileEntry;
use crate::group_id::GroupId;
use crate::option::Options;
use crate::option_handler::{
    ArgType, DefaultOptionHandler, NumberOptionHandler, OptionHandler, ParameterOptionHandler,
};
use crate::option_parser::OptionParser;
use crate::prefs;
use crate::request_group::{DownloadResult, ErrorCode, HaltReason, RequestGroup};
use crate::request_group_man::{OffsetMode, RequestGroupMan};

/// A GID, mirroring the C `A2Gid` (`uint64_t`).
pub type A2Gid = u64;

/// A key/value option pair, mirroring the C++ `KeyVals`
/// (`std::vector<std::pair<std::string, std::string>>`).
pub type KeyVal = (String, String);

/// Returns true if the given GID is the null/invalid GID (C++ `isNull`).
pub fn is_null(gid: A2Gid) -> bool {
    gid == 0
}

/// Mirrors the C `DownloadStatus` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    /// Currently downloading/seeding.
    Active,
    /// In the queue; download not started.
    Waiting,
    /// The download is paused.
    Paused,
    /// Stopped and completed.
    Complete,
    /// Stopped because of an error.
    Error,
    /// Removed by user's discretion.
    Removed,
}

/// Mirrors the C `UriStatus` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UriStatus {
    /// The URI has been used.
    Used,
    /// The URI has not been used.
    Waiting,
}

/// Mirrors the C `UriData` struct.
#[derive(Debug, Clone)]
pub struct UriData {
    pub uri: String,
    pub status: UriStatus,
}

/// Mirrors the C `FileData` struct.
#[derive(Debug, Clone)]
pub struct FileData {
    /// 1-based index of the file in the download.
    pub index: i32,
    /// The local file path.
    pub path: String,
    /// The file size in bytes.
    pub length: i64,
    /// The completed length of this file in bytes.
    pub completed_length: i64,
    /// True if this file is selected for download.
    pub selected: bool,
    /// The list of URIs for this file.
    pub uris: Vec<UriData>,
}

/// Builds a [`FileData`] from a [`FileEntry`], mirroring the anonymous-namespace
/// C++ `createFileData`. The completed length is reported as 0 because this
/// migration does not wire piece storage into the API handle.
fn create_file_data(fe: &FileEntry, index: i32) -> FileData {
    let mut uris = Vec::new();
    for uri in fe.get_spent_uris() {
        uris.push(UriData {
            uri: uri.clone(),
            status: UriStatus::Used,
        });
    }
    for uri in fe.get_remaining_uris() {
        uris.push(UriData {
            uri,
            status: UriStatus::Waiting,
        });
    }
    FileData {
        index,
        path: fe.get_path().to_string(),
        length: fe.get_length() as i64,
        completed_length: 0,
        selected: fe.is_requested(),
        uris,
    }
}

/// Maps a Rust [`ErrorCode`] to the numeric value of the C++ `error_code`
/// enum (see `aria2-src/src/error_code.h`). Unmapped variants fall back to
/// `UNKNOWN_ERROR` (1), matching the C++ default.
pub fn error_code_to_i32(code: ErrorCode) -> i32 {
    match code {
        ErrorCode::FINISHED => 0,
        ErrorCode::UnknownError => 1,
        ErrorCode::TIME_OUT => 2,
        ErrorCode::RESOURCE_NOT_FOUND => 3,
        ErrorCode::NETWORK_PROBLEM => 6,
        ErrorCode::IN_PROGRESS => 7,
        ErrorCode::FILE_ALREADY_EXISTS => 13,
        ErrorCode::REMOVED => 31,
        _ => 1,
    }
}

/// The backing store of a [`DownloadHandle`]: either a live request group or a
/// finished download result.
enum HandleInner {
    Group(Rc<RefCell<RequestGroup>>),
    Result(DownloadResult),
}

/// Mirrors the C++ `DownloadHandle`. A handle is an owned snapshot: it holds a
/// reference to the session's [`OptionParser`] (needed for the hidden-option
/// filtering and default lookups that C++ performs through the
/// `OptionParser::getInstance()` singleton) plus either a live group or a
/// cloned download result.
pub struct DownloadHandle<'a> {
    inner: HandleInner,
    parser: &'a OptionParser,
}

impl<'a> DownloadHandle<'a> {
    /// C++ `DownloadHandle::getStatus`.
    pub fn get_status(&self) -> DownloadStatus {
        match &self.inner {
            HandleInner::Group(rc) => {
                let g = rc.borrow();
                // C++ checks getState() == STATE_ACTIVE first; this migration
                // has no engine, so a group reached through the API is never
                // active. A pause request distinguishes Paused from Waiting.
                if g.is_pause_requested() {
                    DownloadStatus::Paused
                } else {
                    DownloadStatus::Waiting
                }
            }
            HandleInner::Result(dr) => match dr.result {
                ErrorCode::FINISHED => DownloadStatus::Complete,
                ErrorCode::REMOVED => DownloadStatus::Removed,
                _ => DownloadStatus::Error,
            },
        }
    }

    /// C++ `DownloadHandle::getTotalLength`.
    pub fn get_total_length(&self) -> i64 {
        match &self.inner {
            HandleInner::Group(rc) => rc.borrow().get_total_length(),
            HandleInner::Result(dr) => dr.total_length,
        }
    }

    /// C++ `DownloadHandle::getErrorCode`.
    pub fn get_error_code(&self) -> i32 {
        match &self.inner {
            HandleInner::Group(rc) => error_code_to_i32(rc.borrow().get_last_error_code()),
            HandleInner::Result(dr) => error_code_to_i32(dr.result),
        }
    }

    /// C++ `DownloadHandle::getDir`.
    pub fn get_dir(&self) -> String {
        match &self.inner {
            HandleInner::Group(rc) => rc.borrow().get_option().get_str("dir"),
            HandleInner::Result(dr) => dr.dir.clone(),
        }
    }

    /// C++ `DownloadHandle::getNumFiles`.
    pub fn get_num_files(&self) -> i32 {
        match &self.inner {
            HandleInner::Group(rc) => {
                let g = rc.borrow();
                g.download_context
                    .as_ref()
                    .map(|ctx| ctx.borrow().get_file_entries().len())
                    .unwrap_or(0) as i32
            }
            HandleInner::Result(dr) => dr.file_entries.len() as i32,
        }
    }

    /// C++ `DownloadHandle::getFile`. The index is 1-based.
    pub fn get_file(&self, index: i32) -> Option<FileData> {
        if index < 1 {
            return None;
        }
        let idx = (index - 1) as usize;
        match &self.inner {
            HandleInner::Group(rc) => {
                let g = rc.borrow();
                let ctx = g.download_context.as_ref()?;
                let ctx = ctx.borrow();
                let fe = ctx.get_file_entries().get(idx)?;
                Some(create_file_data(fe, index))
            }
            HandleInner::Result(dr) => {
                let fe = dr.file_entries.get(idx)?;
                Some(create_file_data(fe, index))
            }
        }
    }

    /// C++ `DownloadHandle::getOption` (via `getRequestOption`). Returns an
    /// empty string when the option is unknown or its handler is hidden.
    pub fn get_option(&self, name: &str) -> String {
        if self.parser.find(name).is_none() {
            return String::new();
        }
        match &self.inner {
            HandleInner::Group(rc) => rc.borrow().get_option().get_str(name),
            HandleInner::Result(dr) => dr.option.get_str(name),
        }
    }

    /// C++ `DownloadHandle::getOptions` (via `getRequestOptions`). Only
    /// initial options that are defined and whose handler is visible are
    /// returned; hidden options are skipped.
    pub fn get_options(&self) -> Vec<KeyVal> {
        let mut res = Vec::new();
        for i in 1..prefs::count_option() {
            let pref = match prefs::i2p(i) {
                Some(p) => p,
                None => continue,
            };
            let is_initial = match self.parser.find(pref.k) {
                Some(h) => h.get_initial_option(),
                None => continue,
            };
            if !is_initial {
                continue;
            }
            let (defined, value) = match &self.inner {
                HandleInner::Group(rc) => {
                    let g = rc.borrow();
                    let opt = g.get_option();
                    (opt.defined(pref.k), opt.get_str(pref.k))
                }
                HandleInner::Result(dr) => {
                    (dr.option.defined(pref.k), dr.option.get_str(pref.k))
                }
            };
            if defined {
                res.push((pref.k.to_string(), value));
            }
        }
        res
    }
}

/// Mirrors the C++ `Session` (aria2api.h) together with the libaria2 session
/// functions in `aria2api.cc`.
pub struct Session {
    /// The global (engine) option set.
    option: Options,
    /// The option parser holding the registered handlers.
    parser: OptionParser,
    /// The request-group manager (active + reserved groups + download results).
    rgman: RequestGroupMan,
}

impl Session {
    /// C++ `sessionNew`. Builds the option parser from the minimal handler
    /// set, populates the default values and applies the session-level
    /// `options` (unknown keys are ignored, matching C++).
    pub fn new(options: &[KeyVal]) -> Self {
        let mut parser = OptionParser::new();
        parser.set_option_handlers(build_option_handlers());
        let mut option = Options::new();
        // With the handlers registered above, parsing the defaults cannot fail.
        let _ = parser.parse_default_values(&mut option);
        // Session-level options such as "no-conf" are applied here; unknown
        // keys are ignored.
        let _ = parser.parse_key_vals(&mut option, options);
        let max_concurrency = option.get_as_llint("max-concurrent-downloads").max(0) as usize;
        let rgman = RequestGroupMan::new(Vec::new(), max_concurrency, option.clone());
        Session {
            option,
            parser,
            rgman,
        }
    }

    /// C++ anonymous-namespace `apiGatherRequestOption`: applies the options
    /// whose handler is an initial option. Returns `Err` on a parse failure
    /// (which the C++ surfaces as a `RecoverableException`).
    fn gather_request_option(
        &self,
        option: &mut Options,
        options: &[KeyVal],
    ) -> Result<(), String> {
        for (key, value) in options {
            let handler = match self.parser.find(key) {
                Some(h) => h,
                None => continue,
            };
            if !handler.get_initial_option() {
                continue;
            }
            handler.parse(option, value).map_err(|e| e.msg)?;
        }
        Ok(())
    }

    /// C++ anonymous-namespace `apiGatherChangeableOption` /
    /// `apiGatherChangeableOptionForReserved`: applies the options whose
    /// handler is changeable (for an active group or a reserved group).
    fn gather_changeable_option(
        &self,
        option: &mut Options,
        options: &[KeyVal],
        for_reserved: bool,
    ) -> Result<(), String> {
        for (key, value) in options {
            let handler = match self.parser.find(key) {
                Some(h) => h,
                None => continue,
            };
            let applicable = if for_reserved {
                handler.get_change_option_for_reserved()
            } else {
                handler.get_change_option()
            };
            if !applicable {
                continue;
            }
            handler.parse(option, value).map_err(|e| e.msg)?;
        }
        Ok(())
    }

    /// C++ anonymous-namespace `apiGatherChangeableGlobalOption`.
    fn gather_changeable_global_option(
        &self,
        option: &mut Options,
        options: &[KeyVal],
    ) -> Result<(), String> {
        for (key, value) in options {
            let handler = match self.parser.find(key) {
                Some(h) => h,
                None => continue,
            };
            if !handler.get_change_global_option() {
                continue;
            }
            handler.parse(option, value).map_err(|e| e.msg)?;
        }
        Ok(())
    }

    /// C++ anonymous-namespace `addRequestGroup`: inserts the groups at
    /// `position` or appends them to the reserved queue.
    fn add_request_groups(&mut self, rgs: Vec<Rc<RefCell<RequestGroup>>>, position: i32) {
        if position >= 0 {
            self.rgman.insert_reserved_group(position as usize, rgs);
        } else {
            self.rgman.add_reserved_groups(rgs);
        }
    }

    /// C++ `addUri`.
    pub fn add_uri(
        &mut self,
        uris: &[String],
        options: &[KeyVal],
        position: i32,
        gid_out: &mut A2Gid,
    ) -> i32 {
        let mut request_option = self.option.clone();
        if self.gather_request_option(&mut request_option, options).is_err() {
            return -1;
        }
        let mut result: Vec<RequestGroup> = Vec::new();
        // C++ passes ignoreForceSeq = true, ignoreLocalPath = true.
        if download_helper::create_request_group_for_uri(&mut result, &request_option, uris, true, true, true)
            .is_err()
        {
            return -1;
        }
        if let Some(rg) = result.into_iter().next() {
            *gid_out = rg.get_gid() as A2Gid;
            self.add_request_groups(vec![Rc::new(RefCell::new(rg))], position);
        }
        0
    }

    /// C++ `addMetalink`.
    pub fn add_metalink(
        &mut self,
        metalink_file: &str,
        options: &[KeyVal],
        position: i32,
        gids_out: &mut Vec<A2Gid>,
    ) -> i32 {
        let mut request_option = self.option.clone();
        if self.gather_request_option(&mut request_option, options).is_err() {
            return -1;
        }
        request_option.put("metalink-file", metalink_file);
        let mut result: Vec<RequestGroup> = Vec::new();
        if download_helper::create_request_group_for_metalink(&mut result, &request_option, &[])
            .is_err()
        {
            return -1;
        }
        if !result.is_empty() {
            let groups: Vec<Rc<RefCell<RequestGroup>>> = result
                .into_iter()
                .map(|rg| Rc::new(RefCell::new(rg)))
                .collect();
            for g in &groups {
                gids_out.push(g.borrow().get_gid() as A2Gid);
            }
            self.add_request_groups(groups, position);
        }
        0
    }

    /// C++ `addTorrent`.
    pub fn add_torrent(
        &mut self,
        torrent_file: &str,
        web_seed_uris: &[String],
        options: &[KeyVal],
        position: i32,
        gid_out: &mut A2Gid,
    ) -> i32 {
        let mut request_option = self.option.clone();
        if self.gather_request_option(&mut request_option, options).is_err() {
            return -1;
        }
        request_option.put("torrent-file", torrent_file);
        let mut result: Vec<RequestGroup> = Vec::new();
        if download_helper::create_request_group_for_bit_torrent(
            &mut result,
            &request_option,
            web_seed_uris,
            torrent_file,
            &[],
            true,
        )
        .is_err()
        {
            return -1;
        }
        if let Some(rg) = result.into_iter().next() {
            *gid_out = rg.get_gid() as A2Gid;
            self.add_request_groups(vec![Rc::new(RefCell::new(rg))], position);
        }
        0
    }

    /// C++ `removeDownload`.
    pub fn remove_download(&mut self, gid: A2Gid, force: bool) -> i32 {
        match self.rgman.find_group(gid) {
            Some((group, reserved)) => {
                if reserved {
                    // C++ checks isDependencyResolved(); this port does not
                    // model dependencies, so the group is always removable.
                    self.rgman.remove_reserved_group(gid);
                    0
                } else {
                    let mut g = group.borrow_mut();
                    if force {
                        g.set_force_halt_requested(true, HaltReason::UserRequest);
                    } else {
                        g.set_halt_requested(true, HaltReason::UserRequest);
                    }
                    0
                }
            }
            None => -1,
        }
    }

    /// C++ `pauseDownload`.
    pub fn pause_download(&mut self, gid: A2Gid, force: bool) -> i32 {
        if let Some((group, reserved)) = self.rgman.find_group(gid) {
            if pause_request_group(&group, reserved, force) {
                return 0;
            }
        }
        -1
    }

    /// C++ `unpauseDownload`.
    pub fn unpause_download(&mut self, gid: A2Gid) -> i32 {
        if let Some((group, reserved)) = self.rgman.find_group(gid) {
            // C++ requires STATE_WAITING and isPauseRequested().
            if reserved {
                let proceed = group.borrow().is_pause_requested();
                if proceed {
                    group.borrow_mut().set_pause_requested(false);
                    self.rgman.request_queue_check();
                    return 0;
                }
            }
        }
        -1
    }

    /// C++ `changePosition`. The C++ catches the "GID not found" exception and
    /// returns -1; the Rust `change_reserved_group_position` panics, so the GID
    /// is probed against the reserved queue first.
    pub fn change_position(&mut self, gid: A2Gid, pos: i32, how: OffsetMode) -> i32 {
        let gid_i = gid as i64;
        let found = self
            .rgman
            .get_reserved_groups()
            .iter()
            .any(|g| g.borrow().get_gid() == gid_i);
        if !found {
            return -1;
        }
        self.rgman.change_reserved_group_position(gid_i, pos as i64, how) as i32
    }

    /// C++ `changeOption`.
    pub fn change_option(&mut self, gid: A2Gid, options: &[KeyVal]) -> i32 {
        let (group, reserved) = match self.rgman.find_group(gid) {
            Some(pair) => pair,
            None => return -1,
        };
        let mut gathered = Options::new();
        if self
            .gather_changeable_option(&mut gathered, options, reserved)
            .is_err()
        {
            return -1;
        }
        // C++ anonymous-namespace `changeOption(group, option, e)`.
        {
            let mut g = group.borrow_mut();
            g.option_mut().merge(&gathered);
            if gathered.defined("split") {
                g.set_num_concurrent_command(gathered.get_as_int("split"));
            }
        }
        0
    }

    /// C++ `getGlobalOption`.
    pub fn get_global_option(&self, name: &str) -> String {
        if self.parser.find(name).is_some() {
            self.option.get_str(name)
        } else {
            String::new()
        }
    }

    /// C++ `changeGlobalOption`.
    pub fn change_global_option(&mut self, options: &[KeyVal]) -> i32 {
        let mut gathered = Options::new();
        if self.gather_changeable_global_option(&mut gathered, options).is_err() {
            return -1;
        }
        // C++ anonymous-namespace `changeGlobalOption(option, e)`: merge into
        // the engine option and apply the engine-level side effects.
        self.option.merge(&gathered);
        if gathered.defined("max-concurrent-downloads") {
            self.rgman
                .set_max_concurrent_downloads(gathered.get_as_llint("max-concurrent-downloads"));
        }
        if gathered.defined("max-overall-download-limit") {
            self.rgman.set_max_overall_download_speed_limit(
                gathered.get_as_llint("max-overall-download-limit"),
            );
        }
        if gathered.defined("max-overall-upload-limit") {
            self.rgman.set_max_overall_upload_speed_limit(
                gathered.get_as_llint("max-overall-upload-limit"),
            );
        }
        if gathered.defined("max-download-result") {
            self.rgman.set_max_download_result(
                gathered.get_as_llint("max-download-result").max(0) as usize,
            );
        }
        0
    }

    /// C++ `getDownloadHandle`: returns a handle for a live group or a finished
    /// download result, or `None` when the GID is unknown.
    pub fn get_download_handle(&self, gid: A2Gid) -> Option<DownloadHandle<'_>> {
        if let Some((group, _reserved)) = self.rgman.find_group(gid) {
            return Some(DownloadHandle {
                inner: HandleInner::Group(group),
                parser: &self.parser,
            });
        }
        if let Some(dr) = self.rgman.find_download_result(gid) {
            return Some(DownloadHandle {
                inner: HandleInner::Result(dr),
                parser: &self.parser,
            });
        }
        None
    }

    /// Convenience accessor mirroring `RequestGroupMan::findDownloadResult`
    /// (the C++ test reaches the result through `getDownloadHandle`, but the
    /// task lists `get_download_result` as part of the surface).
    pub fn get_download_result(&self, gid: A2Gid) -> Option<DownloadResult> {
        self.rgman.find_download_result(gid)
    }

    /// Adds a finished download result to the request-group manager. The C++
    /// test reaches this through
    /// `session->context->reqinfo->getDownloadEngine()->getRequestGroupMan()`;
    /// with no engine in this migration it is exposed directly.
    pub fn add_download_result(&mut self, dr: DownloadResult) {
        self.rgman.add_download_result(dr);
    }
}

/// Port of the C++ anonymous-namespace `pauseRequestGroup`
/// (RpcMethodImpl.cc). Returns true when the pause was applied.
fn pause_request_group(group: &Rc<RefCell<RequestGroup>>, reserved: bool, force_pause: bool) -> bool {
    let proceed = {
        let g = group.borrow();
        (reserved && !g.is_pause_requested())
            || (!reserved
                && !g.is_force_halt_requested()
                && ((force_pause && g.is_halt_requested() && g.is_pause_requested())
                    || (!g.is_halt_requested() && !g.is_pause_requested())))
    };
    if !proceed {
        return false;
    }
    {
        let mut g = group.borrow_mut();
        if !reserved {
            // setHaltRequested before setPauseRequested (C++ comment): the
            // latter clears the pause flag internally.
            if force_pause {
                g.set_force_halt_requested(true, HaltReason::None);
            } else {
                g.set_halt_requested(true, HaltReason::None);
            }
        }
        g.set_pause_requested(true);
    }
    true
}

/// Builds the minimal handler set the migrated tests rely on, mirroring the
/// relevant entries of the C++ `OptionHandlerFactory`.
fn build_option_handlers() -> Vec<Box<dyn OptionHandler>> {
    let mut handlers: Vec<Box<dyn OptionHandler>> = Vec::new();

    // file-allocation: ParameterOptionHandler, default "prealloc".
    {
        let mut h = ParameterOptionHandler::new_with_args(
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
        h.set_initial_option(true);
        h.set_change_global_option(true);
        h.set_change_option_for_reserved(true);
        handlers.push(Box::new(h));
    }
    // dir: C++ uses LocalFilePathOptionHandler (not migrated); a plain string
    // handler with the same flags is behaviorally equivalent for these tests.
    {
        let mut h = DefaultOptionHandler::new_with_args(
            "dir",
            "",
            "",
            "",
            ArgType::ReqArg,
            '\0',
        );
        h.set_initial_option(true);
        h.set_change_global_option(true);
        h.set_change_option_for_reserved(true);
        handlers.push(Box::new(h));
    }
    // split: NumberOptionHandler, default "5".
    {
        let mut h = NumberOptionHandler::new_with_args("split", "", "5", 1, -1, '\0');
        h.set_initial_option(true);
        h.set_change_global_option(true);
        h.set_change_option_for_reserved(true);
        handlers.push(Box::new(h));
    }
    // max-connection-per-server: NumberOptionHandler, default "1".
    {
        let mut h = NumberOptionHandler::new_with_args(
            "max-connection-per-server",
            "",
            "1",
            1,
            16,
            '\0',
        );
        h.set_initial_option(true);
        h.set_change_global_option(true);
        handlers.push(Box::new(h));
    }
    // max-download-result: NumberOptionHandler, default "1000".
    {
        let mut h = NumberOptionHandler::new_with_args("max-download-result", "", "1000", 0, -1, '\0');
        h.set_change_global_option(true);
        handlers.push(Box::new(h));
    }
    // startup-idle-time: NumberOptionHandler, default "10", HIDDEN.
    {
        let mut h = NumberOptionHandler::new_with_args("startup-idle-time", "", "10", 1, 60, '\0');
        h.hide();
        handlers.push(Box::new(h));
    }

    handlers
}

/// Mirrors the test helper `createDownloadResult` (TestUtil.cc): builds a
/// [`DownloadResult`] carrying a single file entry for `uri` with the given
/// error code and a freshly created GID.
pub fn create_download_result(result: ErrorCode, uri: &str) -> DownloadResult {
    let mut fe = FileEntry::new("/tmp/path", 1, 0);
    fe.set_uris(&[uri.to_string()]);
    let mut dr = DownloadResult::default();
    dr.gid = GroupId::create()
        .map(|g| g.get_numeric_id())
        .unwrap_or(0);
    dr.file_entries = vec![fe];
    dr.result = result;
    dr.belongs_to = 0;
    dr.in_memory_download = false;
    dr.option = Options::new();
    dr
}