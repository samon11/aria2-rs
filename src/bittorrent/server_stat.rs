//! Per-server BitTorrent/HTTP download statistics.
//!
//! Migrated from aria2 `ServerStat.h` / `ServerStat.cc`.

use std::cmp::Ordering;
use std::fmt;

use crate::time::Time;

/// Status of a server, mirroring aria2 `ServerStat::STATUS`.
///
/// The C++ enum is `{ OK = 0, A2_ERROR, MAX_STATUS }` with the parallel
/// `STATUS_STRING[] = {"OK", "ERROR"}` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServerStatStatus {
    /// The server is operating normally.
    Ok = 0,
    /// The server returned an error.
    A2Error = 1,
}

impl ServerStatStatus {
    /// Number of defined status values (C++ `MAX_STATUS`).
    pub const MAX: usize = 2;

    /// The status string used by `toString` and the persisted format
    /// (C++ `STATUS_STRING`).
    pub fn as_str(&self) -> &'static str {
        match self {
            ServerStatStatus::Ok => "OK",
            ServerStatStatus::A2Error => "ERROR",
        }
    }

    /// Parses a status string, returning `None` for unrecognized values.
    ///
    /// This mirrors the C++ `setStatus(const std::string&)`, which leaves the
    /// current status untouched when given an unknown string.
    pub fn from_status_str(s: &str) -> Option<Self> {
        match s {
            "OK" => Some(ServerStatStatus::Ok),
            "ERROR" => Some(ServerStatStatus::A2Error),
            _ => None,
        }
    }
}

/// Per-server download statistics.
///
/// Tracks download speed, averaged single/multi connection speeds, a request
/// counter, the server [`ServerStatStatus`] and the time of the last update.
#[derive(Debug, Clone)]
pub struct ServerStat {
    hostname: String,
    protocol: String,
    download_speed: i32,
    single_connection_avg_speed: i32,
    multi_connection_avg_speed: i32,
    counter: i32,
    status: ServerStatStatus,
    last_updated: Time,
}

impl ServerStat {
    /// Creates a new server stat for `hostname`/`protocol` in the [`Ok`]
    /// state. Mirrors the C++ constructor.
    pub fn new(hostname: &str, protocol: &str) -> Self {
        Self {
            hostname: hostname.to_string(),
            protocol: protocol.to_string(),
            download_speed: 0,
            single_connection_avg_speed: 0,
            multi_connection_avg_speed: 0,
            counter: 0,
            status: ServerStatStatus::Ok,
            last_updated: Time::now(),
        }
    }

    /// Returns the host name.
    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    /// Returns the protocol.
    pub fn get_protocol(&self) -> &str {
        &self.protocol
    }

    /// Returns the last update time.
    pub fn get_last_updated(&self) -> Time {
        self.last_updated
    }

    /// Sets the last update time without otherwise touching the state
    /// (C++ `setLastUpdated`, which does not update the internal clock).
    pub fn set_last_updated(&mut self, time: Time) {
        self.last_updated = time;
    }

    /// Returns the current download speed in bytes/sec.
    pub fn get_download_speed(&self) -> i32 {
        self.download_speed
    }

    /// Sets the download speed without updating the last-update time.
    pub fn set_download_speed(&mut self, download_speed: i32) {
        self.download_speed = download_speed;
    }

    /// Updates the download speed, marks the server [`Ok`] when the speed is
    /// positive, and resets the last-update time (C++ `updateDownloadSpeed`).
    pub fn update_download_speed(&mut self, download_speed: i32) {
        self.download_speed = download_speed;
        if download_speed > 0 {
            self.status = ServerStatStatus::Ok;
        }
        self.last_updated = Time::now();
    }

    /// Returns the averaged single-connection download speed.
    pub fn get_single_connection_avg_speed(&self) -> i32 {
        self.single_connection_avg_speed
    }

    /// Sets the single-connection average speed without updating the clock.
    pub fn set_single_connection_avg_speed(&mut self, speed: i32) {
        self.single_connection_avg_speed = speed;
    }

    /// Updates the single-connection average speed using an exponentially
    /// damped moving average (C++ `updateSingleConnectionAvgSpeed`). Resets
    /// the counter when the new average drops below 80% of the previous one.
    pub fn update_single_connection_avg_speed(&mut self, download_speed: i32) {
        if self.counter == 0 {
            return;
        }
        let counter = self.counter as f32;
        let avg = if self.counter < 5 {
            ((counter - 1.0) / counter) * self.single_connection_avg_speed as f32
                + (1.0 / counter) * download_speed as f32
        } else {
            (4.0 / 5.0) * self.single_connection_avg_speed as f32
                + (1.0 / 5.0) * download_speed as f32
        };
        // C++ compares `avgDownloadSpeed < (int)(0.80 * singleConnectionAvgSpeed_)`;
        // the truncated int is promoted back to float for the comparison.
        let threshold = (0.80 * self.single_connection_avg_speed as f32) as i32;
        if avg < threshold as f32 {
            self.counter = 0;
        }
        self.single_connection_avg_speed = avg as i32;
    }

