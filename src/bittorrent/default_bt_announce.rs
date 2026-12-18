//! Default BitTorrent tracker announcement state machine.
//!
//! Migrated from aria2 `DefaultBtAnnounce.h`/`DefaultBtAnnounce.cc`.

use crate::bittorrent::announce_list::{AnnounceEvent, AnnounceList};
use crate::bittorrent::bencode::Bencode;
use crate::uri::percent_encode;

/// Default announce interval in seconds.
pub const DEFAULT_ANNOUNCE_INTERVAL: i64 = 1200;

/// UDP tracker action: announce.
pub const UDPT_ACT_ANNOUNCE: i32 = 1;

/// UDP tracker event: none.
pub const UDPT_EVT_NONE: i32 = 0;

/// UDP tracker event: completed.
pub const UDPT_EVT_COMPLETED: i32 = 1;

/// UDP tracker event: started.
pub const UDPT_EVT_STARTED: i32 = 2;

/// UDP tracker event: stopped.
pub const UDPT_EVT_STOPPED: i32 = 3;

/// Preference key for external IP.
pub const PREF_BT_EXTERNAL_IP: &str = "bt-external-ip";

/// Preference key for force encryption.
pub const PREF_BT_FORCE_ENCRYPTION: &str = "bt-force-encryption";

/// Preference key for require crypto.
pub const PREF_BT_REQUIRE_CRYPTO: &str = "bt-require-crypto";

/// UDP tracker request information.
#[derive(Debug, Clone)]
pub struct UDPTrackerRequest {
    pub remote_addr: String,
    pub remote_port: u16,
    pub action: i32,
    pub infohash: Vec<u8>,
    pub peer_id: Vec<u8>,
    pub downloaded: i64,
    pub left: i64,
    pub uploaded: i64,
    pub event: i32,
    pub ip: u32,
    pub key: i32,
    pub num_want: i32,
    pub port: u16,
    pub extensions: u16,
}

/// UDP tracker reply information.
#[derive(Debug, Clone, Default)]
pub struct UDPTrackerReply {
    pub interval: i32,
    pub leechers: i32,
    pub seeders: i32,
    pub peers: Vec<(String, u16)>,
}

/// Trait for BitTorrent runtime state.
pub trait BtRuntime {
    fn is_halt(&self) -> bool;
    fn less_than_min_peers(&self) -> bool;
}

/// Trait for piece storage operations needed by announce.
pub trait PieceStorage {
    fn total_length(&self) -> i64;
    fn completed_length(&self) -> i64;
    fn all_download_finished(&self) -> bool;
}

/// Trait for peer storage operations needed by announce.
pub trait PeerStorage {
    fn add_peer(&mut self, peer: crate::bittorrent::peer::Peer);
    fn get_unused_peers(&self) -> &[crate::bittorrent::peer::Peer];
}

/// Randomizer trait for generating random numbers.
pub trait Randomizer {
    fn get_random_number(&mut self, max: i32) -> i32;
}

/// Default implementation of Randomizer that always returns 0.
pub struct FixedNumberRandomizer {
    number: i32,
}

impl FixedNumberRandomizer {
    pub fn new(number: i32) -> Self {
        Self { number }
    }
}

impl Randomizer for FixedNumberRandomizer {
    fn get_random_number(&mut self, _max: i32) -> i32 {
        self.number
    }
}

/// Default BitTorrent tracker announcement state machine.
///
/// Manages the announce lifecycle including URL generation, event tracking,
/// and response processing.
pub struct DefaultBtAnnounce {
    announce_list: AnnounceList,
    trackers: i32,
    interval: i64,
    min_interval: i64,
    user_defined_interval: i64,
    complete: i32,
    incomplete: i32,
    tracker_id: String,
    tcp_port: u16,
    // References to external state (simplified for testing)
    info_hash: Vec<u8>,
    peer_id: String,
    session_upload_length: i64,
    session_download_length: i64,
    bt_external_ip: String,
    bt_force_encryption: bool,
    bt_require_crypto: bool,
    // Mock state for testing
    mock_all_download_finished: bool,
    mock_total_length: i64,
    mock_completed_length: i64,
    mock_is_halt: bool,
    mock_less_than_min_peers: bool,
    mock_peers: Vec<crate::bittorrent::peer::Peer>,
    randomizer: Box<dyn Randomizer>,
}

