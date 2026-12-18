//! Migrated from aria2 `BtRuntime.h`.
//!
//! Runtime state shared between BitTorrent downloads.

/// BitTorrent runtime state.
#[derive(Debug, Clone, Default)]
pub struct BtRuntime {
    upload_length_at_startup: i64,
    halt: bool,
    connections: i32,
    ready: bool,
    max_peers: i32,
    min_peers: i32,
}

impl BtRuntime {
    pub const DEFAULT_MAX_PEERS: i32 = 55;
    pub const DEFAULT_MIN_PEERS: i32 = 40;

    /// Creates a fresh runtime.
    pub fn new() -> Self {
        Self {
            max_peers: Self::DEFAULT_MAX_PEERS,
            min_peers: Self::DEFAULT_MIN_PEERS,
            ..Default::default()
        }
    }

    /// Records how many bytes had already been uploaded when seeding began.
    pub fn set_upload_length_at_startup(&mut self, length: i64) {
        self.upload_length_at_startup = length;
    }

    /// Returns the upload length recorded at startup.
    pub fn get_upload_length_at_startup(&self) -> i64 {
        self.upload_length_at_startup
    }

    /// Returns the number of bytes uploaded during this session.
    ///
    /// The minimal Rust runtime does not maintain a separate session counter;
    /// callers that need startup-relative upload length can combine this with
    /// [`Self::get_upload_length_at_startup`].
    pub fn get_upload_length(&self) -> i64 {
        0
    }

    /// Returns whether seeding has been halted.
    pub fn is_halt(&self) -> bool {
        self.halt
    }

    /// Halts or resumes seeding.
    pub fn set_halt(&mut self, halt: bool) {
        self.halt = halt;
    }

    /// Returns the current connection count.
    pub fn get_connections(&self) -> i32 {
        self.connections
    }

    /// Increments the connection count.
    pub fn increase_connections(&mut self) {
        self.connections += 1;
    }

    /// Decrements the connection count, saturating at zero.
    pub fn decrease_connections(&mut self) {
        self.connections = self.connections.saturating_sub(1);
    }

    /// Returns true when the connection count is below the maximum (or the
    /// maximum is zero, meaning unlimited).
    pub fn less_than_max_peers(&self) -> bool {
        self.max_peers == 0 || self.connections < self.max_peers
    }

    /// Returns true when the connection count is below the minimum (or the
    /// minimum is zero).
    pub fn less_than_min_peers(&self) -> bool {
        self.min_peers == 0 || self.connections < self.min_peers
    }

    /// Returns true when the connection count is at or below the minimum.
    pub fn less_than_eq_min_peers(&self) -> bool {
        self.min_peers == 0 || self.connections <= self.min_peers
    }

    /// Returns the tracker readiness flag.
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// Sets the tracker readiness flag.
    pub fn set_ready(&mut self, ready: bool) {
        self.ready = ready;
    }

    /// Sets the maximum number of simultaneous peers.
    pub fn set_max_peers(&mut self, max_peers: i32) {
        self.max_peers = max_peers;
    }

    /// Returns the maximum number of simultaneous peers.
    pub fn get_max_peers(&self) -> i32 {
        self.max_peers
    }

    /// Sets the minimum number of peers requested from trackers.
    pub fn set_min_peers(&mut self, min_peers: i32) {
        self.min_peers = min_peers;
    }

    /// Returns the minimum number of peers requested from trackers.
    pub fn get_min_peers(&self) -> i32 {
        self.min_peers
    }
}
