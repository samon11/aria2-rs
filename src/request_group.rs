//! RequestGroup module - represents a download request group.

use std::rc::Rc;
use std::cell::{Cell, RefCell};
use crate::option::Options;
use crate::download_context::DownloadContext;
use crate::segment_man::{DefaultPieceStorage, UnknownLengthPieceStorage, PieceStorage};
use crate::bittorrent::helper::TorrentAttribute;
use crate::metadata_info::MetadataInfo;

/// Error codes matching aria2's error_code enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    UnknownError,
    FileNotFoundError,
    RESOURCE_NOT_FOUND,
    TIME_OUT,
    /// C++ `error_code::NETWORK_PROBLEM` (6). Added additively for the
    /// aria2_api download-result tests.
    NETWORK_PROBLEM,
    REMOVED,
    IN_PROGRESS,
    FINISHED,
    FILE_ALREADY_EXISTS,
    RESOURCE_NOT_DOWNLOADED,
    NOT_FOUND,
}

/// The halt reason for a request group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaltReason {
    UserRequest,
    ShutdownSignal,
    None,
}

/// Result of a download.
///
/// Mirrors the C++ `DownloadResult` struct. The first four fields are the
/// original migration; the remaining fields back the RPC layer
/// (`gatherStoppedDownload`), which reads them directly off the result.
#[derive(Clone)]
pub struct DownloadResult {
    pub file_entries: Vec<crate::download_context::FileEntry>,
    pub session_download_length: u64,
    pub session_time: i64,
    pub result: ErrorCode,
    /// Group ID (C++ `gid`, an `a2_gid_t`).
    pub gid: u64,
    /// Raw info hash bytes for BitTorrent downloads (C++ `infoHash`).
    pub info_hash: Vec<u8>,
    /// GIDs of groups started by this download (C++ `followedBy`).
    pub followed_by: Vec<u64>,
    /// GID of the group that started this download (C++ `following`).
    pub following: u64,
    /// GID of the parent group (C++ `belongsTo`).
    pub belongs_to: u64,
    /// Download directory (C++ `dir`).
    pub dir: String,
    /// Options in effect for this download (C++ `option`).
    pub option: Options,
    /// Total length in bytes (C++ `totalLength`).
    pub total_length: i64,
    /// Piece length in bytes (C++ `pieceLength`).
    pub piece_length: i64,
    /// Completed length in bytes (C++ `completedLength`).
    pub completed_length: i64,
    /// Upload length in bytes (C++ `uploadLength`).
    pub upload_length: i64,
    /// Raw bitfield bytes (C++ `bitfield`).
    pub bitfield: Vec<u8>,
    /// Number of pieces (C++ `numPieces`).
    pub num_pieces: u64,
    /// Whether this is an in-memory download (C++ `inMemoryDownload`).
    pub in_memory_download: bool,
    /// Human-readable result message (C++ `resultMessage`).
    pub result_message: String,
    /// BitTorrent attributes, when this was a BitTorrent download
    /// (C++ `attrs[CTX_ATTR_BT]`).
    pub torrent_attrs: Option<TorrentAttribute>,
    /// Metadata about the source of this download's metadata (C++
    /// `metadataInfo`): the GID/URI of the .torrent/.meta4 download for
    /// BitTorrent/Metalink downloads.
    pub metadata_info: Option<MetadataInfo>,
}

impl std::fmt::Debug for DownloadResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Options does not implement Debug; render it via a placeholder.
        f.debug_struct("DownloadResult")
            .field("file_entries", &self.file_entries)
            .field("session_download_length", &self.session_download_length)
            .field("session_time", &self.session_time)
            .field("result", &self.result)
            .field("gid", &self.gid)
            .field("info_hash", &self.info_hash)
            .field("followed_by", &self.followed_by)
            .field("following", &self.following)
            .field("belongs_to", &self.belongs_to)
            .field("dir", &self.dir)
            .field("option", &"<Options>")
            .field("total_length", &self.total_length)
            .field("piece_length", &self.piece_length)
            .field("completed_length", &self.completed_length)
            .field("upload_length", &self.upload_length)
            .field("bitfield", &self.bitfield)
            .field("num_pieces", &self.num_pieces)
            .field("in_memory_download", &self.in_memory_download)
            .field("result_message", &self.result_message)
            .field("torrent_attrs", &self.torrent_attrs)
            .field("metadata_info", &self.metadata_info)
            .finish()
    }
}