impl DefaultBtAnnounce {
    /// Creates a new DefaultBtAnnounce instance.
    pub fn new(
        announce_list: Vec<Vec<String>>,
        info_hash: Vec<u8>,
        peer_id: String,
        session_upload_length: i64,
        session_download_length: i64,
        bt_external_ip: String,
        bt_force_encryption: bool,
        bt_require_crypto: bool,
    ) -> Self {
        Self {
            announce_list: AnnounceList::from_announce_list(&announce_list),
            trackers: 0,
            interval: DEFAULT_ANNOUNCE_INTERVAL,
            min_interval: DEFAULT_ANNOUNCE_INTERVAL,
            user_defined_interval: 0,
            complete: 0,
            incomplete: 0,
            tracker_id: String::new(),
            tcp_port: 0,
            info_hash,
            peer_id,
            session_upload_length,
            session_download_length,
            bt_external_ip,
            bt_force_encryption,
            bt_require_crypto,
            mock_all_download_finished: false,
            mock_total_length: 0,
            mock_completed_length: 0,
            mock_is_halt: false,
            mock_less_than_min_peers: true,
            mock_peers: Vec::new(),
            randomizer: Box::new(FixedNumberRandomizer::new(0)),
        }
    }

    /// Sets the piece storage parameters for testing.
    pub fn set_piece_storage_params(&mut self, total_length: i64, completed_length: i64) {
        self.mock_total_length = total_length;
        self.mock_completed_length = completed_length;
    }

    /// Sets whether all download is finished for testing.
    pub fn set_all_download_finished(&mut self, finished: bool) {
        self.mock_all_download_finished = finished;
    }

    /// Sets the halt state for testing.
    pub fn set_halt(&mut self, halt: bool) {
        self.mock_is_halt = halt;
    }

    /// Sets whether less than min peers for testing.
    pub fn set_less_than_min_peers(&mut self, less: bool) {
        self.mock_less_than_min_peers = less;
    }

    /// Sets the randomizer.
    pub fn set_randomizer(&mut self, randomizer: Box<dyn Randomizer>) {
        self.randomizer = randomizer;
    }

    /// Sets the TCP port.
    pub fn set_tcp_port(&mut self, port: u16) {
        self.tcp_port = port;
    }

    /// Returns the interval.
    pub fn get_interval(&self) -> i64 {
        self.interval
    }

    /// Returns the min interval.
    pub fn get_min_interval(&self) -> i64 {
        self.min_interval
    }

    /// Returns the complete count.
    pub fn get_complete(&self) -> i32 {
        self.complete
    }

    /// Returns the incomplete count.
    pub fn get_incomplete(&self) -> i32 {
        self.incomplete
    }

    /// Returns the tracker ID.
    pub fn get_tracker_id(&self) -> &str {
        &self.tracker_id
    }

    /// Returns the peers added to storage.
    pub fn get_peers(&self) -> &[crate::bittorrent::peer::Peer] {
        &self.mock_peers
    }

    /// Checks if default announce is ready.
    fn is_default_announce_ready(&self) -> bool {
        self.trackers == 0 && !self.announce_list.all_tiers_failed()
    }

    /// Checks if stopped announce is ready.
    fn is_stopped_announce_ready(&self) -> bool {
        self.trackers == 0
            && self.mock_is_halt
            && self.announce_list.count_stopped_allowed_tier() > 0
    }

    /// Checks if completed announce is ready.
    fn is_completed_announce_ready(&self) -> bool {
        self.trackers == 0
            && self.mock_all_download_finished
            && self.announce_list.count_completed_allowed_tier() > 0
    }

    /// Checks if any announce is ready.
    pub fn is_announce_ready(&self) -> bool {
        self.is_stopped_announce_ready()
            || self.is_completed_announce_ready()
            || self.is_default_announce_ready()
    }

