//! UDP tracker client (BEP 15).
//!
//! Migrated from aria2 `UDPTrackerClient.h` / `UDPTrackerClient.cc` and
//! `UDPTrackerRequest.h` / `UDPTrackerRequest.cc`.
//!
//! The client is a pure state machine: callers create request packets with
//! [`UdpTrackerClient::create_request`], send them over the wire themselves
//! (e.g. via a datagram socket), and feed replies back with
//! [`UdpTrackerClient::receive_reply`]. [`UdpTrackerClient::request_sent`]
//! and [`UdpTrackerClient::request_fail`] report the outcome of the send,
//! mirroring the C++ design where the download engine owns the I/O.
//!
//! Requests are shared between the client's queues and the caller via
//! `Rc<RefCell<UdpTrackerRequest>>`, mirroring the C++ `shared_ptr`
//! semantics (the same interior-mutability pattern used elsewhere in this
//! crate, e.g. `wr_disk_cache`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use crate::bittorrent::helper::{get_int_param, set_int_param, set_short_int_param, unpack_compact};
use crate::simple_randomizer;
use crate::timer::Timer;

/// Initial connection ID used before a CONNECT exchange has completed.
///
/// Mirrors the C++ `UDPT_INITIAL_CONNECTION_ID` (0x41727101980).
pub const UDPT_INITIAL_CONNECTION_ID: u64 = 0x41727101980;

/// First-stage timeout: an inflight request that has not been answered after
/// this long is resent once.
///
/// Mirrors the C++ `5_s` threshold in `TimeoutCheck`. (The migrated test doc
/// comments mention 15s, but the C++ code uses 5s; the code is authoritative.)
const FIRST_STAGE_TIMEOUT: Duration = Duration::from_secs(5);

/// Second-stage timeout: after the first resend, a request that still has not
/// been answered after this long (measured from the original dispatch) fails
/// with [`UdpTrackerError::Timeout`].
///
/// Mirrors the C++ `10_s` threshold in `TimeoutCheck`.
const SECOND_STAGE_TIMEOUT: Duration = Duration::from_secs(10);

/// Connection-ID cache expiry: a connected connection whose ID has not been
/// refreshed for longer than this is considered stale.
///
/// Mirrors the C++ `1_min` check in `getConnectionId`.
const CONNECTION_ID_TIMEOUT: Duration = Duration::from_secs(60);

/// UDP tracker protocol action, mirroring the C++ `UDPTrackerAction` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum UdpTrackerAction {
    /// CONNECT (0).
    #[default]
    Connect = 0,
    /// ANNOUNCE (1).
    Announce = 1,
    /// SCRAPE (2).
    Scrape = 2,
    /// ERROR (3).
    Error = 3,
}

impl UdpTrackerAction {
    /// The wire value of this action.
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    /// Parses a wire value; unknown values map to `None`
    /// (C++ `default:` branches in `receiveReply`).
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(UdpTrackerAction::Connect),
            1 => Some(UdpTrackerAction::Announce),
            2 => Some(UdpTrackerAction::Scrape),
            3 => Some(UdpTrackerAction::Error),
            _ => None,
        }
    }
}

/// Human-readable action name (C++ `getUDPTrackerActionStr`).
pub fn get_udp_tracker_action_str(action: i32) -> &'static str {
    match action {
        0 => "CONNECT",
        1 => "ANNOUNCE",
        3 => "ERROR",
        _ => "(unknown)",
    }
}

/// UDP tracker error codes, mirroring the C++ `UDPTrackerError` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum UdpTrackerError {
    /// No error (0).
    Success = 0,
    /// The tracker reported an error (1).
    Tracker = 1,
    /// The tracker did not answer in time (2).
    Timeout = 2,
    /// A network error occurred (3).
    Network = 3,
    /// The client is shutting down (4).
    Shutdown = 4,
}