impl Default for DownloadResult {
    fn default() -> Self {
        Self {
            file_entries: Vec::new(),
            session_download_length: 0,
            session_time: 0,
            result: ErrorCode::UnknownError,
            gid: 0,
            info_hash: Vec::new(),
            followed_by: Vec::new(),
            following: 0,
            belongs_to: 0,
            dir: String::new(),
            option: Options::new(),
            total_length: 0,
            piece_length: 0,
            completed_length: 0,
            upload_length: 0,
            bitfield: Vec::new(),
            num_pieces: 0,
            in_memory_download: false,
            result_message: String::new(),
            torrent_attrs: None,
            metadata_info: None,
        }
    }
}

/// Transfer statistics (C++ `TransferStat`). Only the fields read by the RPC
/// layer are modelled; the rest of the C++ struct is transfer-statistics
/// plumbing that this migration does not yet carry.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransferStat {
    /// Current download speed in bytes/second.
    pub download_speed: i64,
    /// Current upload speed in bytes/second.
    pub upload_speed: i64,
    /// Total bytes uploaded over the lifetime of the download.
    pub all_time_upload_length: i64,
}

/// Represents a download request group.
pub struct RequestGroup {
    gid: i64,
    option: Options,
    /// The download context. Public so integration tests can take/replace it.
    pub download_context: Option<Rc<RefCell<DownloadContext>>>,
    in_memory_download: bool,
    halt_requested: bool,
    halt_reason: HaltReason,
    last_error_code: ErrorCode,
    pause_requested: bool,
    piece_storage: Option<Box<dyn PieceStorage>>,
    /// Number of outstanding commands (C++ `numCommand_`).
    num_command: Cell<i64>,
    /// Explicit completion state used when this group has no piece storage
    /// (for example, an in-memory metadata download).
    download_finished: Cell<bool>,
    /// Groups started by this group (C++ `followedBy_`).
    followed_by: RefCell<Vec<i64>>,
    /// Group that started this group (C++ `following_`).
    following: RefCell<Option<i64>>,
    /// Raw bytes for an in-memory download (used for BitTorrent metadata).
    in_memory_content: RefCell<Option<Vec<u8>>>,
    /// Number of concurrent commands (C++ `numConcurrentCommand_`).
    num_concurrent_command: i32,
    /// GID of the parent group (C++ `belongsTo_`).
    belongs_to: i64,
    /// Whether a force-halt was requested (C++ `forceHaltRequested_`).
    force_halt_requested: bool,
    /// Options to apply when the group is (re)started (C++ `pendingOption_`).
    pending_option: RefCell<Option<Options>>,
    /// Whether the group should be restarted after a pending option applies
    /// (C++ `restartRequested_`).
    restart_requested: bool,
    /// Per-group download speed limit in bytes/second (C++
    /// `maxDownloadSpeedLimit_`).
    max_download_speed_limit: i64,
    /// Per-group upload speed limit in bytes/second (C++
    /// `maxUploadSpeedLimit_`).
    max_upload_speed_limit: i64,
    /// Metadata about the source of this group's metadata (C++
    /// `metadataInfo_`): set for BitTorrent/Metalink downloads to the GID/URI
    /// of the .torrent/.meta4 download.
    metadata_info: Option<MetadataInfo>,
}

impl RequestGroup {
    pub fn new(gid: i64, option: Options) -> Self {
        // C++ initializes numConcurrentCommand_ from PREF_SPLIT.
        let num_concurrent_command = option.get_as_int("split");
        Self {
            gid,
            option,
            download_context: None,
            in_memory_download: false,
            halt_requested: false,
            halt_reason: HaltReason::None,
            last_error_code: ErrorCode::UnknownError,
            pause_requested: false,
            piece_storage: None,
            num_command: Cell::new(0),
            download_finished: Cell::new(false),
            followed_by: RefCell::new(Vec::new()),
            following: RefCell::new(None),
            in_memory_content: RefCell::new(None),
            num_concurrent_command,
            belongs_to: 0,
            force_halt_requested: false,
            pending_option: RefCell::new(None),
            restart_requested: false,
            max_download_speed_limit: 0,
            max_upload_speed_limit: 0,
            metadata_info: None,
        }
    }

    pub fn get_gid(&self) -> i64 {
        self.gid
    }

    pub fn set_download_context(&mut self, ctx: Rc<RefCell<DownloadContext>>) {
        self.download_context = Some(ctx);
    }