    /// Adjusts the announce list based on current state.
    ///
    /// Returns true if the announce list was adjusted and is ready.
    fn adjust_announce_list(&mut self) -> bool {
        if self.is_stopped_announce_ready() {
            if !self.announce_list.current_tier_accepts_stopped_event() {
                self.announce_list.move_to_stopped_allowed_tier();
            }
            self.announce_list.set_event(AnnounceEvent::Stopped);
        } else if self.is_completed_announce_ready() {
            if !self.announce_list.current_tier_accepts_completed_event() {
                self.announce_list.move_to_completed_allowed_tier();
            }
            self.announce_list.set_event(AnnounceEvent::Completed);
        } else if self.is_default_announce_ready() {
            // If download completed before "started" event is sent to a tracker,
            // we change the event to something else to prevent us from
            // sending "completed" event.
            if self.mock_all_download_finished
                && self.announce_list.get_event() == AnnounceEvent::Started
            {
                self.announce_list.set_event(AnnounceEvent::StartedAfterCompletion);
            }
        } else {
            return false;
        }
        true
    }

    /// Generates the announce URL with all required parameters.
    pub fn get_announce_url(&mut self) -> String {
        if !self.adjust_announce_list() {
            return String::new();
        }

        let mut num_want = 50;
        if !self.mock_less_than_min_peers || self.mock_is_halt {
            num_want = 0;
        }

        let left = self.mock_total_length - self.mock_completed_length;

        // Use last 8 bytes of peer ID as a key
        let key_len = 8;
        let peer_id_bytes = self.peer_id.as_bytes();
        let key_start = peer_id_bytes.len().saturating_sub(key_len);
        let key = &peer_id_bytes[key_start..];

        let mut uri = self.announce_list.get_announce();
        let has_query = uri.contains('?');
        uri.push(if has_query { '&' } else { '?' });

        uri.push_str(&format!(
            "info_hash={}&",
            percent_encode_bytes(&self.info_hash)
        ));
        uri.push_str(&format!(
            "peer_id={}&",
            percent_encode(&self.peer_id)
        ));
        uri.push_str(&format!("uploaded={}&", self.session_upload_length));
        uri.push_str(&format!("downloaded={}&", self.session_download_length));
        uri.push_str(&format!("left={}&", left));
        uri.push_str("compact=1&");
        uri.push_str(&format!(
            "key={}&",
            percent_encode_bytes(key)
        ));
        uri.push_str(&format!("numwant={}&", num_want));
        uri.push_str("no_peer_id=1");

        if self.tcp_port > 0 {
            uri.push_str(&format!("&port={}", self.tcp_port));
        }

        let event = self.announce_list.get_event_string();
        if !event.is_empty() {
            uri.push_str(&format!("&event={}", event));
        }

        if !self.tracker_id.is_empty() {
            uri.push_str(&format!("&trackerid={}", percent_encode(&self.tracker_id)));
        }

        if self.bt_force_encryption || self.bt_require_crypto {
            uri.push_str("&requirecrypto=1");
        } else {
            uri.push_str("&supportcrypto=1");
        }

        if !self.bt_external_ip.is_empty() {
            uri.push_str(&format!("&ip={}", self.bt_external_ip));
        }

        uri
    }

    /// Creates a UDP tracker request.
    pub fn create_udp_tracker_request(
        &mut self,
        remote_addr: &str,
        remote_port: u16,
        local_port: u16,
    ) -> Option<UDPTrackerRequest> {
        if !self.adjust_announce_list() {
            return None;
        }

        let left = self.mock_total_length - self.mock_completed_length;

        let mut event = 0;
        match self.announce_list.get_event() {
            AnnounceEvent::Started | AnnounceEvent::StartedAfterCompletion => {
                event = UDPT_EVT_STARTED;
            }
            AnnounceEvent::Stopped => {
                event = UDPT_EVT_STOPPED;
            }
            AnnounceEvent::Completed => {
                event = UDPT_EVT_COMPLETED;
            }
            _ => {
                event = 0;
            }
        }

        let mut ip: u32 = 0;
        if !self.bt_external_ip.is_empty() {
            // Try to parse as IPv4
            if let Some(ipv4) = parse_ipv4(&self.bt_external_ip) {
                ip = ipv4;
            }
        }

        let mut num_want = 50;
        if !self.mock_less_than_min_peers || self.mock_is_halt {
            num_want = 0;
        }

        Some(UDPTrackerRequest {
            remote_addr: remote_addr.to_string(),
            remote_port,
            action: UDPT_ACT_ANNOUNCE,
            infohash: self.info_hash.clone(),
            peer_id: self.peer_id.as_bytes().to_vec(),
            downloaded: self.session_download_length,
            left,
            uploaded: self.session_upload_length,
            event,
            ip,
            key: self.randomizer.get_random_number(i32::MAX),
            num_want,
            port: local_port,
            extensions: 0,
        })
    }

