//! Migrated from aria2 `download_helper.h` / `download_helper.cc`.
//!
//! Creates [`RequestGroup`]s from URIs, URI lists, BitTorrent files and
//! Metalink documents. C++ signals failures with exceptions; the Rust port
//! returns `Result<_, String>` instead.
//!
//! Deviations from C++ (all documented at the call sites):
//! - `GroupId::create()` is used for automatic GIDs; the `gid` option is
//!   honored via [`GroupId::import`].
//! - The whole-file digest parsed from the `checksum` option is not set:
//!   this port's `DownloadContext` carries no digest field.
//! - `MetadataInfo` and `setAcceptMetalink(false)` have no Rust
//!   counterpart yet.
//! - The URI shuffle applied to BitTorrent file entries is skipped so that
//!   tests stay deterministic.
//! - `bittorrent::helper::load_from_memory` does not accept aux URIs, so
//!   they are merged into the file entries after loading
//!   ([`append_aux_uris`]).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::bittorrent::bencode;
use crate::bittorrent::helper;
use crate::download_context::DownloadContext;
use crate::file_entry::FileEntry;
use crate::group_id::GroupId;
use crate::metalink::Metalink2RequestGroup;
use crate::option::Options;
use crate::option::{PREF_DIR, PREF_ENABLE_RPC, PREF_MAX_CONNECTION_PER_SERVER, PREF_OUT, PREF_PIECE_LENGTH};
use crate::paramed_string;
use crate::protocol_detector::ProtocolDetector;
use crate::request_group::RequestGroup;
use crate::uri_list_parser::UriListParser;
use crate::util;

const PREF_SPLIT: &str = "split";
const PREF_FORCE_SEQUENTIAL: &str = "force-sequential";
const PREF_PARAMETERIZED_URI: &str = "parameterized-uri";
const PREF_INPUT_FILE: &str = "input-file";
const PREF_GID: &str = "gid";
const PREF_PAUSE: &str = "pause";
const PREF_CHECKSUM: &str = "checksum";
const PREF_SELECT_FILE: &str = "select-file";
const PREF_INDEX_OUT: &str = "index-out";
const PREF_METALINK_FILE: &str = "metalink-file";
const PREF_METALINK_BASE_URI: &str = "metalink-base-uri";
const PREF_TORRENT_FILE: &str = "torrent-file";

/// Piece length used for magnet metadata downloads (C++ `METADATA_PIECE_SIZE`,
/// 16_k in BtConstants.h).
const METADATA_PIECE_SIZE: u64 = 16 * 1024;

/// Fallback GID source if the (practically unexhausted) random GID pool
/// ever runs dry; mirrors the monotonic counter used elsewhere in this port.
static FALLBACK_GID: AtomicI64 = AtomicI64::new(0);

