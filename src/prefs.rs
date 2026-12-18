//! Migrated from aria2 src/prefs.h / src/prefs.cc.
//!
//! The C++ side builds a global table of `Pref` objects (keyword + numeric
//! ID) through `PrefFactory`; ID 0 is reserved for a special "null" pref
//! (empty keyword) that `option::k2p` returns for unknown keys. This module
//! mirrors that table: `OPTION_NAMES[i]` is the keyword of the pref with ID
//! `i`, and the order matches the C++ declaration order in prefs.cc.

/// A preference entry: keyword (option name) and numeric ID.
/// Mirrors the C++ `aria2::Pref` struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pref {
    /// Keyword, aka Option Name (C++ `Pref::k`).
    pub k: &'static str,
    /// Option ID (C++ `Pref::i`).
    pub i: usize,
}

/// The special null pref. C++ `PrefFactory` inserts `makePref("")` first,
/// so the null pref has ID 0 and an empty keyword.
pub const NULL_PREF: Pref = Pref { k: "", i: 0 };

/// Ordered pref keywords; the array index is the pref ID. Index 0 is the
/// special null pref with the empty key.
static OPTION_NAMES: &[&str] = &[
    "", "version", "help", "timeout", "dns-timeout", "connect-timeout",
    "max-tries", "auto-save-interval", "log", "dir", "out", "split",
    "daemon", "referer", "lowest-speed-limit", "piece-length", "max-overall-download-limit", "max-download-limit",
    "startup-idle-time", "file-allocation", "no-file-allocation-limit", "allow-overwrite", "realtime-chunk-checksum", "check-integrity",
    "netrc-path", "continue", "no-netrc", "max-downloads", "input-file", "deferred-input",
    "max-concurrent-downloads", "optimize-concurrent-downloads", "optimize-concurrent-downloads-coeffA", "optimize-concurrent-downloads-coeffB", "force-sequential", "auto-file-renaming",
    "parameterized-uri", "allow-piece-length-change", "no-conf", "conf-path", "stop", "quiet",
    "async-dns", "summary-interval", "log-level", "console-log-level", "uri-selector", "server-stat-timeout",
    "server-stat-if", "server-stat-of", "remote-time", "max-file-not-found", "event-poll", "enable-rpc",
    "rpc-listen-port", "rpc-user", "rpc-passwd", "rpc-max-request-size", "rpc-listen-all", "rpc-allow-origin-all",
    "rpc-certificate", "rpc-private-key", "rpc-secure", "rpc-save-upload-metadata", "dry-run", "reuse-uri",
    "on-download-start", "on-download-pause", "on-download-stop", "on-download-complete", "on-download-error", "interface",
    "multiple-interface", "disable-ipv6", "human-readable", "remove-control-file", "always-resume", "max-resume-failure-tries",
    "save-session", "max-connection-per-server", "min-split-size", "conditional-get", "select-least-used-host", "enable-async-dns6",
    "max-download-result", "retry-wait", "async-dns-server", "show-console-readout", "stream-piece-selector", "truncate-console-readout",
    "pause", "download-result", "hash-check-only", "checksum", "stop-with-process", "enable-mmap",
    "force-save", "save-not-found", "disk-cache", "gid", "save-session-interval", "enable-color",
    "rpc-secret", "dscp", "pause-metadata", "rlimit-nofile", "min-tls-version", "socket-recv-buffer-size",
    "max-mmap-limit", "stderr", "keep-unfinished-download-result", "ftp-user", "ftp-passwd", "ftp-type",
    "ftp-pasv", "ftp-reuse-connection", "ssh-host-key-md", "http-user", "http-passwd", "user-agent",
    "load-cookies", "save-cookies", "enable-http-keep-alive", "enable-http-pipelining", "max-http-pipelining", "header",
    "certificate", "private-key", "ca-certificate", "check-certificate", "use-head", "http-auth-challenge",
    "http-no-cache", "http-accept-gzip", "content-disposition-default-utf8", "no-want-digest-header", "http-proxy", "https-proxy",
    "ftp-proxy", "all-proxy", "no-proxy", "proxy-method", "http-proxy-user", "http-proxy-passwd",
    "https-proxy-user", "https-proxy-passwd", "ftp-proxy-user", "ftp-proxy-passwd", "all-proxy-user", "all-proxy-passwd",
    "peer-connection-timeout", "bt-timeout", "bt-request-timeout", "show-files", "max-overall-upload-limit", "max-upload-limit",
    "torrent-file", "listen-port", "follow-torrent", "select-file", "seed-time", "seed-ratio",
    "bt-keep-alive-interval", "peer-id-prefix", "peer-agent", "enable-peer-exchange", "enable-dht", "dht-listen-addr",
    "dht-listen-port", "dht-entry-point-host", "dht-entry-point-port", "dht-entry-point", "dht-file-path", "enable-dht6",
    "dht-listen-addr6", "dht-entry-point-host6", "dht-entry-point-port6", "dht-entry-point6", "dht-file-path6", "bt-min-crypto-level",
    "bt-require-crypto", "bt-request-peer-speed-limit", "bt-max-open-files", "bt-seed-unverified", "bt-hash-check-seed", "bt-max-peers",
    "bt-external-ip", "index-out", "bt-tracker-interval", "bt-stop-timeout", "bt-prioritize-piece", "bt-save-metadata",
    "bt-metadata-only", "bt-enable-lpd", "bt-lpd-interface", "bt-tracker-timeout", "bt-tracker-connect-timeout", "dht-message-timeout",
    "on-bt-download-complete", "bt-tracker", "bt-exclude-tracker", "bt-remove-unselected-file", "bt-detach-seed-only", "bt-force-encryption",
    "bt-enable-hook-after-hash-check", "bt-load-saved-metadata", "metalink-file", "metalink-version", "metalink-language", "metalink-os",
    "metalink-location", "follow-metalink", "metalink-preferred-protocol", "metalink-enable-unique-protocol", "metalink-base-uri",
];

/// Returns the number of options. Mirrors C++ `option::countOption`.
pub fn count_option() -> usize {
    OPTION_NAMES.len()
}

/// Returns the Pref whose ID is `id`. Mirrors C++ `option::i2p`, except
/// out-of-range IDs yield `None` instead of tripping an assert.
pub fn i2p(id: usize) -> Option<Pref> {
    OPTION_NAMES.get(id).map(|k| Pref { k, i: id })
}

/// Returns the Pref whose keyword is `k`. If no such Pref is found, returns
/// the special null pref whose ID is 0. Mirrors C++ `option::k2p`.
pub fn k2p(k: &str) -> Pref {
    match OPTION_NAMES.iter().position(|&name| name == k) {
        Some(id) => Pref {
            k: OPTION_NAMES[id],
            i: id,
        },
        None => NULL_PREF,
    }
}
