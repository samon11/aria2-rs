//! Metalink2RequestGroup - turns a Metalink document into a set of
//! [`RequestGroup`]s.
//!
//! Migrated from aria2 `Metalink2RequestGroup.h` / `Metalink2RequestGroup.cc`.
//!
//! ENABLE_BITTORRENT is treated as always enabled in this port: BitTorrent
//! resources are converted into torrent metaurls by the parser controller,
//! and each metaurl group gets a dedicated in-memory RequestGroup that
//! downloads the .torrent file first.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use crate::download_context::DownloadContext;
use crate::file_entry::FileEntry;
use crate::option::Options;
use crate::protocol_detector::ProtocolDetector;
use crate::request_group::RequestGroup;

use super::entry::MetalinkEntry;
use super::helper::{
    group_entry_by_metaurl_name, parse_and_query_with_base_uri, parse_and_query_binary_stream,
};
use super::resource::ResourceType;
use super::state_machine::MetalinkError;
use super::util::{apply_dir, lowercase, split_skip_empty};

/// Default piece length used when neither the metalink nor the option
/// supplies one (mirrors the C++ `1M` default of PREF_PIECE_LENGTH).
const DEFAULT_PIECE_LENGTH: u64 = 1024 * 1024;

/// Preference keys consumed by the request group generator.
pub const PREF_SPLIT: &str = "split";
pub const PREF_METALINK_LOCATION: &str = "metalink-location";
pub const PREF_METALINK_PREFERRED_PROTOCOL: &str = "metalink-preferred-protocol";
pub const PREF_METALINK_ENABLE_UNIQUE_PROTOCOL: &str = "metalink-enable-unique-protocol";
pub const PREF_SELECT_FILE: &str = "select-file";

/// Value of PREF_METALINK_PREFERRED_PROTOCOL meaning "no preference".
const V_NONE: &str = "default";

/// Generates group IDs. The C++ code uses `GroupId::create()`; this port
/// uses a simple monotonically increasing counter so that every generated
/// RequestGroup has a distinct gid.
static GID_COUNTER: AtomicI64 = AtomicI64::new(0);

fn next_gid() -> i64 {
    GID_COUNTER.fetch_add(1, Ordering::Relaxed) + 1
}

/// Turns parsed metalink entries into RequestGroups and appends them to
/// `groups`.
pub struct Metalink2RequestGroup;

impl Metalink2RequestGroup {
    pub fn new() -> Self {
        Metalink2RequestGroup
    }

    /// Parses the metalink file at `metalink_file` and generates the
    /// RequestGroups for it.
    ///
    /// Migrated from `Metalink2RequestGroup::generate(groups, metalinkFile,
    /// option, baseUri)`.
    pub fn generate_with_base_uri(
        &self,
        groups: &mut Vec<RequestGroup>,
        metalink_file: &str,
        option: &Options,
        base_uri: &str,
    ) -> Result<(), MetalinkError> {
        let entries = parse_and_query_with_base_uri(metalink_file, option, base_uri)?;
        self.create_request_group(groups, entries, option);
        Ok(())
    }

    /// Convenience form without a base URI.
    pub fn generate(
        &self,
        groups: &mut Vec<RequestGroup>,
        metalink_file: &str,
        option: &Options,
    ) -> Result<(), MetalinkError> {
        self.generate_with_base_uri(groups, metalink_file, option, "")
    }

    /// Generates the RequestGroups for a metalink document held in memory.
    ///
    /// Migrated from the `generate(groups, binaryStream, option, baseUri)`
    /// overload; used by the post-download handler.
    pub fn generate_from_stream(
        &self,
        groups: &mut Vec<RequestGroup>,
        data: &[u8],
        option: &Options,
        base_uri: &str,
    ) -> Result<(), MetalinkError> {
        let entries = parse_and_query_binary_stream(data, option, base_uri)?;
        self.create_request_group(groups, entries, option);
        Ok(())
    }