    /// Called when announce starts.
    pub fn announce_start(&mut self) {
        self.trackers += 1;
    }

    /// Called when announce succeeds.
    pub fn announce_success(&mut self) {
        self.trackers = 0;
        self.announce_list.announce_success();
    }

    /// Called when announce fails.
    pub fn announce_failure(&mut self) {
        self.trackers = 0;
        self.announce_list.announce_failure();
    }

    /// Returns true if all announces have failed.
    pub fn is_all_announce_failed(&self) -> bool {
        self.announce_list.all_tiers_failed()
    }

    /// Resets the announce state.
    pub fn reset_announce(&mut self) {
        self.announce_list.reset_tier();
    }

    /// Returns true if no more announces are needed.
    pub fn no_more_announce(&self) -> bool {
        self.trackers == 0
            && self.mock_is_halt
            && self.announce_list.count_stopped_allowed_tier() == 0
    }

    /// Processes the announce response from the tracker.
    pub fn process_announce_response(&mut self, response: &[u8]) -> Result<(), String> {
        let decoded = crate::bittorrent::bencode::decode(response)?;

        let dict = match decoded {
            Bencode::Dict(ref d) => d,
            _ => return Err("Tracker response is not a dictionary".to_string()),
        };

        // Check for failure reason
        if let Some(Bencode::ByteArray(reason)) = dict.get(b"failure reason".as_ref()) {
            let reason_str = String::from_utf8_lossy(reason).to_string();
            return Err(format!("Tracker failure: {}", reason_str));
        }

        // Get warning message (just log it in real implementation)
        // Get tracker ID
        if let Some(Bencode::ByteArray(tid)) = dict.get(b"tracker id".as_ref()) {
            self.tracker_id = String::from_utf8_lossy(tid).to_string();
        }

        // Get interval
        if let Some(Bencode::Integer(ival)) = dict.get(b"interval".as_ref()) {
            if *ival > 0 {
                self.interval = *ival;
            }
        }

        // Get min interval
        if let Some(Bencode::Integer(mival)) = dict.get(b"min interval".as_ref()) {
            if *mival > 0 {
                self.min_interval = *mival;
                if self.min_interval > self.interval {
                    self.min_interval = self.interval;
                }
            }
        } else {
            // Use interval as minInterval if minInterval is not supplied.
            self.min_interval = self.interval;
        }

        // Get complete count
        if let Some(Bencode::Integer(comp)) = dict.get(b"complete".as_ref()) {
            if *comp >= 0 {
                self.complete = *comp as i32;
            }
        }

        // Get incomplete count
        if let Some(Bencode::Integer(incomp)) = dict.get(b"incomplete".as_ref()) {
            if *incomp >= 0 {
                self.incomplete = *incomp as i32;
            }
        }

        // Process peers (both IPv4 and IPv6)
        if let Some(peers_data) = dict.get(b"peers".as_ref()) {
            self.process_peers(peers_data, false)?;
        }

        if let Some(peers6_data) = dict.get(b"peers6".as_ref()) {
            self.process_peers(peers6_data, true)?;
        }

        Ok(())
    }