/// The preferences that C++ `OptionHandlerFactory` registers with
/// `setInitialOption(true)`. In `create_request_group_from_uri_list_parser`
/// these are the per-download options re-applied from a URI-list entry onto
/// the copied option set.
const INITIAL_OPTION_PREFS: &[&str] = &[
    "all-proxy",
    "all-proxy-passwd",
    "all-proxy-user",
    "allow-overwrite",
    "allow-piece-length-change",
    "always-resume",
    "async-dns",
    "auto-file-renaming",
    "bt-enable-hook-after-hash-check",
    "bt-enable-lpd",
    "bt-exclude-tracker",
    "bt-external-ip",
    "bt-force-encryption",
    "bt-hash-check-seed",
    "bt-load-saved-metadata",
    "bt-max-peers",
    "bt-metadata-only",
    "bt-min-crypto-level",
    "bt-prioritize-piece",
    "bt-remove-unselected-file",
    "bt-request-peer-speed-limit",
    "bt-require-crypto",
    "bt-save-metadata",
    "bt-seed-unverified",
    "bt-stop-timeout",
    "bt-tracker",
    "bt-tracker-connect-timeout",
    "bt-tracker-interval",
    "bt-tracker-timeout",
    "check-integrity",
    "checksum",
    "conditional-get",
    "connect-timeout",
    "content-disposition-default-utf8",
    "continue",
    "dir",
    "dry-run",
    "enable-async-dns6",
    "enable-http-keep-alive",
    "enable-http-pipelining",
    "enable-mmap",
    "enable-peer-exchange",
    "file-allocation",
    "follow-metalink",
    "follow-torrent",
    "force-save",
    "ftp-passwd",
    "ftp-pasv",
    "ftp-proxy",
    "ftp-proxy-passwd",
    "ftp-proxy-user",
    "ftp-reuse-connection",
    "ftp-type",
    "ftp-user",
    "gid",
    "hash-check-only",
    "header",
    "http-accept-gzip",
    "http-auth-challenge",
    "http-no-cache",
    "http-passwd",
    "http-proxy",
    "http-proxy-passwd",
    "http-proxy-user",
    "http-user",
    "https-proxy",
    "https-proxy-passwd",
    "https-proxy-user",
    "index-out",
    "lowest-speed-limit",
    PREF_MAX_CONNECTION_PER_SERVER,
    "max-download-limit",
    "max-file-not-found",
    "max-mmap-limit",
    "max-resume-failure-tries",
    "max-tries",
    "max-upload-limit",
    "metalink-base-uri",
    "metalink-enable-unique-protocol",
    "metalink-language",
    "metalink-location",
    "metalink-os",
    "metalink-preferred-protocol",
    "metalink-version",
    "min-split-size",
    "no-file-allocation-limit",
    "no-netrc",
    "no-proxy",
    "no-want-digest-header",
    "out",
    "parameterized-uri",
    "pause",
    "pause-metadata",
    "piece-length",
    "proxy-method",
    "realtime-chunk-checksum",
    "referer",
    "remote-time",
    "remove-control-file",
    "retry-wait",
    "reuse-uri",
    "rpc-save-upload-metadata",
    "save-not-found",
    "seed-ratio",
    "seed-time",
    "select-file",
    "split",
    "ssh-host-key-md",
    "stream-piece-selector",
    "timeout",
    "uri-selector",
    "use-head",
    "user-agent",
];

/// Mirrors the anonymous-namespace `unfoldURI`: expands every parametrized
/// URI into all of its combinations, appending them to `result`.
fn unfold_uri(result: &mut Vec<String>, args: &[String]) -> Result<(), String> {
    for arg in args {
        result.extend(
            paramed_string::expand(arg)
                .map_err(|e| e.message)?,
        );
    }
    Ok(())
}

/// Mirrors the anonymous-namespace `splitURI`: replicates the input URIs so
/// that the result holds roughly `num_split` entries:
///
/// - `num_uris >= num_split`: all URIs are appended once.
/// - otherwise `num = min(num_split / num_uris, max_iter)` full copies are
///   appended, and if `num < max_iter` the first `num_split % num_uris`
///   URIs are appended as well.
fn split_uri(result: &mut Vec<String>, uris: &[&str], num_split: usize, max_iter: usize) {
    let num_uris = uris.len();
    if num_uris >= num_split {
        for uri in uris {
            result.push(uri.to_string());
        }
    } else if num_uris > 0 {
        let num = std::cmp::min(num_split / num_uris, max_iter);
        for _ in 0..num {
            for uri in uris {
                result.push(uri.to_string());
            }
        }
        if num < max_iter {
            for uri in &uris[..num_split % num_uris] {
                result.push(uri.to_string());
            }
        }
    }
}

/// Mirrors the anonymous-namespace `getGID`: imports the `gid` option when
/// defined, otherwise creates a new group ID.
fn get_gid(option: &Options) -> Result<i64, String> {
    if option.defined(PREF_GID) {
        let gid_str = option.get_str(PREF_GID);
        let n = GroupId::to_numeric_id(&gid_str)
            .map_err(|_| format!("{} is invalid for GID.", gid_str))?;
        GroupId::import(n)
            .map(|g| g.get_numeric_id() as i64)
            .ok_or_else(|| format!("GID {} is not unique.", gid_str))
    } else {
        match GroupId::create() {
            Some(g) => Ok(g.get_numeric_id() as i64),
            None => Ok(FALLBACK_GID.fetch_add(1, Ordering::Relaxed)),
        }
    }
}