impl UdpTrackerError {
    /// The numeric code of this error (C++ enum value).
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Request lifecycle state, mirroring the C++ `UDPTrackerState` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum UdpTrackerState {
    /// Still waiting (0).
    Pending = 0,
    /// Finished, successfully or not (1).
    Complete = 1,
}

impl UdpTrackerState {
    /// The numeric code of this state (C++ enum value).
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// ANNOUNCE event codes, mirroring the C++ `UDPTrackerEvent` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum UdpTrackerEvent {
    /// No event (0).
    #[default]
    None = 0,
    /// Download completed (1).
    Completed = 1,
    /// Download started (2).
    Started = 2,
    /// Download stopped (3).
    Stopped = 3,
}

impl UdpTrackerEvent {
    /// The wire value of this event.
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Human-readable event name (C++ `getUDPTrackerEventStr`).
pub fn get_udp_tracker_event_str(event: i32) -> &'static str {
    match event {
        0 => "NONE",
        1 => "COMPLETED",
        2 => "STARTED",
        3 => "STOPPED",
        _ => "(unknown)",
    }
}

/// Connection state of a tracker endpoint, mirroring the C++
/// `UDPTrackerConnectionState` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum UdpTrackerConnectionState {
    /// A CONNECT request is in flight (0).
    Connecting = 0,
    /// A valid connection ID has been received (1).
    Connected = 1,
}

/// Cached connection ID for one tracker endpoint, mirroring the C++
/// `UDPTrackerConnection` struct.
#[derive(Debug, Clone, Copy)]
pub struct UdpTrackerConnection {
    /// [`UdpTrackerConnectionState::Connecting`] or
    /// [`UdpTrackerConnectionState::Connected`].
    pub state: UdpTrackerConnectionState,
    /// The connection ID (the initial one until a CONNECT reply arrives).
    pub connection_id: u64,
    /// When this entry was last updated (C++ `lastUpdated`).
    pub last_updated: Timer,
}

impl UdpTrackerConnection {
    /// The default state: connecting with the initial connection ID and a
    /// zero last-updated time (C++ default constructor).
    pub fn new() -> Self {
        Self {
            state: UdpTrackerConnectionState::Connecting,
            connection_id: UDPT_INITIAL_CONNECTION_ID,
            last_updated: Timer::zero(),
        }
    }

    /// Builds an explicit connection entry (C++ 3-argument constructor).
    pub fn with_state(
        state: UdpTrackerConnectionState,
        connection_id: u64,
        last_updated: Timer,
    ) -> Self {
        Self {
            state,
            connection_id,
            last_updated,
        }
    }
}

impl Default for UdpTrackerConnection {
    fn default() -> Self {
        Self::new()
    }
}

/// A parsed UDP tracker reply, mirroring the C++ `UDPTrackerReply` struct.
#[derive(Debug, Clone, Default)]
pub struct UdpTrackerReply {
    /// The action this reply answers (C++ `action`).
    pub action: UdpTrackerAction,
    /// The transaction ID echoed by the tracker (C++ `transactionId`).
    pub transaction_id: u32,
    /// The interval the tracker wants between announces (C++ `interval`).
    pub interval: i32,
    /// Number of leechers (C++ `leechers`).
    pub leechers: i32,
    /// Number of seeders (C++ `seeders`).
    pub seeders: i32,
    /// The peer list as (address, port) pairs (C++ `peers`).
    pub peers: Vec<(String, u16)>,
}

