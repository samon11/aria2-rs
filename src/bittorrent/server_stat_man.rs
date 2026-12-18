//! Collection and persistence of server statistics.
//!
//! Migrated from aria2 `ServerStatMan.h` / `ServerStatMan.cc`.

use std::fs;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use crate::bittorrent::server_stat::ServerStat;
use crate::time::Time;
use crate::util;

/// Field names of the persisted server-stat format, in the same order as the
/// C++ `FIELD_NAMES` table in `ServerStatMan.cc`.
const FIELD_NAMES: [&str; 8] = [
    "counter",
    "dl_speed",
    "host",
    "last_updated",
    "mc_avg_speed",
    "protocol",
    "sc_avg_speed",
    "status",
];

const S_COUNTER: usize = 0;
const S_DL_SPEED: usize = 1;
const S_HOST: usize = 2;
const S_LAST_UPDATED: usize = 3;
const S_MC_AVG_SPEED: usize = 4;
const S_PROTOCOL: usize = 5;
const S_SC_AVG_SPEED: usize = 6;
const S_STATUS: usize = 7;
const MAX_FIELD: usize = 8;

/// Maps a field name to its index, or [`MAX_FIELD`] when unknown
/// (C++ `idField`).
fn id_field(name: &str) -> usize {
    FIELD_NAMES
        .iter()
        .position(|&n| n == name)
        .unwrap_or(MAX_FIELD)
}

/// Manages a collection of [`ServerStat`] entries, keeping them ordered by
/// host/protocol and supporting load/save to a flat text format.
#[derive(Debug, Default)]
pub struct ServerStatMan {
    server_stats: Vec<Rc<ServerStat>>,
}

impl ServerStatMan {
    /// Creates an empty manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds the stat for `hostname`/`protocol`, if present
    /// (C++ `find`).
    pub fn find(&self, hostname: &str, protocol: &str) -> Option<Rc<ServerStat>> {
        self.server_stats
            .iter()
            .find(|s| s.get_hostname() == hostname && s.get_protocol() == protocol)
            .cloned()
    }

    /// Adds `server_stat` unless an equal entry (same host+protocol) already
    /// exists. Returns false when the duplicate is rejected (C++ `add`).
    pub fn add(&mut self, server_stat: Rc<ServerStat>) -> bool {
        if self.server_stats.iter().any(|s| **s == *server_stat) {
            return false;
        }
        self.server_stats.push(server_stat);
        self.server_stats.sort_by(|a, b| a.cmp(b));
        true
    }

    /// Saves all stats to `filename`. Writes to a temporary file first, then
    /// renames it into place (C++ `save`).
    pub fn save(&self, filename: &str) -> bool {
        let tempfile = format!("{}__temp", filename);
        let mut content = String::new();
        for stat in &self.server_stats {
            content.push_str(&stat.to_string());
            content.push('\n');
        }
        {
            let mut file = match fs::File::create(&tempfile) {
                Ok(f) => f,
                Err(_) => return false,
            };
            if file.write_all(content.as_bytes()).is_err() {
                return false;
            }
            if file.flush().is_err() {
                return false;
            }
        }
        fs::rename(&tempfile, filename).is_ok()
    }

    /// Loads stats from `filename`, populating the internal state
    /// (C++ `load`). Returns false when the file cannot be read.
    pub fn load(&mut self, filename: &str) -> bool {
        let content = match fs::read_to_string(filename) {
            Ok(c) => c,
            Err(_) => return false,
        };
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut m: Vec<String> = vec![String::new(); MAX_FIELD];
            for item in trimmed.split(',') {
                let (key, val) = util::divide(item, b'=', true);
                let id = id_field(&key);
                if id != MAX_FIELD {
                    m[id] = val;
                }
            }
            if m[S_HOST].is_empty() || m[S_PROTOCOL].is_empty() {
                continue;
            }
            let mut sstat = ServerStat::new(&m[S_HOST], &m[S_PROTOCOL]);

            let dl_speed = match util::parse_uint_no_throw(&m[S_DL_SPEED]) {
                Some(v) => v,
                None => continue,
            };
            sstat.set_download_speed(dl_speed as i32);

            // Old server-stat files may omit the average-speed / counter fields.
            if !m[S_SC_AVG_SPEED].is_empty() {
                match util::parse_uint_no_throw(&m[S_SC_AVG_SPEED]) {
                    Some(v) => sstat.set_single_connection_avg_speed(v as i32),
                    None => continue,
                }
            }
            if !m[S_MC_AVG_SPEED].is_empty() {
                match util::parse_uint_no_throw(&m[S_MC_AVG_SPEED]) {
                    Some(v) => sstat.set_multi_connection_avg_speed(v as i32),
                    None => continue,
                }
            }
            if !m[S_COUNTER].is_empty() {
                match util::parse_uint_no_throw(&m[S_COUNTER]) {
                    Some(v) => sstat.set_counter(v as i32),
                    None => continue,
                }
            }
            let last_updated = match util::parse_int_no_throw(&m[S_LAST_UPDATED]) {
                Some(v) => v,
                None => continue,
            };
            sstat.set_last_updated(Time::from_epoch(last_updated as i64));
            sstat.set_status_str(&m[S_STATUS]);
            self.add(Rc::new(sstat));
        }
        true
    }

    /// Removes stats whose last update is at least `timeout` ago
    /// (C++ `removeStaleServerStat`).
    pub fn remove_stale_server_stat(&mut self, timeout: Duration) {
        let now_epoch = Time::now().get_time_from_epoch();
        let timeout_secs = timeout.as_secs() as i64;
        self.server_stats.retain(|s| {
            let last_epoch = s.get_last_updated().get_time_from_epoch();
            now_epoch - last_epoch < timeout_secs
        });
    }
}