/// Mirrors the anonymous-namespace `createRequestGroup`: builds a single
/// RequestGroup downloading `uris` into one file (named after the `out`
/// option when `use_out_option` is set).
fn create_request_group(
    option_template: &Options,
    uris: &[String],
    use_out_option: bool,
) -> Result<RequestGroup, String> {
    let option = option_template.clone();
    let gid = get_gid(&option)?;
    let mut rg = RequestGroup::new(gid, option.clone());
    let piece_length = option.get_as_int(PREF_PIECE_LENGTH).max(0) as u64;
    let out = if use_out_option && !option.blank(PREF_OUT) {
        util::apply_dir(&option.get_str(PREF_DIR), &option.get_str(PREF_OUT))
    } else {
        String::new()
    };
    let mut dctx = DownloadContext::with_params(piece_length, 0, &out);
    // The C++ 3-argument DownloadContext constructor always creates a first
    // FileEntry, even when the path is empty.
    if dctx.get_file_entries().is_empty() {
        dctx.set_file_entries(vec![FileEntry::new("", 0, 0)]);
    }
    if let Some(fe) = dctx.get_first_file_entry_mut() {
        fe.set_uris(uris);
        fe.set_max_connection_per_server(option.get_as_int(PREF_MAX_CONNECTION_PER_SERVER));
    }
    // C++ parses the checksum option ("hashtype=hexdigest") into a
    // whole-file digest here; this port's DownloadContext carries no digest
    // field, so the preference is ignored.
    let _ = option.get_str(PREF_CHECKSUM);
    rg.set_download_context(Rc::new(RefCell::new(dctx)));

    if option.get_as_bool(PREF_ENABLE_RPC) {
        rg.set_pause_requested(option.get_as_bool(PREF_PAUSE));
    }

    remove_oneshot_option(&mut rg);
    Ok(rg)
}

/// Mirrors `removeOneshotOption`: the `pause` and `gid` options are
/// one-shot and removed once the group has been created. In C++ the
/// RequestGroup shares its Option with the caller, so the removal is
/// visible through the group; here they are removed from the group's own
/// option set.
pub fn remove_oneshot_option(rg: &mut RequestGroup) {
    rg.option_mut().remove(PREF_PAUSE);
    rg.option_mut().remove(PREF_GID);
}

/// Mirrors the anonymous-namespace `createBtRequestGroup`: loads the
/// bencoded torrent from `torrent_content` into a new DownloadContext,
/// attaches the aux URIs, adjusts the announce list, applies the
/// select-file/index-out options and wraps everything in a RequestGroup.
fn create_bt_request_group(
    _meta_info_uri: &str,
    option_template: &Options,
    aux_uris: &[String],
    torrent_content: &[u8],
    adjust_announce_uri: bool,
) -> Result<RequestGroup, String> {
    let option = option_template.clone();
    let gid = get_gid(&option)?;
    let mut rg = RequestGroup::new(gid, option.clone());
    let mut dctx = DownloadContext::new(0, 0);
    // C++ passes defaultName = metaInfoUri (used only when the torrent has
    // no name of its own) and no override name. The Rust loader only
    // exposes the override-name parameter, so nameless torrents fall back
    // to an empty default name here.
    helper::load_from_memory(torrent_content, &mut dctx, &option, None)?;
    append_aux_uris(&mut dctx, aux_uris);
    // C++ shuffles the remaining URIs of every file entry here; skipped so
    // that tests remain deterministic.
    // C++ attaches a MetadataInfo (gid + metaInfoUri) here; not migrated.
    if adjust_announce_uri {
        if let Some(attrs) = dctx.get_torrent_attrs_mut() {
            helper::adjust_announce_uri(attrs, &option);
        }
    }
    let mut sgl = util::parse_int_segments(&option.get_str(PREF_SELECT_FILE))?;
    sgl.normalize_i32();
    dctx.set_file_filter(&sgl);
    let index_paths = util::create_index_paths(&option.get_str(PREF_INDEX_OUT))?;
    for (index, path) in index_paths {
        dctx.set_file_path_with_index(index, &util::apply_dir(&option.get_str(PREF_DIR), &path));
    }
    rg.set_download_context(Rc::new(RefCell::new(dctx)));
    // C++ calls dctx->setAcceptMetalink(false) here; this port's
    // DownloadContext has no accept-metalink flag.

    if option.get_as_bool(PREF_ENABLE_RPC) {
        rg.set_pause_requested(option.get_as_bool(PREF_PAUSE));
    }

    remove_oneshot_option(&mut rg);
    Ok(rg)
}