/// A UDP tracker request, mirroring the C++ `UDPTrackerRequest` struct.
///
/// The C++ `user_data` void pointer has no Rust counterpart and is omitted;
/// callers that need to correlate requests should keep their own
/// [`Rc`] handle to this struct.
#[derive(Debug)]
pub struct UdpTrackerRequest {
    /// Tracker address (C++ `remoteAddr`).
    pub remote_addr: String,
    /// Tracker port (C++ `remotePort`).
    pub remote_port: u16,
    /// The connection ID to use (C++ `connectionId`).
    pub connection_id: u64,
    /// The action to perform (C++ `action`).
    pub action: UdpTrackerAction,
    /// The transaction ID (C++ `transactionId`).
    pub transaction_id: u32,
    /// The 20-byte info hash (C++ `infohash`).
    pub infohash: String,
    /// The 20-byte peer ID (C++ `peerId`).
    pub peer_id: String,
    /// Bytes downloaded so far (C++ `downloaded`).
    pub downloaded: i64,
    /// Bytes still to download (C++ `left`).
    pub left: i64,
    /// Bytes uploaded so far (C++ `uploaded`).
    pub uploaded: i64,
    /// The event to report (C++ `event`).
    pub event: UdpTrackerEvent,
    /// IP address hint, already in network byte order (C++ `ip`).
    pub ip: u32,
    /// Key chosen by the tracker or client (C++ `key`).
    pub key: u32,
    /// Maximum number of peers to return (C++ `numWant`).
    pub num_want: i32,
    /// The port the client is listening on (C++ `port`).
    pub port: u16,
    /// Extension protocol bits (C++ `extensions`).
    pub extensions: u16,
    /// The request state (C++ `state`).
    pub state: UdpTrackerState,
    /// The request outcome (C++ `error`).
    pub error: UdpTrackerError,
    /// When the request was dispatched (C++ `dispatched`).
    pub dispatched: Timer,
    /// Number of (re)dispatch attempts (C++ `failCount`).
    pub fail_count: i32,
    /// The reply, once one has been received (C++ `reply`).
    pub reply: Option<Box<UdpTrackerReply>>,
}

impl UdpTrackerRequest {
    /// Creates a request with the C++ default-constructor values.
    pub fn new() -> Self {
        Self {
            remote_addr: String::new(),
            remote_port: 0,
            connection_id: 0,
            action: UdpTrackerAction::Connect,
            transaction_id: 0,
            infohash: String::new(),
            peer_id: String::new(),
            downloaded: 0,
            left: 0,
            uploaded: 0,
            event: UdpTrackerEvent::None,
            ip: 0,
            key: 0,
            num_want: 0,
            port: 0,
            extensions: 0,
            state: UdpTrackerState::Pending,
            error: UdpTrackerError::Success,
            dispatched: Timer::zero(),
            fail_count: 0,
            reply: None,
        }
    }
}

impl Default for UdpTrackerRequest {
    fn default() -> Self {
        Self::new()
    }
}

/// The tracker endpoint a created request targets.
///
/// The C++ `createUDPTrackerConnect`/`createUDPTrackerAnnounce` functions
/// write the remote address and port into output parameters and return the
/// packet length; this bundles the address pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackerAddr {
    /// The tracker address (C++ `remoteAddr` out-parameter).
    pub addr: String,
    /// The tracker port (C++ `remotePort` out-parameter).
    pub port: u16,
}

/// Writes an 8-byte big-endian integer at `offset` (C++
/// `bittorrent::setLLIntParam`).
pub fn set_ll_int_param(data: &mut [u8], offset: usize, value: u64) {
    data[offset..offset + 8].copy_from_slice(&value.to_be_bytes());
}

/// Reads an 8-byte big-endian integer at `offset` (C++
/// `bittorrent::getLLIntParam`).
pub fn get_ll_int_param(data: &[u8], offset: usize) -> u64 {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&data[offset..offset + 8]);
    u64::from_be_bytes(buf)
}

/// Generates a random 32-bit transaction ID (C++ `generateTransactionId`,
/// which uses `SimpleRandomizer`).
fn generate_transaction_id() -> u32 {
    let mut buf = [0u8; 4];
    simple_randomizer::get_random_bytes(&mut buf);
    u32::from_be_bytes(buf)
}

/// Writes a 16-byte CONNECT request packet for `req` into `data`.
///
/// Mirrors the C++ `createUDPTrackerConnect` body; the length precondition
/// (`length >= 16`) is enforced by the caller-visible
/// [`create_udp_tracker_connect`].
fn write_udp_tracker_connect(data: &mut [u8], req: &UdpTrackerRequest) {
    set_ll_int_param(data, 0, UDPT_INITIAL_CONNECTION_ID);
    set_int_param(data, 8, req.action.as_i32() as u32);
    set_int_param(data, 12, req.transaction_id);
}

