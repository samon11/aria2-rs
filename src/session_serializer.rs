//! Migrated from aria2 `SessionSerializer.h` / `SessionSerializer.cc`.
//!
//! [`SessionSerializer`] persists the download state (finished/errored
//! download results plus the active and reserved request groups) to a
//! session file that aria2 can reload with `--input-file`.
//!
//! The C++ class streams the session into an [`IOFile`](crate::io_handler)
//! (optionally gzipped); this port serializes into memory and writes the
//! result to a temporary file that is then renamed onto the target, which
//! is what the C++ `save(filename)` overload does observably. The `.gz`
//! transparent-compression path is not migrated (the tests do not use it).
//!
//! Deviations from C++ (documented at the call sites):
//! - C++ exceptions become plain `bool` return values (the serializer only
//!   ever "fails" on I/O error).
//! - `calculateHash` (SHA1 over the serialized session) is not migrated:
//!   it depends on `SHA1IOFile`, which has no counterpart yet.
//! - `error_code::MAX_FILE_NOT_FOUND` has no Rust counterpart; the
//!   save-not-found branch matches only `RESOURCE_NOT_FOUND`.
//! - The `INITIAL_OPTION_PREFS` set is private in `download_helper.rs`, so
//!   it is duplicated here (the list mirrors C++
//!   `OptionHandlerFactory::createOptionHandlers`'s `setInitialOption(true)`
//!   registrations).

use std::collections::HashSet;
use std::fs;

use crate::group_id::GroupId;
use crate::option::Options;
use crate::prefs;
use crate::request_group::{DownloadResult, ErrorCode};
use crate::request_group_man::RequestGroupMan;

/// The preferences that C++ `OptionHandlerFactory` registers with
/// `setInitialOption(true)`. Duplicated from the private list in
/// `download_helper.rs` (see the module documentation).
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
    "max-connection-per-server",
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

/// The preferences whose C++ handler is registered with
/// `setCumulative(true)`: `header` and `index-out` (C++
/// `OptionHandlerFactory`, `CumulativeOptionHandler`/`IndexOutOptionHandler`).
/// Cumulative values are stored newline-separated and are written one line
/// per segment.
const CUMULATIVE_OPTION_PREFS: &[&str] = &["header", "index-out"];

const PREF_GID: &str = "gid";
const PREF_PAUSE: &str = "pause";
const PREF_FORCE_SAVE: &str = "force-save";
const PREF_SAVE_NOT_FOUND: &str = "save-not-found";
const A2_V_TRUE: &str = "true";

/// Persists the download state of a [`RequestGroupMan`] (C++
/// `SessionSerializer`).
pub struct SessionSerializer<'a> {
    /// The request group manager to serialize (C++ `rgman_`).
    rgman: &'a RequestGroupMan,
    /// Whether to save errored download results (C++ `saveError_`).
    save_error: bool,
    /// Whether to save in-progress download results (C++ `saveInProgress_`).
    save_in_progress: bool,
    /// Whether to save the waiting (reserved) groups (C++ `saveWaiting_`).
    save_waiting: bool,
}

impl<'a> SessionSerializer<'a> {
    /// Creates a serializer for `rgman` with all three save flags on (C++
    /// `SessionSerializer(RequestGroupMan*)`).
    pub fn new(rgman: &'a RequestGroupMan) -> Self {
        SessionSerializer {
            rgman,
            save_error: true,
            save_in_progress: true,
            save_waiting: true,
        }
    }

    /// Serializes the session and writes it to `filename` (C++
    /// `SessionSerializer::save(const std::string&)`): the session is written
    /// to `<filename>__temp` first and then renamed onto `filename`, so a
    /// failed write never clobbers an existing session file. Returns true on
    /// success.
    pub fn save(&self, filename: &str) -> bool {
        let temp_filename = format!("{}__temp", filename);
        let data = self.serialize();
        if fs::write(&temp_filename, &data).is_err() {
            return false;
        }
        fs::rename(&temp_filename, filename).is_ok()
    }

