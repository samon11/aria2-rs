//! URI selector that picks URIs based on previously observed server speed.
//!
//! Migrated from aria2 `FeedbackURISelector.h` / `FeedbackURISelector.cc`.
//!
//! The selector first tries to pick a "fast" server (one whose last observed
//! download speed exceeds [`SPEED_THRESHOLD`], preferring the fastest), then
//! falls back to servers listed in `used_hosts` (least recently used first),
//! and finally to the first remaining URI. Servers known to have errored are
//! skipped entirely.

use std::rc::Rc;

use crate::bittorrent::server_stat::ServerStat;
use crate::bittorrent::server_stat_man::ServerStatMan;
use crate::file_entry::FileEntry;
use crate::uri_split::{uri_split, UriField};

/// Use the first [`NUM_URI`] good URIs to introduce some randomness.
///
/// Mirrors the C++ `NUM_URI` constant in `selectFaster`.
const NUM_URI: usize = 10;

/// Ignore low-speed servers: only stats with a download speed above this
/// threshold qualify as "fast" candidates.
///
/// Mirrors the C++ `SPEED_THRESHOLD = 20_k` (20 * 1024) constant.
const SPEED_THRESHOLD: i32 = 20 * 1024;

/// Selects URIs using server speed feedback.
///
/// Mirrors the C++ `FeedbackURISelector` class.
#[derive(Debug)]
pub struct FeedbackURISelector {
    server_stat_man: Rc<ServerStatMan>,
}

impl FeedbackURISelector {
    /// Creates a selector backed by `server_stat_man` (C++ constructor).
    pub fn new(server_stat_man: Rc<ServerStatMan>) -> Self {
        Self { server_stat_man }
    }

    /// Selects the next URI to try for `file_entry` and removes it from the
    /// entry's remaining URIs.
    ///
    /// Mirrors the C++ `select`: `used_hosts` is a list of (times used,
    /// host) pairs, expected in ascending order of use count. Returns the
    /// empty string when no URI can be selected (C++ `A2STR::NIL`).
    pub fn select(&self, file_entry: &mut FileEntry, used_hosts: &[(usize, String)]) -> String {
        let mut uris = file_entry.get_remaining_uris();
        if uris.is_empty() {
            return String::new();
        }
        // Select URI with usedHosts first. If no URI is selected, then do
        // it again without usedHosts.
        let mut uri = self.select_faster(&uris, used_hosts);
        if uri.is_empty() {
            uri = self.select_rarer(&uris, used_hosts);
        }
        if !uri.is_empty() {
            if let Some(pos) = uris.iter().position(|u| *u == uri) {
                uris.remove(pos);
            }
            file_entry.set_remaining_uris(uris);
        }
        uri
    }

    /// Selects a URI whose host appears in `used_hosts` (in the given
    /// order), skipping hosts known to have errored; falls back to the first
    /// remaining URI.
    ///
    /// Mirrors the C++ `selectRarer`.
    fn select_rarer(&self, uris: &[String], used_hosts: &[(usize, String)]) -> String {
        // Pairs of (host, URI).
        let mut cands: Vec<(String, String)> = Vec::new();
        for u in uris {
            let us = match uri_split(u) {
                Ok(us) => us,
                Err(()) => continue,
            };
            let host = us.field_str(UriField::Host, u).to_string();
            let protocol = us.field_str(UriField::Scheme, u).to_string();
            if let Some(ss) = self.server_stat_man.find(&host, &protocol) {
                if ss.is_error() {
                    continue;
                }
            }
            cands.push((host, u.clone()));
        }
        for h in used_hosts {
            for c in &cands {
                if h.1 == c.0 {
                    return c.1.clone();
                }
            }
        }
        uris.first().cloned().unwrap_or_default()
    }

    /// Selects the fastest server for the remaining URIs, preferring hosts
    /// not in `used_hosts`. Returns the empty string when no candidate
    /// qualifies.
    ///
    /// Mirrors the C++ `selectFaster`.
    fn select_faster(&self, uris: &[String], used_hosts: &[(usize, String)]) -> String {
        let mut fast_cands: Vec<(Rc<ServerStat>, String)> = Vec::new();
        let mut norm_cands: Vec<String> = Vec::new();
        for u in uris {
            if fast_cands.len() >= NUM_URI {
                break;
            }
            let us = match uri_split(u) {
                Ok(us) => us,
                Err(()) => continue,
            };
            let host = us.field_str(UriField::Host, u);
            if used_hosts.iter().any(|h| h.1 == host) {
                continue;
            }
            let protocol = us.field_str(UriField::Scheme, u);
            match self.server_stat_man.find(host, protocol) {
                None => norm_cands.push(u.clone()),
                Some(ss) => {
                    if ss.is_ok() {
                        if ss.get_download_speed() > SPEED_THRESHOLD {
                            fast_cands.push((ss, u.clone()));
                        } else {
                            norm_cands.push(u.clone());
                        }
                    }
                }
            }
        }
        if fast_cands.is_empty() {
            if norm_cands.is_empty() {
                String::new()
            } else {
                norm_cands.remove(0)
            }
        } else {
            // C++ std::sort with ServerStatFaster: descending download
            // speed.
            fast_cands.sort_by(|a, b| b.0.get_download_speed().cmp(&a.0.get_download_speed()));
            fast_cands.remove(0).1
        }
    }
}