/// Writes a 100-byte ANNOUNCE request packet for `req` into `data`.
///
/// Mirrors the C++ `createUDPTrackerAnnounce` body.
fn write_udp_tracker_announce(data: &mut [u8], req: &UdpTrackerRequest) {
    set_ll_int_param(data, 0, req.connection_id);
    set_int_param(data, 8, req.action.as_i32() as u32);
    set_int_param(data, 12, req.transaction_id);
    // infohash occupies bytes 16..36, peer ID bytes 36..56. The C++ code
    // memcpy's the strings verbatim; we clamp to the fixed 20-byte fields
    // and zero-pad the remainder.
    let info_len = req.infohash.len().min(20);
    data[16..36].fill(0);
    data[16..16 + info_len].copy_from_slice(&req.infohash.as_bytes()[..info_len]);
    let peer_len = req.peer_id.len().min(20);
    data[36..56].fill(0);
    data[36..36 + peer_len].copy_from_slice(&req.peer_id.as_bytes()[..peer_len]);
    set_ll_int_param(data, 56, req.downloaded as u64);
    set_ll_int_param(data, 64, req.left as u64);
    set_ll_int_param(data, 72, req.uploaded as u64);
    set_int_param(data, 80, req.event.as_i32() as u32);
    // ip is already network-byte order (C++ memcpy's the uint32 verbatim).
    data[84..88].copy_from_slice(&req.ip.to_be_bytes());
    set_int_param(data, 88, req.key);
    set_int_param(data, 92, req.num_want as u32);
    set_short_int_param(data, 96, req.port);
    // extensions is always 0 (C++ quirk: writes the literal 0, not
    // req->extensions).
    set_short_int_param(data, 98, 0);
}

/// Creates a 16-byte CONNECT request packet for `req`.
///
/// Mirrors the C++ `createUDPTrackerConnect`: returns `None` when `data` is
/// too small (the C++ `assert(length >= 16)`), otherwise writes the packet
/// and returns the target tracker address.
pub fn create_udp_tracker_connect(
    data: &mut [u8],
    req: &UdpTrackerRequest,
) -> Option<TrackerAddr> {
    if data.len() < 16 {
        return None;
    }
    write_udp_tracker_connect(data, req);
    Some(TrackerAddr {
        addr: req.remote_addr.clone(),
        port: req.remote_port,
    })
}

/// Creates a 100-byte ANNOUNCE request packet for `req`.
///
/// Mirrors the C++ `createUDPTrackerAnnounce`: returns `None` when `data` is
/// too small (the C++ `assert(length >= 100)`), otherwise writes the packet
/// and returns the target tracker address.
pub fn create_udp_tracker_announce(
    data: &mut [u8],
    req: &UdpTrackerRequest,
) -> Option<TrackerAddr> {
    if data.len() < 100 {
        return None;
    }
    write_udp_tracker_announce(data, req);
    Some(TrackerAddr {
        addr: req.remote_addr.clone(),
        port: req.remote_port,
    })
}

/// A request packet produced by [`UdpTrackerClient::create_request`].
#[derive(Debug, Clone)]
pub struct CreatedRequest {
    /// The packet bytes to send (16 for CONNECT, 100 for ANNOUNCE).
    pub data: Vec<u8>,
    /// The tracker address the packet targets (C++ `remoteAddr` out-param).
    pub remote_addr: String,
    /// The tracker port the packet targets (C++ `remotePort` out-param).
    pub remote_port: u16,
}

/// Why [`UdpTrackerClient::receive_reply`] rejected a datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvReplyError {
    /// The datagram is too short (or too long) for its action.
    InvalidLength,
    /// No inflight request matches the datagram's transaction ID.
    InvalidTransaction,
    /// The action is SCRAPE or unknown.
    UnexpectedAction,
}