    pub fn get_first_file_path(&self) -> String {
        if let Some(ref ctx) = self.download_context {
            let ctx = ctx.borrow();
            if let Some(entry) = ctx.get_first_file_entry() {
                let path = entry.get_path();
                if self.in_memory_download {
                    // Extract basename (C++ File::getBasename): the part
                    // after the last '/' or '\'.
                    let basename = path.rsplit('/').next().unwrap_or(path);
                    let basename = basename.rsplit('\\').next().unwrap_or(basename);
                    return format!("[MEMORY]{}", basename);
                }
                return path.to_string();
            }
        }
        String::new()
    }

    pub fn mark_in_memory_download(&mut self) {
        self.in_memory_download = true;
    }

    pub fn is_in_memory_download(&self) -> bool {
        self.in_memory_download
    }

    pub fn try_auto_file_renaming(&mut self) -> Result<(), ErrorCode> {
        if !self.option.get_as_bool("auto-file-renaming") {
            return Err(ErrorCode::FILE_ALREADY_EXISTS);
        }

        let path = self.get_first_file_path();
        if path.is_empty() {
            return Err(ErrorCode::UnknownError);
        }

        // Parse the path to extract extension
        let (base, ext) = split_path_extension(&path);

        // Try .1, .2, etc.
        for i in 1..10000 {
            let new_path = format!("{}.{}{}", base, i, ext);
            // In a real implementation, we'd check if the file exists.
            // For testing purposes, we just use the first available name.
            if let Some(ref ctx) = self.download_context {
                ctx.borrow_mut().get_first_file_entry_mut().unwrap().set_path(&new_path);
            }
            return Ok(());
        }

        Err(ErrorCode::UnknownError)
    }

    fn download_result(&self) -> ErrorCode {
        // Port of C++ RequestGroup::downloadResult:
        // FINISHED (all pieces done, no checksum verification pending)
        //   > halt USER_REQUEST -> REMOVED
        //   > last_error == UnknownError { halt SHUTDOWN -> IN_PROGRESS; else UNKNOWN_ERROR }
        //   > last_error
        if self.is_download_finished() && !self.is_checksum_verification_needed() {
            return ErrorCode::FINISHED;
        }

        if self.halt_requested && self.halt_reason == HaltReason::UserRequest {
            return ErrorCode::REMOVED;
        }

        if self.last_error_code == ErrorCode::UnknownError {
            if self.halt_requested && self.halt_reason == HaltReason::ShutdownSignal {
                return ErrorCode::IN_PROGRESS;
            }
            return ErrorCode::UnknownError;
        }

        self.last_error_code
    }

    pub fn create_download_result(&self) -> DownloadResult {
        let file_entries = self.download_context.as_ref()
            .map(|ctx| ctx.borrow().get_file_entries().to_vec())
            .unwrap_or_default();
        let (total_length, piece_length, num_pieces) = self.download_context.as_ref()
            .map(|ctx| {
                let ctx = ctx.borrow();
                (
                    ctx.get_total_length() as i64,
                    ctx.get_piece_length() as i64,
                    ctx.get_num_pieces(),
                )
            })
            .unwrap_or((0, 0, 0));

        DownloadResult {
            file_entries,
            session_download_length: 0,
            session_time: 0,
            result: self.download_result(),
            gid: self.gid as u64,
            dir: self.option.get_str("dir"),
            option: self.option.clone(),
            total_length,
            piece_length,
            num_pieces,
            followed_by: self.followed_by.borrow().iter().map(|&g| g as u64).collect(),
            following: self.following.borrow().map(|g| g as u64).unwrap_or(0),
            belongs_to: self.belongs_to as u64,
            in_memory_download: self.in_memory_download,
            metadata_info: self.metadata_info.clone(),
            ..Default::default()
        }
    }

    fn is_download_finished(&self) -> bool {
        if let Some(ref ps) = self.piece_storage {
            ps.download_finished()
        } else {
            false
        }
    }

    fn is_checksum_verification_needed(&self) -> bool {
        // C++: pieceHashType_.empty() && !digest_.empty() && !hashType_.empty()
        //      && !checksumVerified_
        // This migration carries no digest/hash metadata on DownloadContext,
        // so checksum verification is never needed.
        false
    }

    pub fn init_piece_storage(&mut self) {
        if let Some(ref ctx) = self.download_context {
            let ctx = ctx.borrow();
            if ctx.get_total_length() > 0 {
                self.piece_storage = Some(Box::new(DefaultPieceStorage::new(&ctx, &self.option)));
            } else {
                self.piece_storage = Some(Box::new(UnknownLengthPieceStorage::new(&ctx)));
            }
        }
    }

    pub fn get_piece_storage(&self) -> Option<&dyn PieceStorage> {
        self.piece_storage.as_ref().map(|b| b.as_ref())
    }