/// Merges the aux URIs into the file entries of a loaded torrent.
///
/// C++ `processRootDictionary` appends the aux URIs to the torrent's
/// url-list, sorts and deduplicates the merged list, and rebuilds every
/// file entry's URIs from it (see `createUri` and the single-file branch of
/// `extractFileEntries`). The Rust `bittorrent::helper::load_from_memory`
/// does not accept aux URIs, so the merge happens here after loading.
///
/// Note: C++ derives the URI suffix from the percent-encoded path
/// (`pePath`); for ASCII names this is identical to the entry's original
/// name, which is what this port uses.
fn append_aux_uris(dctx: &mut DownloadContext, aux_uris: &[String]) {
    if aux_uris.is_empty() {
        return;
    }
    let attrs = match dctx.get_torrent_attrs() {
        Some(attrs) => attrs.clone(),
        None => return,
    };
    let mut url_list = attrs.url_list.clone();
    url_list.extend_from_slice(aux_uris);
    url_list.sort();
    url_list.dedup();
    let multi = attrs.mode == helper::BT_FILE_MODE_MULTI;
    for entry in dctx.get_file_entries_mut() {
        let mut new_uris: Vec<String> = Vec::new();
        if multi {
            let path = entry.get_original_name();
            for base in &url_list {
                if base.is_empty() || base.ends_with('/') {
                    new_uris.push(format!("{}{}", base, path));
                } else {
                    new_uris.push(format!("{}/{}", base, path));
                }
            }
        } else {
            let name = entry.get_original_name();
            for base in &url_list {
                if !base.is_empty() && base.ends_with('/') {
                    new_uris.push(format!("{}{}", base, util::percent_encode(&name)));
                } else {
                    new_uris.push(base.clone());
                }
            }
        }
        // C++ processRootDictionary rebuilds each entry's URI list from the
        // merged url-list (torrent url-list + auxUris), so the loader's
        // original list is replaced rather than extended.
        entry.set_remaining_uris(new_uris);
    }
}

/// Mirrors the anonymous-namespace `createBtMagnetRequestGroup` (simplified:
/// the `bt-load-saved-metadata` fallback and the in-memory disk-writer /
/// post-download-handler wiring are not migrated; the group is flagged as
/// an in-memory download instead).
fn create_bt_magnet_request_group(
    magnet_link: &str,
    option_template: &Options,
) -> Result<RequestGroup, String> {
    let mut dctx = DownloadContext::new(0, METADATA_PIECE_SIZE);
    let mut attrs = helper::parse_magnet(magnet_link)?;
    let option = option_template.clone();
    helper::adjust_announce_uri(&mut attrs, &option);
    dctx.set_torrent_attrs(attrs);
    // torrentAttrs->name may contain "/", but we use basename of
    // FileEntry::getPath() to print out in-memory download entry.
    // Since "/" is treated as separator, we replace it with "-".
    let name = dctx
        .get_torrent_attrs()
        .map(|attrs| attrs.name.clone())
        .unwrap_or_default();
    let path = util::replace(&name, "/", "-");
    dctx.set_file_entries(vec![FileEntry::new(&path, 0, 0)]);

    let mut rg = RequestGroup::new(get_gid(&option)?, option.clone());
    rg.set_download_context(Rc::new(RefCell::new(dctx)));
    rg.mark_in_memory_download();

    if option.get_as_bool(PREF_ENABLE_RPC) {
        rg.set_pause_requested(option.get_as_bool(PREF_PAUSE));
    }

    remove_oneshot_option(&mut rg);
    Ok(rg)
}

/// Creates the RequestGroup for a BitTorrent download (C++
/// `createRequestGroupForBitTorrent`; the two C++ overloads taking
/// torrentData / a parsed ValueBase are folded into one function: an empty
/// `torrent_data` means "read the file at `meta_info_uri`").
///
/// The `-Z` (force-sequential) option is ignored here.
pub fn create_request_group_for_bit_torrent(
    result: &mut Vec<RequestGroup>,
    option: &Options,
    uris: &[String],
    meta_info_uri: &str,
    torrent_data: &[u8],
    adjust_announce_uri: bool,
) -> Result<(), String> {
    let content: Vec<u8> = if torrent_data.is_empty() {
        std::fs::read(meta_info_uri).map_err(|_| "Bencode decoding failed".to_string())?
    } else {
        torrent_data.to_vec()
    };
    // C++ parses the bencode document here and reports any failure as
    // "Bencode decoding failed"; the helper parses it again from the raw
    // bytes below.
    bencode::decode(&content).map_err(|_| "Bencode decoding failed".to_string())?;

    let mut nargs = Vec::new();
    if option.get_str(PREF_PARAMETERIZED_URI) == "true" {
        unfold_uri(&mut nargs, uris)?;
    } else {
        nargs.extend_from_slice(uris);
    }
    // we ignore -Z option here
    let num_split = option.get_as_int(PREF_SPLIT);
    let mut rg = create_bt_request_group(meta_info_uri, option, &nargs, &content, adjust_announce_uri)?;
    rg.set_num_concurrent_command(num_split);
    result.push(rg);
    Ok(())
}