    /// Serializes the whole session into memory (C++
    /// `SessionSerializer::save(IOFile&)`).
    fn serialize(&self) -> Vec<u8> {
        let mut out = Vec::new();
        // C++ std::set<a2_gid_t> metainfoCache: avoids saving the same GID
        // twice (e.g. a .meta4 download and the content download it started).
        let mut metainfo_cache: HashSet<u64> = HashSet::new();

        // Unfinished (evicted) download results come first.
        self.save_download_result(
            &mut out,
            &mut metainfo_cache,
            self.rgman.get_unfinished_download_results(),
        );

        // Then the download results.
        self.save_download_result(
            &mut out,
            &mut metainfo_cache,
            self.rgman.get_download_results(),
        );

        // Save active downloads.
        for rg in self.rgman.get_request_groups() {
            let dr = rg.borrow().create_download_result();
            let stopped =
                dr.result == ErrorCode::FINISHED || dr.result == ErrorCode::REMOVED;
            if (!stopped && self.save_in_progress)
                || (stopped && dr.option.get_as_bool(PREF_FORCE_SAVE))
            {
                let pause_requested = rg.borrow().is_pause_requested();
                self.write_download_result(&mut out, &mut metainfo_cache, &dr, pause_requested);
            }
        }

        // Save waiting (reserved) downloads.
        if self.save_waiting {
            for rg in self.rgman.get_reserved_groups() {
                let result = rg.borrow().create_download_result();
                let pause_requested = rg.borrow().is_pause_requested();
                self.write_download_result(&mut out, &mut metainfo_cache, &result, pause_requested);
            }
        }

        out
    }

    /// C++ anonymous-namespace `saveDownloadResult`: writes every result
    /// whose save decision matches the serializer flags. C++ aborts the
    /// whole save when an IO write fails; writes to the in-memory buffer
    /// cannot fail here, so this returns `()`.
    fn save_download_result(
        &self,
        out: &mut Vec<u8>,
        metainfo_cache: &mut HashSet<u64>,
        results: &[DownloadResult],
    ) {
        for dr in results {
            // C++ also matches error_code::MAX_FILE_NOT_FOUND here; the Rust
            // ErrorCode has no such variant.
            let save = match dr.result {
                ErrorCode::FINISHED | ErrorCode::REMOVED => {
                    dr.option.get_as_bool(PREF_FORCE_SAVE)
                }
                ErrorCode::IN_PROGRESS => self.save_in_progress,
                ErrorCode::RESOURCE_NOT_FOUND => {
                    self.save_error && dr.option.get_as_bool(PREF_SAVE_NOT_FOUND)
                }
                _ => self.save_error,
            };
            if save {
                self.write_download_result(out, metainfo_cache, dr, false);
            }
        }
    }

    /// C++ anonymous-namespace `writeDownloadResult`.
    ///
    /// The downloads whose `followedBy()` is empty is persisted with its GID
    /// without no problem. For other cases, there are several patterns
    /// (C++ comment):
    ///
    /// 1. magnet URI: GID of metadata download is persisted.
    /// 2. URI to torrent file: GID of torrent file download is persisted.
    /// 3. URI to metalink file: GID of metalink file download is persisted.
    /// 4. local torrent file: GID of torrent download itself is persisted.
    /// 5. local metalink file: no meaningful GID is persisted; a random GID
    ///    is saved instead.
    fn write_download_result(
        &self,
        out: &mut Vec<u8>,
        metainfo_cache: &mut HashSet<u64>,
        dr: &DownloadResult,
        pause_requested: bool,
    ) {
        let mi = dr.metadata_info.as_ref();
        if dr.belongs_to != 0 || mi.map_or(false, |mi| mi.data_only()) || !dr.followed_by.is_empty()
        {
            return;
        }
        match mi {
            None => {
                // With --force-save option, same gid may be saved twice. (e.g.,
                // Downloading .meta4 followed by its content download. First
                // .meta4 download is saved and second content download is also
                // saved with the same gid.)
                if !metainfo_cache.insert(dr.gid) {
                    return;
                }
                // only save first file entry
                if dr.file_entries.is_empty() {
                    return;
                }
                let file = &dr.file_entries[0];
                // Don't save download if there are no URIs.
                let remaining = file.get_remaining_uris();
                let spent = file.get_spent_uris().to_vec();
                let has_remaining = !remaining.is_empty();
                let has_spent = !spent.is_empty();
                if !has_remaining && !has_spent {
                    return;
                }

                // Save spent URIs + remaining URIs. Remove URI in spent URI
                // which also exists in remaining URIs.
                //
                // C++ uses one Unique<std::string> filter for both writeUri
                // calls, so the dedup spans the remaining and the spent pass;
                // the first occurrence wins.
                let mut seen: HashSet<String> = HashSet::new();
                if has_remaining {
                    self.write_uris(out, &remaining, &mut seen);
                }
                if has_spent {
                    self.write_uris(out, &spent, &mut seen);
                }
                out.push(b'\n');
                self.write_option_line(out, PREF_GID, &GroupId::to_hex(dr.gid));
            }
            Some(mi) => {
                let mi_gid = mi.get_gid().unwrap_or(0);
                if !metainfo_cache.insert(mi_gid) {
                    return;
                }
                // For downloads generated by metadata (e.g., BitTorrent,
                // Metalink), save gid of Metadata download. Note: the URI
                // line here has no trailing tab (C++ writes uri + "\n").
                out.extend_from_slice(mi.get_uri().as_bytes());
                out.push(b'\n');
                self.write_option_line(out, PREF_GID, &GroupId::to_hex(mi_gid));
            }
        }

        // PREF_PAUSE was removed from option, so save it here looking
        // property separately.
        if pause_requested {
            self.write_option_line(out, PREF_PAUSE, A2_V_TRUE);
        }

        self.write_option(out, &dr.option);
    }