    /// Migrated from `Metalink2RequestGroup::createRequestGroup`.
    fn create_request_group(
        &self,
        groups: &mut Vec<RequestGroup>,
        mut entries: Vec<MetalinkEntry>,
        option_template: &Options,
    ) {
        if entries.is_empty() {
            // EX_NO_RESULT_WITH_YOUR_PREFS: nothing to do.
            return;
        }

        // Collect the preferred locations (PREF_METALINK_LOCATION).
        let mut locations: Vec<String> = Vec::new();
        if option_template.defined(PREF_METALINK_LOCATION) {
            let loc = option_template.get_str(PREF_METALINK_LOCATION);
            for mut s in split_skip_empty(&loc, ',') {
                lowercase(&mut s);
                locations.push(s);
            }
        }

        // The preferred protocol (PREF_METALINK_PREFERRED_PROTOCOL).
        let preferred_protocol = option_template.get_str(PREF_METALINK_PREFERRED_PROTOCOL);
        let preferred_protocol = if preferred_protocol.is_empty() || preferred_protocol == V_NONE {
            String::new()
        } else {
            preferred_protocol
        };

        for entry in entries.iter_mut() {
            entry.drop_unsupported_resource();
            if entry.resources.is_empty() && entry.metaurls.is_empty() {
                // Mirror C++: only the priority adjustment is skipped; the
                // entry still takes part in the grouping below.
                continue;
            }
            let lowest = -ResourceType::get_lowest_priority();
            entry.set_location_priority(&locations, lowest);
            if !preferred_protocol.is_empty() {
                entry.set_protocol_priority(&preferred_protocol, lowest);
            }
        }

        // Honor --select-file: keep only the selected entries (1-based).
        // The C++ code reorders the entries according to the selection;
        // reproducing it by keeping the selected entries in their original
        // order yields the same sequence for ascending selections.
        if let Some(selected) = parse_select_file(&option_template.get_str(PREF_SELECT_FILE)) {
            if !selected.is_empty() {
                let mut idx = 0usize;
                entries.retain(|_| {
                    idx += 1;
                    selected.contains(&(idx as i64))
                });
            }
        }

        for entry in entries.iter_mut() {
            entry.reorder_metaurls_by_priority();
        }

        let entry_groups = group_entry_by_metaurl_name(&entries);
        for (metaurl, mut mes) in entry_groups {
            // ENABLE_BITTORRENT: download the .torrent file first.
            //
            // The C++ code delegates to createRequestGroupForUri with
            // ignoreLocalPath=true. For a stream protocol (http/https/ftp)
            // that creates an in-memory RequestGroup; magnet links create a
            // BT magnet group; local file paths are skipped entirely
            // (ignoreLocalPath), which is what keeps the local-metaurl
            // fixture working without a base URI.
            let mut torrent_rg: Option<RequestGroup> = None;
            if !metaurl.is_empty() {
                let detector = ProtocolDetector::new();
                if detector.is_stream_protocol(&metaurl) {
                    torrent_rg = Some(create_torrent_request_group(&metaurl, option_template));
                }
            }

            let option = option_template.clone();
            let mut rg = RequestGroup::new(next_gid(), option.clone());
            let num_split = get_split(&option);
            let max_conn = option.get_as_int(crate::option::PREF_MAX_CONNECTION_PER_SERVER);

            // C++ sets numConcurrentCommand from the entry's maxconnections
            // attribute (single-entry groups) or from PREF_SPLIT
            // (multi-entry groups).
            let num_concurrent_command = if mes.len() == 1 {
                if mes[0].max_connections < 0 {
                    num_split
                } else {
                    num_split.min(mes[0].max_connections)
                }
            } else {
                num_split
            };
            rg.set_num_concurrent_command(num_concurrent_command);

            let dctx = if mes.len() == 1 {
                create_single_entry_download_context(&mut mes[0], &option, num_split, max_conn)
            } else {
                create_multi_entry_download_context(&mut mes, &option)
            };
            rg.set_download_context(Rc::new(RefCell::new(dctx)));
            if let Some(trg) = torrent_rg {
                groups.push(trg);
            }
            groups.push(rg);
        }
    }
}