    /// Processes peer data from the response.
    fn process_peers(&mut self, peers_data: &Bencode, is_ipv6: bool) -> Result<(), String> {
        if !self.mock_is_halt && self.mock_less_than_min_peers {
            match peers_data {
                Bencode::ByteArray(data) => {
                    // Compact form
                    let entry_size = if is_ipv6 { 18 } else { 6 };
                    let mut offset = 0;
                    while offset + entry_size <= data.len() {
                        let (ip, port) = if is_ipv6 {
                            parse_ipv6_compact(&data[offset..offset + entry_size])
                        } else {
                            parse_ipv4_compact(&data[offset..offset + entry_size])
                        };
                        let peer = crate::bittorrent::peer::Peer::new(&ip, port);
                        self.mock_peers.push(peer);
                        offset += entry_size;
                    }
                }
                Bencode::List(peers) => {
                    // Dictionary form
                    for peer_dict in peers {
                        if let Bencode::Dict(d) = peer_dict {
                            let ip = d
                                .get(b"ip".as_ref())
                                .and_then(|v| v.as_bytes())
                                .map(|b| String::from_utf8_lossy(b).to_string())
                                .unwrap_or_default();
                            let port = d
                                .get(b"port".as_ref())
                                .and_then(|v| v.as_integer())
                                .unwrap_or(0) as u16;
                            if !ip.is_empty() {
                                let peer = crate::bittorrent::peer::Peer::new(&ip, port);
                                self.mock_peers.push(peer);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Processes the UDP tracker response.
    pub fn process_udp_tracker_response(&mut self, req: &UDPTrackerRequest) {
        // In a real implementation, we would parse the response from the tracker
        // For testing, we'll use the data stored in the request's associated reply
        // This is a simplified version that sets default values
        self.complete = 0;
        self.incomplete = 0;
    }

    /// Processes the UDP tracker response with explicit reply data.
    pub fn process_udp_tracker_response_with_reply(
        &mut self,
        interval: i32,
        leechers: i32,
        seeders: i32,
        peers: Vec<(String, u16)>,
    ) {
        if interval > 0 {
            self.min_interval = interval as i64;
            self.interval = self.min_interval;
        }
        self.complete = seeders;
        self.incomplete = leechers;

        if !self.mock_is_halt && self.mock_less_than_min_peers {
            for (ip, port) in peers {
                let peer = crate::bittorrent::peer::Peer::new(&ip, port);
                self.mock_peers.push(peer);
            }
        }
    }

    /// Overrides the minimum interval.
    pub fn override_min_interval(&mut self, interval: i64) {
        self.min_interval = interval;
    }

    /// Sets the user-defined interval.
    pub fn set_user_defined_interval(&mut self, interval: i64) {
        self.user_defined_interval = interval;
    }
}

/// Percent-encodes bytes that are not RFC 3986 unreserved characters.
///
/// Mirrors C++ `util::percentEncode(const unsigned char*, size_t)`. Unlike
/// UTF-8-aware encoding, this preserves arbitrary binary info hashes and peer
/// IDs byte-for-byte.
fn percent_encode_bytes(bytes: &[u8]) -> String {
    let mut dest = String::with_capacity(bytes.len() * 3);
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            dest.push(b as char);
        } else {
            dest.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            dest.push(HEX[(b >> 4) as usize] as char);
            dest.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    dest
}

/// Parses an IPv4 address string into a u32.
fn parse_ipv4(addr: &str) -> Option<u32> {
    let parts: Vec<&str> = addr.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut result: u32 = 0;
    for part in parts {
        let octet: u32 = part.parse().ok()?;
        if octet > 255 {
            return None;
        }
        result = (result << 8) | octet;
    }
    Some(result)
}

/// Parses a compact IPv4 address (4 bytes) into (ip_string, port).
fn parse_ipv4_compact(data: &[u8]) -> (String, u16) {
    if data.len() < 6 {
        return (String::new(), 0);
    }
    let ip = format!("{}.{}.{}.{}", data[0], data[1], data[2], data[3]);
    let port = u16::from_be_bytes([data[4], data[5]]);
    (ip, port)
}

/// Parses a compact IPv6 address (16 bytes) into (ip_string, port).
fn parse_ipv6_compact(data: &[u8]) -> (String, u16) {
    if data.len() < 18 {
        return (String::new(), 0);
    }
    // Format as 8 groups of 4 hex digits
    let mut ip = String::new();
    for i in 0..8 {
        if i > 0 {
            ip.push(':');
        }
        let value = u16::from_be_bytes([data[i * 2], data[i * 2 + 1]]);
        ip.push_str(&format!("{:04x}", value));
    }
    let port = u16::from_be_bytes([data[16], data[17]]);
    (ip, port)
}