    /// C++ anonymous-namespace `writeUri` (single URI): writes `uri\t`.
    /// The `seen` filter mirrors the C++ `Unique<std::string>` predicate:
    /// returns false (and writes nothing) when the URI was already written.
    fn write_uris(&self, out: &mut Vec<u8>, uris: &[String], seen: &mut HashSet<String>) {
        for uri in uris {
            if !seen.insert(uri.clone()) {
                continue;
            }
            out.extend_from_slice(uri.as_bytes());
            out.push(b'\t');
        }
    }

    /// C++ anonymous-namespace `writeOptionLine`: writes ` key=value\n`.
    fn write_option_line(&self, out: &mut Vec<u8>, key: &str, value: &str) {
        out.push(b' ');
        out.extend_from_slice(key.as_bytes());
        out.push(b'=');
        out.extend_from_slice(value.as_bytes());
        out.push(b'\n');
    }

    /// C++ anonymous-namespace `writeOption`: writes one line per locally
    /// defined "initial option" pref, in pref ID order. Cumulative prefs
    /// (header, index-out) store newline-separated values and are written
    /// one line per segment (C++ `util::split(val, '\n', keepEmpty=false,
    /// trimBlank=false)` drops empty segments).
    fn write_option(&self, out: &mut Vec<u8>, op: &Options) {
        for id in 1..prefs::count_option() {
            let Some(pref) = prefs::i2p(id) else {
                continue;
            };
            if !INITIAL_OPTION_PREFS.contains(&pref.k) {
                continue;
            }
            if !op.defined_local(pref.k) {
                continue;
            }
            let val = op.get_str(pref.k);
            if CUMULATIVE_OPTION_PREFS.contains(&pref.k) {
                for segment in val.split('\n').filter(|s| !s.is_empty()) {
                    self.write_option_line(out, pref.k, segment);
                }
            } else {
                self.write_option_line(out, pref.k, &val);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_man() -> RequestGroupMan {
        RequestGroupMan::new(Vec::new(), 1, Options::new())
    }

    #[test]
    fn test_write_option_line_format() {
        let man = empty_man();
        let serializer = SessionSerializer::new(&man);
        let mut out = Vec::new();
        serializer.write_option_line(&mut out, "dir", "/tmp");
        assert_eq!(String::from_utf8(out).unwrap(), " dir=/tmp\n");
    }

    #[test]
    fn test_cumulative_prefs_split_on_newline() {
        let man = empty_man();
        let serializer = SessionSerializer::new(&man);
        let mut op = Options::new();
        op.put("header", "A: 1\nB: 2");
        let mut out = Vec::new();
        serializer.write_option(&mut out, &op);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            " header=A: 1\n header=B: 2\n"
        );
    }

    #[test]
    fn test_non_initial_prefs_are_not_written() {
        let man = empty_man();
        let serializer = SessionSerializer::new(&man);
        let mut op = Options::new();
        // max-download-result is not an initial option pref.
        op.put("max-download-result", "10");
        let mut out = Vec::new();
        serializer.write_option(&mut out, &op);
        assert!(out.is_empty());
    }
}