/// Creates the RequestGroups for a Metalink document (C++
/// `createRequestGroupForMetalink`). An empty `metalink_data` means the
/// document is read from the `metalink-file` option.
pub fn create_request_group_for_metalink(
    result: &mut Vec<RequestGroup>,
    option: &Options,
    metalink_data: &[u8],
) -> Result<(), crate::metalink::state_machine::MetalinkError> {
    if metalink_data.is_empty() {
        Metalink2RequestGroup::new().generate_with_base_uri(
            result,
            &option.get_str(PREF_METALINK_FILE),
            option,
            &option.get_str(PREF_METALINK_BASE_URI),
        )
    } else {
        Metalink2RequestGroup::new().generate_from_stream(
            result,
            metalink_data,
            option,
            &option.get_str(PREF_METALINK_BASE_URI),
        )
    }
}

/// Mirrors the anonymous-namespace `AccRequestGroup` functor: dispatches a
/// single URI to the appropriate group factory (stream protocols, magnet
/// links, local torrent files, local Metalink files).
struct AccRequestGroup<'a> {
    request_groups: &'a mut Vec<RequestGroup>,
    option: Options,
    ignore_local_path: bool,
    throw_on_error: bool,
}

impl<'a> AccRequestGroup<'a> {
    /// C++ `operator()`.
    fn operator(&mut self, uri: &str) -> Result<(), String> {
        let detector = ProtocolDetector::new();
        if detector.is_stream_protocol(uri) {
            let num_iter = self.option.get_as_int(PREF_MAX_CONNECTION_PER_SERVER).max(0) as usize;
            let num_split = self.option.get_as_int(PREF_SPLIT).max(0) as usize;
            let num = std::cmp::min(num_iter, num_split);
            let stream_uris: Vec<String> = vec![uri.to_string(); num];
            let mut rg = create_request_group(&self.option, &stream_uris, false)?;
            rg.set_num_concurrent_command(self.option.get_as_int(PREF_SPLIT));
            self.request_groups.push(rg);
            Ok(())
        } else if detector.guess_torrent_magnet(uri) {
            let rg = create_bt_magnet_request_group(uri, &self.option)?;
            self.request_groups.push(rg);
            Ok(())
        } else if !self.ignore_local_path && detector.guess_torrent_file(uri) {
            // error occurred while parsing torrent file: rethrow when
            // throwOnError is set, otherwise ignore (C++ logs and continues).
            match Self::parse_torrent_file(uri).and_then(|content| {
                create_bt_request_group(uri, &self.option, &[], &content, true)
            }) {
                Ok(rg) => {
                    self.request_groups.push(rg);
                    Ok(())
                }
                Err(e) => self.handle_error(e),
            }
        } else if !self.ignore_local_path && detector.guess_metalink_file(uri) {
            // error occurred while parsing metalink file: rethrow when
            // throwOnError is set, otherwise ignore (C++ logs and continues).
            match Metalink2RequestGroup::new().generate_with_base_uri(
                self.request_groups,
                uri,
                &self.option,
                &self.option.get_str(PREF_METALINK_BASE_URI),
           ) {
                Ok(()) => Ok(()),
                Err(e) => self.handle_error(e.to_string()),
            }
        } else {
            self.handle_error(format!(
                "Unrecognized URI or unsupported protocol: {}",
                uri
            ))
        }
    }

    /// C++ `throwOnError ? throw : A2_LOG_*`.
    fn handle_error(&self, e: String) -> Result<(), String> {
        if self.throw_on_error {
            Err(e)
        } else {
            Ok(())
        }
    }

    /// Reads and bencode-validates the torrent file at `uri`.
    fn parse_torrent_file(uri: &str) -> Result<Vec<u8>, String> {
        let content =
            std::fs::read(uri).map_err(|_| "Bencode decoding failed".to_string())?;
        bencode::decode(&content)
            .map_err(|_| "Bencode decoding failed".to_string())?;
        Ok(content)
    }
}