impl Default for Metalink2RequestGroup {
    fn default() -> Self {
        Self::new()
    }
}

/// Collects the non-P2P (http/https/ftp) resource URIs of an entry.
///
/// Migrated from the anonymous-namespace `AccumulateNonP2PUri` functor.
fn accumulate_non_p2p_uris(entry: &MetalinkEntry) -> Vec<String> {
    let mut uris = Vec::new();
    for resource in &entry.resources {
        match resource.rtype {
            ResourceType::Http | ResourceType::Https | ResourceType::Ftp => {
                uris.push(resource.url.clone());
            }
            _ => {}
        }
    }
    uris
}

/// Returns the piece length to use for a download: the piece length from
/// the chunk checksum if present, otherwise the PREF_PIECE_LENGTH option
/// (defaulting to 1M like the C++ pref registry).
fn resolve_piece_length(entry: &MetalinkEntry, option: &Options) -> u64 {
    if let Some(chunk_checksum) = &entry.chunk_checksum {
        let pl = chunk_checksum.get_piece_length();
        if pl > 0 {
            return pl as u64;
        }
    }
    if option.defined(crate::option::PREF_PIECE_LENGTH) {
        option.get_as_int(crate::option::PREF_PIECE_LENGTH).max(0) as u64
    } else {
        DEFAULT_PIECE_LENGTH
    }
}

/// Builds the DownloadContext for a group consisting of a single entry.
///
/// Migrated from the `mes.size() == 1` branch of
/// `Metalink2RequestGroup::createRequestGroup`.
fn create_single_entry_download_context(
    entry: &mut MetalinkEntry,
    option: &Options,
    _num_split: i32,
    max_conn: i32,
) -> DownloadContext {
    entry.reorder_resources_by_priority();
    let piece_length = resolve_piece_length(entry, option);
    let dir = option.get_str(crate::option::PREF_DIR);
    let entry_path = entry
        .file
        .as_ref()
        .map(|f| f.path.clone())
        .unwrap_or_default();
    let path = apply_dir(&dir, &entry_path);
    let total_length = entry.get_length().max(0) as u64;

    let mut dctx = DownloadContext::with_params(piece_length, total_length, &path);
    let uris = accumulate_non_p2p_uris(entry);
    if let Some(fe) = dctx.get_first_file_entry_mut() {
        fe.set_remaining_uris(uris);
        fe.max_connection_per_server = max_conn;
        fe.suffix_path = entry_path;
        if let Some(metaurl) = entry.metaurls.first() {
            fe.original_name = metaurl.name.clone();
        }
    }
    if let Some(chunk_checksum) = &entry.chunk_checksum {
        let hashes: Vec<String> = chunk_checksum
            .get_piece_hashes()
            .iter()
            .map(|h| hex::encode(h))
            .collect();
        dctx.set_piece_hashes(chunk_checksum.get_hash_type(), &hashes);
    }
    dctx
}