/// The shared request handle used throughout the client.
pub type SharedUdpTrackerRequest = Rc<RefCell<UdpTrackerRequest>>;

/// The UDP tracker client state machine.
///
/// Mirrors the C++ `UDPTrackerClient` class. Requests are held as
/// [`Rc`] handles so tests (and callers) can observe the final state of
/// requests they handed to [`UdpTrackerClient::add_request`].
#[derive(Debug, Default)]
pub struct UdpTrackerClient {
    connection_id_cache: HashMap<(String, u16), UdpTrackerConnection>,
    inflight_requests: Vec<SharedUdpTrackerRequest>,
    pending_requests: Vec<SharedUdpTrackerRequest>,
    connect_requests: Vec<SharedUdpTrackerRequest>,
    num_watchers: i32,
}

impl UdpTrackerClient {
    /// Creates an empty client (C++ default constructor).
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `req` to the pending queue (C++ `addRequest`).
    pub fn add_request(&mut self, req: SharedUdpTrackerRequest) {
        {
            let mut r = req.borrow_mut();
            r.state = UdpTrackerState::Pending;
            r.error = UdpTrackerError::Success;
        }
        self.pending_requests.push(req);
    }

    /// Parses a reply datagram received from `remote_addr`:`remote_port`.
    ///
    /// Mirrors the C++ `receiveReply`: returns the matched inflight request
    /// on success (C++ return value 0), or a [`RecvReplyError`] (C++ return
    /// value -1).
    pub fn receive_reply(
        &mut self,
        data: &[u8],
        remote_addr: &str,
        remote_port: u16,
        now: &Timer,
    ) -> Result<SharedUdpTrackerRequest, RecvReplyError> {
        if data.len() < 4 {
            return Err(RecvReplyError::InvalidLength);
        }
        let action = UdpTrackerAction::from_i32(get_int_param(data, 0) as i32);
        match action {
            Some(UdpTrackerAction::Connect) => {
                if data.len() != 16 {
                    return Err(RecvReplyError::InvalidLength);
                }
                let transaction_id = get_int_param(data, 4);
                let req = self
                    .find_inflight_request(remote_addr, remote_port, transaction_id)
                    .ok_or(RecvReplyError::InvalidTransaction)?;
                let connection_id = get_ll_int_param(data, 8);
                let conn =
                    UdpTrackerConnection::with_state(UdpTrackerConnectionState::Connected, connection_id, *now);
                self.connection_id_cache
                    .insert((remote_addr.to_string(), remote_port), conn);
                // Now we have connection ID: push requests which are
                // waiting for it back to the front of the pending queue.
                let mut waiting: Vec<SharedUdpTrackerRequest> = Vec::new();
                self.connect_requests.retain(|r| {
                    let guard = r.borrow();
                    if guard.action == UdpTrackerAction::Announce
                        && guard.remote_addr == remote_addr
                        && guard.remote_port == remote_port
                    {
                        waiting.push(r.clone());
                        false
                    } else {
                        true
                    }
                });
                for r in waiting.into_iter().rev() {
                    self.pending_requests.insert(0, r);
                }
                Ok(req)
            }
            Some(UdpTrackerAction::Announce) => {
                if data.len() < 20 {
                    return Err(RecvReplyError::InvalidLength);
                }
                let transaction_id = get_int_param(data, 4);
                let req = self
                    .find_inflight_request(remote_addr, remote_port, transaction_id)
                    .ok_or(RecvReplyError::InvalidTransaction)?;
                let mut reply = UdpTrackerReply::default();
                reply.action = UdpTrackerAction::Announce;
                reply.transaction_id = transaction_id;
                reply.interval = get_int_param(data, 8) as i32;
                reply.leechers = get_int_param(data, 12) as i32;
                reply.seeders = get_int_param(data, 16) as i32;
                let mut offset = 20;
                while offset + 6 <= data.len() {
                    let (host, port) = unpack_compact(&data[offset..offset + 6], false);
                    if !host.is_empty() {
                        reply.peers.push((host, port));
                    }
                    offset += 6;
                }
                {
                    let mut r = req.borrow_mut();
                    r.state = UdpTrackerState::Complete;
                    r.reply = Some(Box::new(reply));
                }
                Ok(req)
            }
            Some(UdpTrackerAction::Error) => {
                if data.len() < 8 {
                    return Err(RecvReplyError::InvalidLength);
                }
                let transaction_id = get_int_param(data, 4);
                let req = self
                    .find_inflight_request(remote_addr, remote_port, transaction_id)
                    .ok_or(RecvReplyError::InvalidTransaction)?;
                // The C++ code logs the error string (data[8..length]); the
                // string itself is not retained on the request.
                let is_connect = {
                    let mut r = req.borrow_mut();
                    r.state = UdpTrackerState::Complete;
                    r.error = UdpTrackerError::Tracker;
                    r.action == UdpTrackerAction::Connect
                };
                if is_connect {
                    let (addr, port) = {
                        let r = req.borrow();
                        (r.remote_addr.clone(), r.remote_port)
                    };
                    self.fail_connect(&addr, port, UdpTrackerError::Tracker);
                }
                Ok(req)
            }
            _ => Err(RecvReplyError::UnexpectedAction),
        }
    }