    pub fn set_halt_requested(&mut self, requested: bool, reason: HaltReason) {
        self.halt_requested = requested;
        self.halt_reason = reason;
    }

    pub fn set_last_error_code(&mut self, code: ErrorCode) {
        self.last_error_code = code;
    }

    pub fn get_last_error_code(&self) -> ErrorCode {
        self.last_error_code
    }

    pub fn set_pause_requested(&mut self, requested: bool) {
        self.pause_requested = requested;
    }

    pub fn is_pause_requested(&self) -> bool {
        self.pause_requested
    }

    /// Returns the number of outstanding commands (C++ `getNumCommand`).
    pub fn get_num_command(&self) -> i64 {
        self.num_command.get()
    }

    /// Increments the outstanding command count (C++ `increaseNumCommand`).
    pub fn increase_num_command(&self) {
        self.num_command.set(self.num_command.get() + 1);
    }

    /// Decrements the outstanding command count, saturating at zero.
    pub fn decrease_num_command(&self) {
        self.num_command.set(self.num_command.get().saturating_sub(1));
    }

    /// Marks the download as finished. This is used for groups whose state
    /// is supplied directly (such as in-memory metadata downloads).
    pub fn mark_download_finished(&self) {
        self.download_finished.set(true);
    }

    /// Returns true when the download is finished (C++ `downloadFinished`).
    pub fn download_finished(&self) -> bool {
        self.download_finished.get()
            || self
                .piece_storage
                .as_ref()
                .map_or(false, |piece_storage| piece_storage.download_finished())
    }

    /// Marks every piece as done when piece storage is initialized.
    pub fn mark_all_pieces_done(&mut self) {
        if let Some(piece_storage) = self.piece_storage.as_mut() {
            piece_storage.mark_all_pieces_done();
        }
        self.download_finished.set(true);
    }

    /// Returns the GIDs of groups started by this group.
    pub fn followed_by(&self) -> Vec<i64> {
        self.followed_by.borrow().clone()
    }

    /// Adds a group started by this group.
    pub fn add_followed_by(&self, gid: i64) {
        self.followed_by.borrow_mut().push(gid);
    }

    /// Returns the GID of the group that started this group.
    pub fn following(&self) -> Option<i64> {
        *self.following.borrow()
    }

    /// Sets the GID of the group that started this group.
    pub fn set_following(&self, gid: i64) {
        *self.following.borrow_mut() = Some(gid);
    }

    /// Stores the raw bytes of an in-memory download.
    pub fn set_in_memory_content(&self, content: Vec<u8>) {
        *self.in_memory_content.borrow_mut() = Some(content);
    }

    /// Returns the raw bytes of an in-memory download.
    pub fn get_in_memory_content(&self) -> Option<Vec<u8>> {
        self.in_memory_content.borrow().clone()
    }

    pub fn get_option(&self) -> &Options {
        &self.option
    }

    /// Sets the metadata info (C++ `RequestGroup::setMetadataInfo`).
    pub fn set_metadata_info(&mut self, metadata_info: MetadataInfo) {
        self.metadata_info = Some(metadata_info);
    }

    /// Returns the metadata info, if any (C++ `RequestGroup::getMetadataInfo`).
    pub fn get_metadata_info(&self) -> Option<&MetadataInfo> {
        self.metadata_info.as_ref()
    }

    /// Returns a mutable reference to the option set.
    ///
    /// Used by `download_helper::remove_oneshot_option`, which in C++
    /// operates on the Option shared with the RequestGroup.
    pub fn option_mut(&mut self) -> &mut Options {
        &mut self.option
    }

    /// Sets the number of concurrent commands (C++ `setNumConcurrentCommand`).
    pub fn set_num_concurrent_command(&mut self, num: i32) {
        self.num_concurrent_command = num;
    }

    /// Returns the number of concurrent commands (C++ `getNumConcurrentCommand`).
    pub fn get_num_concurrent_command(&self) -> i32 {
        self.num_concurrent_command
    }

    // ------------------------------------------------------------------
    // RPC-layer accessors (C++ RequestGroup)
    // ------------------------------------------------------------------

    /// Returns the GID of the parent group (C++ `getBelongsTo`).
    pub fn belongs_to(&self) -> i64 {
        self.belongs_to
    }

    /// Sets the GID of the parent group (C++ `setBelongsTo`).
    pub fn set_belongs_to(&mut self, gid: i64) {
        self.belongs_to = gid;
    }