/// Creates RequestGroups for `uris` (C++ `createRequestGroupForUri`).
///
/// With `force-sequential` (and `ignore_force_sequential` false) one group
/// is created per URI; otherwise the stream-protocol URIs are combined into
/// a single group (with URIs replicated by `split_uri`) and the remaining
/// URIs (local Metalink/torrent files, magnets) are processed individually.
pub fn create_request_group_for_uri(
    result: &mut Vec<RequestGroup>,
    option: &Options,
    uris: &[String],
    ignore_force_sequential: bool,
    ignore_local_path: bool,
    throw_on_error: bool,
) -> Result<(), String> {
    let mut nargs = Vec::new();
    if option.get_str(PREF_PARAMETERIZED_URI) == "true" {
        unfold_uri(&mut nargs, uris)?;
    } else {
        nargs.extend_from_slice(uris);
    }
    if !ignore_force_sequential && option.get_str(PREF_FORCE_SEQUENTIAL) == "true" {
        let mut acc = AccRequestGroup {
            request_groups: result,
            option: option.clone(),
            ignore_local_path,
            throw_on_error,
        };
        for uri in &nargs {
            acc.operator(uri)?;
        }
        return Ok(());
    }
    // Let's process http/ftp protocols first (std::stable_partition keeps
    // the relative order inside each part).
    let detector = ProtocolDetector::new();
    let (stream_uris, rest): (Vec<&String>, Vec<&String>) =
        nargs.iter().partition(|uri| detector.is_stream_protocol(uri));
    if !stream_uris.is_empty() {
        let num_iter = option.get_as_int(PREF_MAX_CONNECTION_PER_SERVER).max(0) as usize;
        let num_split = option.get_as_int(PREF_SPLIT).max(0) as usize;
        let mut split_uris: Vec<String> = Vec::new();
        let refs: Vec<&str> = stream_uris.iter().map(|s| s.as_str()).collect();
        split_uri(&mut split_uris, &refs, num_split, num_iter);
        match create_request_group(option, &split_uris, true) {
            Ok(mut rg) => {
                rg.set_num_concurrent_command(option.get_as_int(PREF_SPLIT));
                result.push(rg);
            }
            Err(e) => {
                if throw_on_error {
                    return Err(e);
                }
                // C++ logs the exception and continues.
            }
        }
    }
    // process remaining URIs(local metalink, BitTorrent files)
    let mut acc = AccRequestGroup {
        request_groups: result,
        option: option.clone(),
        ignore_local_path,
        throw_on_error,
    };
    for uri in rest {
        acc.operator(uri)?;
    }
    Ok(())
}

/// Mirrors `createRequestGroupFromUriListParser`: consumes one entry from
/// the URI list, builds its RequestGroups and returns true when at least
/// one group was created.
pub fn create_request_group_from_uri_list_parser(
    result: &mut Vec<RequestGroup>,
    option: &Options,
    uri_list_parser: &mut UriListParser,
) -> Result<bool, String> {
    // Since result already contains some entries, we cache the size of it.
    // Later, we use this value to determine RequestGroup is actually created.
    let num = result.len();
    while uri_list_parser.has_next() {
        let mut uris = Vec::new();
        let mut temp_option = Options::new();
        uri_list_parser.parse_next(&mut uris, &mut temp_option);
        if uris.is_empty() {
            continue;
        }
        let mut request_option = option.clone();
        request_option.remove(PREF_OUT);
        // Re-apply the per-download "initial options" from the entry.
        for pref in INITIAL_OPTION_PREFS {
            if temp_option.defined(pref) {
                request_option.put(pref, &temp_option.get_str(pref));
            }
        }
        // This does not throw exception because throwOnError = false.
        create_request_group_for_uri(result, &request_option, &uris, false, false, false)?;
        if num < result.len() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Mirrors `openUriListParser`.
fn open_uri_list_parser(filename: &str) -> Result<UriListParser, String> {
    let path = std::path::Path::new(filename);
    if !path.exists() || path.is_dir() {
        return Err(format!(
            "Failed to open the file {}, cause: File not found or it is a directory",
            filename
        ));
    }
    Ok(UriListParser::new(filename))
}

/// Creates RequestGroups for all entries of the URI list given by the
/// `input-file` option (C++ `createRequestGroupForUriList`).
pub fn create_request_group_for_uri_list(
    result: &mut Vec<RequestGroup>,
    option: &Options,
) -> Result<(), String> {
    let mut uri_list_parser = open_uri_list_parser(&option.get_str(PREF_INPUT_FILE))?;
    while create_request_group_from_uri_list_parser(result, option, &mut uri_list_parser)? {}
    Ok(())
}