    /// Creates the data frame for the next pending request (C++
    /// `createRequest`).
    ///
    /// Always processes the first entry of the pending queue without
    /// removing it; call [`UdpTrackerClient::request_sent`] or
    /// [`UdpTrackerClient::request_fail`] afterwards. Returns `None` when
    /// there is nothing to send (C++ return value -1).
    pub fn create_request(&mut self, now: &Timer) -> Option<CreatedRequest> {
        if self.pending_requests.is_empty() {
            return None;
        }
        while !self.pending_requests.is_empty() {
            let req = self.pending_requests[0].clone();
            let action = req.borrow().action;
            if action == UdpTrackerAction::Connect {
                let mut data = vec![0u8; 16];
                {
                    let r = req.borrow();
                    write_udp_tracker_connect(&mut data, &r);
                }
                let (remote_addr, remote_port) = {
                    let r = req.borrow();
                    (r.remote_addr.clone(), r.remote_port)
                };
                return Some(CreatedRequest {
                    data,
                    remote_addr,
                    remote_port,
                });
            }
            let (remote_addr, remote_port) = {
                let r = req.borrow();
                (r.remote_addr.clone(), r.remote_port)
            };
            let conn = match self.get_connection_id(&remote_addr, remote_port, now) {
                None => {
                    // No connection ID (or a stale one): queue a CONNECT
                    // request for this host and send it first.
                    let mut creq = UdpTrackerRequest::new();
                    creq.action = UdpTrackerAction::Connect;
                    creq.remote_addr = remote_addr.clone();
                    creq.remote_port = remote_port;
                    creq.transaction_id = generate_transaction_id();
                    let creq: SharedUdpTrackerRequest = Rc::new(RefCell::new(creq));
                    self.pending_requests.insert(0, creq.clone());
                    let mut data = vec![0u8; 16];
                    {
                        let r = creq.borrow();
                        write_udp_tracker_connect(&mut data, &r);
                    }
                    return Some(CreatedRequest {
                        data,
                        remote_addr: creq.borrow().remote_addr.clone(),
                        remote_port: creq.borrow().remote_port,
                    });
                }
                Some(conn) => conn,
            };
            if conn.state == UdpTrackerConnectionState::Connecting {
                // A CONNECT for this host is already in flight: wait.
                let r = self.pending_requests.remove(0);
                self.connect_requests.push(r);
                continue;
            }
            // The request stays in the pending queue: request_sent pops the
            // front entry once the packet has actually been dispatched
            // (C++ createRequest does not remove it here).
            let r = self.pending_requests[0].clone();
            {
                let mut guard = r.borrow_mut();
                guard.connection_id = conn.connection_id;
                guard.transaction_id = generate_transaction_id();
            }
            let mut data = vec![0u8; 100];
            {
                let guard = r.borrow();
                write_udp_tracker_announce(&mut data, &guard);
            }
            return Some(CreatedRequest {
                data,
                remote_addr: r.borrow().remote_addr.clone(),
                remote_port: r.borrow().remote_port,
            });
        }
        None
    }