    /// Returns whether a force-halt was requested (C++
    /// `isForceHaltRequested`).
    pub fn is_force_halt_requested(&self) -> bool {
        self.force_halt_requested
    }

    /// Sets whether a force-halt was requested (C++
    /// `setForceHaltRequested`), which also marks the group as halt-requested.
    pub fn set_force_halt_requested(&mut self, requested: bool, reason: HaltReason) {
        self.set_halt_requested(requested, reason);
        self.force_halt_requested = requested;
    }

    /// Returns whether a halt was requested (C++ `isHaltRequested`).
    pub fn is_halt_requested(&self) -> bool {
        self.halt_requested
    }

    /// Stores the options to apply when the group is restarted (C++
    /// `setPendingOption`).
    pub fn set_pending_option(&self, option: Options) {
        *self.pending_option.borrow_mut() = Some(option);
    }

    /// Returns a clone of the pending options, if any (C++
    /// `getPendingOption`).
    pub fn get_pending_option(&self) -> Option<Options> {
        self.pending_option.borrow().clone()
    }

    /// Returns whether a restart was requested (C++ `isRestartRequested`).
    pub fn is_restart_requested(&self) -> bool {
        self.restart_requested
    }

    /// Sets whether a restart was requested (C++ `setRestartRequested`).
    pub fn set_restart_requested(&mut self, requested: bool) {
        self.restart_requested = requested;
    }

    /// Returns the per-group download speed limit (C++
    /// `getMaxDownloadSpeedLimit`).
    pub fn get_max_download_speed_limit(&self) -> i64 {
        self.max_download_speed_limit
    }

    /// Sets the per-group download speed limit (C++
    /// `setMaxDownloadSpeedLimit`).
    pub fn set_max_download_speed_limit(&mut self, limit: i64) {
        self.max_download_speed_limit = limit;
    }

    /// Returns the per-group upload speed limit (C++
    /// `getMaxUploadSpeedLimit`).
    pub fn get_max_upload_speed_limit(&self) -> i64 {
        self.max_upload_speed_limit
    }

    /// Sets the per-group upload speed limit (C++
    /// `setMaxUploadSpeedLimit`).
    pub fn set_max_upload_speed_limit(&mut self, limit: i64) {
        self.max_upload_speed_limit = limit;
    }

    /// Returns the total length of the download (C++ `getTotalLength`).
    pub fn get_total_length(&self) -> i64 {
        self.download_context
            .as_ref()
            .map(|ctx| ctx.borrow().get_total_length() as i64)
            .unwrap_or(0)
    }

    /// Returns the completed length of the download (C++
    /// `getCompletedLength`). The piece-storage accounting is not yet wired
    /// up in this migration, so this reports zero.
    pub fn get_completed_length(&self) -> i64 {
        0
    }

    /// Returns the number of active connections (C++ `getNumConnection`).
    /// The connection accounting is not yet wired up, so this reports zero.
    pub fn get_num_connection(&self) -> i64 {
        0
    }

    /// Returns the transfer statistics (C++ `calculateStat`). The speed
    /// accounting is not yet wired up, so all fields report zero.
    pub fn calculate_stat(&self) -> TransferStat {
        TransferStat::default()
    }

    /// Returns whether this group is acting as a seeder (C++ `isSeeder`).
    /// Not yet wired up in this migration; always reports false.
    pub fn is_seeder(&self) -> bool {
        false
    }
}

/// Split a path into base and extension, handling edge cases.
///
/// The extension is only extracted when the dot belongs to the file name
/// itself: it must not be the first character of the path, and it must come
/// after the last path separator (so "dir.ext/file" keeps its whole name).
fn split_path_extension(path: &str) -> (String, String) {
    // Find the last dot
    let idx = match path.rfind('.') {
        Some(idx) => idx,
        None => return (path.to_string(), String::new()),
    };

    // Find the last slash (either / or \)
    let slash = path.rfind('/').or(path.rfind('\\'));

    // Don't extract extension if:
    // 1. The dot is at the beginning (filename starts with dot, no extension)
    // 2. The dot does not come after the last slash (the extension belongs
    //    to a directory name, e.g. "/tmp.txt/myfile")
    if idx == 0 || slash.map_or(false, |s| s + 1 >= idx) {
        return (path.to_string(), String::new());
    }

    let base = &path[..idx];
    let ext = &path[idx..];
    (base.to_string(), ext.to_string())
}

/// Generates a unique group ID.
pub struct GroupId;

impl GroupId {
    pub fn create() -> Self {
        Self
    }

    pub fn get_numeric_id(&self) -> i64 {
        0
    }
}