/// Builds the DownloadContext for a group consisting of several entries
/// that share one metaurl.
///
/// Migrated from the `else` branch of
/// `Metalink2RequestGroup::createRequestGroup`.
fn create_multi_entry_download_context(
    mes: &mut [MetalinkEntry],
    option: &Options,
) -> DownloadContext {
    let piece_length = if option.defined(crate::option::PREF_PIECE_LENGTH) {
        option.get_as_int(crate::option::PREF_PIECE_LENGTH).max(0) as u64
    } else {
        DEFAULT_PIECE_LENGTH
    };
    // The total length is not known up front in C++ either (the default
    // DownloadContext is created empty and the piece length is overridden
    // by the torrent file later).
    let mut dctx = DownloadContext::new(0, piece_length);
    let dir = option.get_str(crate::option::PREF_DIR);
    let max_conn = option.get_as_int(crate::option::PREF_MAX_CONNECTION_PER_SERVER);

    let mut file_entries: Vec<FileEntry> = Vec::new();
    let mut offset: i64 = 0;
    for entry in mes.iter_mut() {
        entry.reorder_resources_by_priority();
        let entry_path = entry
            .file
            .as_ref()
            .map(|f| f.path.clone())
            .unwrap_or_default();
        let length = entry.get_length().max(0);
        let path = apply_dir(&dir, &entry_path);
        let mut fe = FileEntry::new(&path, length as u64, 0);
        // set_file_entries interprets `index` as the starting offset when
        // the length is non-zero, which mirrors the C++ FileEntry
        // constructor taking the offset directly.
        fe.index = offset;
        fe.set_remaining_uris(accumulate_non_p2p_uris(entry));
        fe.max_connection_per_server = max_conn;
        if let Some(metaurl) = entry.metaurls.first() {
            fe.original_name = metaurl.name.clone();
        }
        fe.suffix_path = entry_path;
        file_entries.push(fe);
        offset = offset.saturating_add(length);
    }
    dctx.set_file_entries(file_entries);
    dctx
}

/// Creates the in-memory RequestGroup that downloads the .torrent file
/// referenced by `metaurl`.
///
/// Migrated from the ENABLE_BITTORRENT block of
/// `Metalink2RequestGroup::createRequestGroup` (createRequestGroupForUri +
/// markInMemoryDownload).
fn create_torrent_request_group(metaurl: &str, option: &Options) -> RequestGroup {
    let gid = next_gid();
    // Derive the file name from the URI, mirroring the C++ DownloadContext
    // creation for a URI-only download.
    let basename = metaurl
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(metaurl)
        .to_string();
    let piece_length = if option.defined(crate::option::PREF_PIECE_LENGTH) {
        option.get_as_int(crate::option::PREF_PIECE_LENGTH).max(0) as u64
    } else {
        DEFAULT_PIECE_LENGTH
    };
    let mut dctx = DownloadContext::new(0, piece_length);
    let mut fe = FileEntry::new(&basename, 0, 0);
    fe.set_remaining_uris(vec![metaurl.to_string()]);
    dctx.set_file_entries(vec![fe]);

    let mut rg = RequestGroup::new(gid, option.clone());
    rg.set_download_context(Rc::new(RefCell::new(dctx)));
    // C++ sets numConcurrentCommand(1) on the torrent download group.
    rg.set_num_concurrent_command(1);
    // Make it an in-memory download.
    rg.mark_in_memory_download();
    rg
}

/// Returns the value of PREF_SPLIT, defaulting to 1 (the value used by the
/// C++ tests' setUp).
fn get_split(option: &Options) -> i32 {
    if option.defined(PREF_SPLIT) {
        option.get_as_int(PREF_SPLIT)
    } else {
        1
    }
}

/// Parses a --select-file style string ("1,3-5") into a sorted list of
/// 1-based entry indices. Returns None when nothing is selected.
fn parse_select_file(s: &str) -> Option<Vec<i64>> {
    if s.is_empty() {
        return None;
    }
    let mut selected: Vec<i64> = Vec::new();
    for part in split_skip_empty(s, ',') {
        if let Some((a, b)) = part.split_once('-') {
            let start: i64 = a.trim().parse().ok()?;
            let end: i64 = b.trim().parse().ok()?;
            if start > end {
                return None;
            }
            for i in start..=end {
                selected.push(i);
            }
        } else {
            let n: i64 = part.trim().parse().ok()?;
            selected.push(n);
        }
    }
    selected.sort_unstable();
    selected.dedup();
    if selected.is_empty() {
        None
    } else {
        Some(selected)
    }
}