    /// Tells this client that the first entry of the pending queue was
    /// successfully sent (C++ `requestSent`).
    pub fn request_sent(&mut self, now: &Timer) {
        let Some(req) = self.pending_requests.first().cloned() else {
            return;
        };
        let is_connect = {
            let mut r = req.borrow_mut();
            r.dispatched = *now;
            r.action == UdpTrackerAction::Connect
        };
        if is_connect {
            let key = {
                let r = req.borrow();
                (r.remote_addr.clone(), r.remote_port)
            };
            self.connection_id_cache
                .insert(key, UdpTrackerConnection::new());
        }
        self.inflight_requests.push(req);
        self.pending_requests.remove(0);
    }

    /// Tells this client that the first entry of the pending queue could not
    /// be sent (C++ `requestFail`).
    pub fn request_fail(&mut self, error: UdpTrackerError) {
        let Some(req) = self.pending_requests.first().cloned() else {
            return;
        };
        let is_connect = {
            let r = req.borrow();
            r.action == UdpTrackerAction::Connect
        };
        if is_connect {
            let (addr, port) = {
                let r = req.borrow();
                (r.remote_addr.clone(), r.remote_port)
            };
            self.fail_connect(&addr, port, error);
        }
        {
            let mut r = req.borrow_mut();
            r.state = UdpTrackerState::Complete;
            r.error = error;
        }
        self.pending_requests.remove(0);
    }

    /// Handles timeouts for inflight requests (C++ `handleTimeout`).
    ///
    /// Mirrors the C++ `TimeoutCheck`: a request unanswered for
    /// [`FIRST_STAGE_TIMEOUT`] is moved back to the pending queue for one
    /// resend; one unanswered for [`SECOND_STAGE_TIMEOUT`] after that fails
    /// with [`UdpTrackerError::Timeout`].
    pub fn handle_timeout(&mut self, now: &Timer) {
        let inflight = std::mem::take(&mut self.inflight_requests);
        let mut dest: Vec<SharedUdpTrackerRequest> = Vec::new();
        let mut retained: Vec<SharedUdpTrackerRequest> = Vec::new();
        for req in inflight {
            let t = req.borrow().dispatched.difference(now);
            let fail_count = req.borrow().fail_count;
            let action = req.borrow().action;
            if fail_count == 0 {
                if t >= FIRST_STAGE_TIMEOUT {
                    // Resend: move back to the pending queue.
                    req.borrow_mut().fail_count += 1;
                    dest.push(req);
                    continue;
                }
                retained.push(req);
                continue;
            }
            if t >= SECOND_STAGE_TIMEOUT {
                if action == UdpTrackerAction::Connect {
                    let (addr, port) = {
                        let r = req.borrow();
                        (r.remote_addr.clone(), r.remote_port)
                    };
                    self.fail_connect(&addr, port, UdpTrackerError::Timeout);
                }
                {
                    let mut r = req.borrow_mut();
                    r.fail_count += 1;
                    r.state = UdpTrackerState::Complete;
                    r.error = UdpTrackerError::Timeout;
                }
                // The request is dropped here: it is removed from every
                // queue (the caller may still hold its own Rc handle).
                continue;
            }
            retained.push(req);
        }
        self.inflight_requests = retained;
        for req in dest.into_iter().rev() {
            self.pending_requests.insert(0, req);
        }
    }

    /// Fails all contained requests with [`UdpTrackerError::Shutdown`]
    /// (C++ `failAll`).
    pub fn fail_all(&mut self) {
        let error = UdpTrackerError::Shutdown;
        for req in self
            .inflight_requests
            .iter()
            .chain(self.pending_requests.iter())
            .chain(self.connect_requests.iter())
        {
            let mut r = req.borrow_mut();
            r.state = UdpTrackerState::Complete;
            r.error = error;
        }
    }