    /// Returns the averaged multi-connection download speed.
    pub fn get_multi_connection_avg_speed(&self) -> i32 {
        self.multi_connection_avg_speed
    }

    /// Sets the multi-connection average speed without updating the clock.
    pub fn set_multi_connection_avg_speed(&mut self, speed: i32) {
        self.multi_connection_avg_speed = speed;
    }

    /// Updates the multi-connection average speed using an exponentially
    /// damped moving average (C++ `updateMultiConnectionAvgSpeed`).
    pub fn update_multi_connection_avg_speed(&mut self, download_speed: i32) {
        if self.counter == 0 {
            return;
        }
        let counter = self.counter as f32;
        let avg = if self.counter < 5 {
            ((counter - 1.0) / counter) * self.multi_connection_avg_speed as f32
                + (1.0 / counter) * download_speed as f32
        } else {
            (4.0 / 5.0) * self.multi_connection_avg_speed as f32
                + (1.0 / 5.0) * download_speed as f32
        };
        self.multi_connection_avg_speed = avg as i32;
    }

    /// Returns the request counter.
    pub fn get_counter(&self) -> i32 {
        self.counter
    }

    /// Increments the request counter.
    pub fn increase_counter(&mut self) {
        self.counter += 1;
    }

    /// Sets the request counter.
    pub fn set_counter(&mut self, value: i32) {
        self.counter = value;
    }

    /// Sets the status directly (C++ `setStatus(STATUS)`); does not update the
    /// last-update time.
    pub fn set_status(&mut self, status: ServerStatStatus) {
        self.status = status;
    }

    /// Sets the status from a string. Only `"OK"` and `"ERROR"` are recognized;
    /// any other string leaves the status unchanged (C++
    /// `setStatus(const std::string&)`). Does not update the last-update time.
    pub fn set_status_str(&mut self, status: &str) {
        if let Some(s) = ServerStatStatus::from_status_str(status) {
            self.status = s;
        }
    }

    /// Returns the current status.
    pub fn get_status(&self) -> ServerStatStatus {
        self.status
    }

    /// Returns true when the status is [`ServerStatStatus::Ok`].
    pub fn is_ok(&self) -> bool {
        self.status == ServerStatStatus::Ok
    }

    /// Sets the status to [`ServerStatStatus::Ok`] and resets the clock
    /// (C++ `setOK`).
    pub fn set_ok(&mut self) {
        self.set_status_internal(ServerStatStatus::Ok);
    }

    /// Returns true when the status is [`ServerStatStatus::A2Error`].
    pub fn is_error(&self) -> bool {
        self.status == ServerStatStatus::A2Error
    }

    /// Sets the status to [`ServerStatStatus::A2Error`] and resets the clock
    /// (C++ `setError`).
    pub fn set_error(&mut self) {
        self.set_status_internal(ServerStatStatus::A2Error);
    }

    fn set_status_internal(&mut self, status: ServerStatStatus) {
        self.status = status;
        self.last_updated = Time::now();
    }
}

impl fmt::Display for ServerStat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "host={}, protocol={}, dl_speed={}, sc_avg_speed={}, mc_avg_speed={}, last_updated={}, counter={}, status={}",
            self.hostname,
            self.protocol,
            self.download_speed,
            self.single_connection_avg_speed,
            self.multi_connection_avg_speed,
            self.last_updated.get_time_from_epoch(),
            self.counter,
            self.status.as_str()
        )
    }
}

/// Two [`ServerStat`] values are equal when their host and protocol match
/// (C++ `operator==`).
impl PartialEq for ServerStat {
    fn eq(&self, other: &Self) -> bool {
        self.hostname == other.hostname && self.protocol == other.protocol
    }
}

impl Eq for ServerStat {}

/// Orders by `(hostname, protocol)` (C++ `operator<`), which is the ordering
/// used by the C++ `ServerStatMan` set.
impl Ord for ServerStat {
    fn cmp(&self, other: &Self) -> Ordering {
        (&self.hostname, &self.protocol).cmp(&(&other.hostname, &other.protocol))
    }
}

impl PartialOrd for ServerStat {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}