    /// Makes all requests waiting for the connection ID of `remote_addr`
    /// fail with `error`, and drops the cached connection ID
    /// (C++ `failConnect`).
    pub fn fail_connect(&mut self, remote_addr: &str, remote_port: u16, error: UdpTrackerError) {
        self.connection_id_cache
            .remove(&(remote_addr.to_string(), remote_port));
        // Fail all requests which are waiting for the connection ID.
        for deque in [&mut self.connect_requests, &mut self.pending_requests] {
            let mut i = 0;
            while i < deque.len() {
                let req = deque[i].clone();
                let fails = {
                    let r = req.borrow();
                    r.action == UdpTrackerAction::Announce
                        && r.remote_addr == remote_addr
                        && r.remote_port == remote_port
                };
                if fails {
                    let mut r = req.borrow_mut();
                    r.state = UdpTrackerState::Complete;
                    r.error = error;
                    drop(r);
                    deque.remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// True when no requests are pending, connecting or inflight
    /// (C++ `noRequest`).
    pub fn no_request(&self) -> bool {
        self.pending_requests.is_empty()
            && self.connect_requests.is_empty()
            && self.inflight_requests.is_empty()
    }

    /// Number of watchers (C++ `getNumWatchers`).
    pub fn get_num_watchers(&self) -> i32 {
        self.num_watchers
    }

    /// Increments the watcher count (C++ `increaseWatchers`).
    pub fn increase_watchers(&mut self) {
        self.num_watchers += 1;
    }

    /// Decrements the watcher count (C++ `decreaseWatchers`).
    pub fn decrease_watchers(&mut self) {
        self.num_watchers -= 1;
    }

    /// The requests waiting to be sent (C++ `getPendingRequests`).
    pub fn get_pending_requests(&self) -> &[SharedUdpTrackerRequest] {
        &self.pending_requests
    }

    /// The requests waiting for a connection ID (C++ `getConnectRequests`).
    pub fn get_connect_requests(&self) -> &[SharedUdpTrackerRequest] {
        &self.connect_requests
    }

    /// The requests sent but not yet answered (C++ `getInflightRequests`).
    pub fn get_inflight_requests(&self) -> &[SharedUdpTrackerRequest] {
        &self.inflight_requests
    }

    /// Finds an inflight request by address, port and transaction ID,
    /// removing it from the inflight queue (C++ `findInflightRequest`).
    fn find_inflight_request(
        &mut self,
        remote_addr: &str,
        remote_port: u16,
        transaction_id: u32,
    ) -> Option<SharedUdpTrackerRequest> {
        if let Some(pos) = self.inflight_requests.iter().position(|r| {
            let guard = r.borrow();
            guard.remote_addr == remote_addr
                && guard.remote_port == remote_port
                && guard.transaction_id == transaction_id
        }) {
            Some(self.inflight_requests.remove(pos))
        } else {
            None
        }
    }

    /// Returns the cached connection for `remote_addr`:`remote_port`,
    /// dropping stale entries (C++ `getConnectionId`).
    fn get_connection_id(
        &mut self,
        remote_addr: &str,
        remote_port: u16,
        now: &Timer,
    ) -> Option<UdpTrackerConnection> {
        let key = (remote_addr.to_string(), remote_port);
        let conn = match self.connection_id_cache.get(&key) {
            Some(conn) => *conn,
            None => return None,
        };
        if conn.state == UdpTrackerConnectionState::Connected
            && conn.last_updated.difference(now) > CONNECTION_ID_TIMEOUT
        {
            self.connection_id_cache.remove(&key);
            None
        } else {
            Some(conn)
        }
    }
}

impl Drop for UdpTrackerClient {
    fn drop(&mut self) {
        // Make all contained requests fail (C++ destructor).
        self.fail_all();
    }
}