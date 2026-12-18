//! Migrated from aria2 `DefaultPeerStorage.h` / `DefaultPeerStorage.cc`.
//!
//! Tracks the BitTorrent peer pool: unused (not checked out) peers, used
//! (checked out) peers, dropped peers and the "bad peer" list, plus the
//! checkout/return bookkeeping.
//!
//! One deliberate deviation from the C++ original: the per-peer session
//! state that C++ `Peer` holds (`usedBy` cuid, `disconnectedGracefully`,
//! `incoming`, drop start time) cannot be added to the migrated [`Peer`]
//! type in this task (`src/bittorrent/peer.rs` is out of scope), so it is
//! kept here in a side table keyed by peer identity. The observable
//! behaviour of every migrated `DefaultPeerStorageTest` method is
//! preserved.
//!
//! The choking algorithm (`BtSeederStateChoke` / `BtLeecherStateChoke`) is
//! not migrated yet, so [`PeerStorage::execute_choke`] is a no-op and
//! `chokeRoundIntervalElapsed` is omitted.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use crate::bt_runtime::BtRuntime;
use crate::bittorrent::peer::Peer;
use crate::bittorrent::peer_storage::PeerStorage;
use crate::simple_randomizer::SimpleRandomizer;
use crate::timer::Timer;

/// C++ anonymous-namespace constant in DefaultPeerStorage.cc.
const MAX_PEER_LIST_SIZE: usize = 512;

/// Maximum number of dropped peers kept (C++ `addDroppedPeer` cap).
const MAX_DROPPED_PEERS: usize = 50;

/// Per-peer session state, see the module documentation.
struct PeerState {
    /// Keeps the peer alive so that the pointer-based key cannot be
    /// recycled while this entry exists.
    #[allow(dead_code)]
    peer: Rc<Peer>,
    /// The CUID that checked this peer out (C++ `Peer::cuid_`).
    used_by: i64,
    /// C++ `Peer::disconnectedGracefully_`.
    disconnected_gracefully: bool,
    /// C++ `Peer::incoming_`.
    incoming: bool,
    /// C++ `Peer::dropStartTime_`, set by `startDrop`.
    #[allow(dead_code)]
    drop_start_time: Option<Timer>,
}

/// The default peer storage implementation.
///
/// Mirrors the C++ `DefaultPeerStorage` class.
pub struct DefaultPeerStorage {
    #[allow(dead_code)]
    bt_runtime: Option<Rc<BtRuntime>>,
    max_peer_list_size: usize,
    /// Contains (ip address, port) pairs to ensure that no duplicate peers
    /// are stored (C++ `uniqPeers_`).
    uniq_peers: HashSet<(String, u16)>,
    /// Unused (not connected) peers, sorted by last added
    /// (C++ `unusedPeers_`).
    unused_peers: Vec<Rc<Peer>>,
    /// The peers that are checked out (C++ `usedPeers_`, a set ordered by
    /// pointer identity; here a Vec with identity-based lookups).
    used_peers: Vec<Rc<Peer>>,
    /// Dropped peers (C++ `droppedPeers_`).
    dropped_peers: Vec<Rc<Peer>>,
    /// Bad peers mapped to their expiry time (C++ `badPeers_`).
    bad_peers: HashMap<String, Timer>,
    last_bad_peer_cleaned: Timer,
    /// Per-peer session state keyed by `Rc::as_ptr` address, see the
    /// module documentation.
    peer_state: HashMap<usize, PeerState>,
}

fn state_key(peer: &Rc<Peer>) -> usize {
    Rc::as_ptr(peer) as usize
}

impl DefaultPeerStorage {
    /// Creates a new peer storage.
    ///
    /// Mirrors the C++ default constructor.
    pub fn new() -> Self {
        Self {
            bt_runtime: None,
            max_peer_list_size: MAX_PEER_LIST_SIZE,
            uniq_peers: HashSet::new(),
            unused_peers: Vec::new(),
            used_peers: Vec::new(),
            dropped_peers: Vec::new(),
            bad_peers: HashMap::new(),
            last_bad_peer_cleaned: Timer::new(),
            peer_state: HashMap::new(),
        }
    }

    /// Returns the total number of peers (unused + used).
    ///
    /// Mirrors the C++ `countAllPeer`.
    pub fn count_all_peer(&self) -> usize {
        self.unused_peers.len() + self.used_peers.len()
    }

    fn is_peer_already_added(&self, peer: &Rc<Peer>) -> bool {
        self.uniq_peers
            .contains(&(peer.get_ip().to_string(), peer.get_port()))
    }

    fn add_uniq_peer(&mut self, peer: &Rc<Peer>) {
        self.uniq_peers
            .insert((peer.get_ip().to_string(), peer.get_port()));
    }

    fn get_state(&self, peer: &Rc<Peer>) -> Option<&PeerState> {
        self.peer_state.get(&state_key(peer))
    }

    fn state_mut(&mut self, peer: &Rc<Peer>) -> &mut PeerState {
        self.peer_state
            .entry(state_key(peer))
            .or_insert_with(|| PeerState {
                peer: Rc::clone(peer),
                used_by: 0,
                disconnected_gracefully: false,
                incoming: false,
                drop_start_time: None,
            })
    }

    /// Rust adaptation of C++ `Peer::setDisconnectedGracefully(bool)`.
    ///
    /// The migrated [`Peer`] type does not carry this flag and
    /// `src/bittorrent/peer.rs` is out of scope for this task, so the flag
    /// is kept in the storage's side table, keyed by peer identity. It may
    /// be called before or after the peer is added.
    pub fn set_disconnected_gracefully(&mut self, peer: &Rc<Peer>, f: bool) {
        self.state_mut(peer).disconnected_gracefully = f;
    }

    /// Adds a peer to the unused pool.
    ///
    /// Mirrors the C++ `addPeer(const std::shared_ptr<Peer>&)`. Returns
    /// false when the unused pool is full, the peer (ip, port) is already
    /// known, or the peer's address is on the bad-peer list.
    pub fn add_peer(&mut self, peer: &Rc<Peer>) -> bool {
        if self.unused_peers.len() >= self.max_peer_list_size {
            // C++ logs: adding is rejected since the unused peer list is full.
            return false;
        }
        if self.is_peer_already_added(peer) {
            // C++ logs: adding is rejected because it has been already added.
            return false;
        }
        if self.is_bad_peer(peer.get_ip()) {
            // C++ logs: adding is rejected because it is marked bad.
            return false;
        }
        let peer_list_size = self.unused_peers.len();
        if peer_list_size >= self.max_peer_list_size {
            // Dead branch in C++ as well (the first check above already
            // returned in this case); kept for parity.
            self.delete_unused_peer(peer_list_size.saturating_sub(self.max_peer_list_size) + 1);
        }
        self.unused_peers.push(Rc::clone(peer));
        self.add_uniq_peer(peer);
        true
    }

    /// Adds a batch of peers to the unused pool.
    ///
    /// Mirrors the C++ `addPeer(const std::vector<std::shared_ptr<Peer>>&)`
    /// overload: duplicates and bad peers are skipped, and the pool is
    /// trimmed back to [`Self::max_peer_list_size`] afterwards.
    pub fn add_peers(&mut self, peers: &[Rc<Peer>]) {
        if self.unused_peers.len() < self.max_peer_list_size {
            for peer in peers {
                if self.is_peer_already_added(peer) {
                    continue;
                } else if self.is_bad_peer(peer.get_ip()) {
                    continue;
                }
                self.unused_peers.push(Rc::clone(peer));
                self.add_uniq_peer(peer);
            }
        }
        let peer_list_size = self.unused_peers.len();
        if peer_list_size > self.max_peer_list_size {
            self.delete_unused_peer(peer_list_size - self.max_peer_list_size);
        }
    }

    /// Adds the peer (if not already in the unused pool) and checks it out
    /// to `cuid`.
    ///
    /// Mirrors the C++ `addAndCheckoutPeer`. Returns `None` when a peer
    /// with the same (ip, port) is already checked out; otherwise the
    /// passed-in peer object is the one returned (a previously unused peer
    /// with a matching address is replaced by it, as in C++).
    pub fn add_and_checkout_peer(&mut self, peer: &Rc<Peer>, cuid: i64) -> Option<Rc<Peer>> {
        if self.is_peer_already_added(peer) {
            let pos = self.unused_peers.iter().position(|p| {
                p.get_ip() == peer.get_ip() && p.get_port() == peer.get_port()
            });
            let Some(pos) = pos else {
                // The peer is in usedPeers_.
                return None;
            };
            self.unused_peers.remove(pos);
        } else {
            self.add_uniq_peer(peer);
        }

        self.unused_peers.insert(0, Rc::clone(peer));

        self.checkout_peer(cuid)
    }

    /// Ensures no duplicated peer exists in the dropped list, then
    /// prepends the peer and caps the list size.
    ///
    /// Mirrors the C++ private `addDroppedPeer`.
    fn add_dropped_peer(&mut self, peer: &Rc<Peer>) {
        if let Some(pos) = self
            .dropped_peers
            .iter()
            .position(|p| p.get_ip() == peer.get_ip() && p.get_port() == peer.get_port())
        {
            self.dropped_peers.remove(pos);
        }
        self.dropped_peers.insert(0, Rc::clone(peer));
        if self.dropped_peers.len() > MAX_DROPPED_PEERS {
            self.dropped_peers.pop();
        }
    }

    /// Returns the unused peers, oldest first.
    ///
    /// Mirrors the C++ `getUnusedPeers` (which returns the internal deque
    /// by const reference; here a slice is exposed instead).
    pub fn get_unused_peers(&self) -> &[Rc<Peer>] {
        &self.unused_peers
    }

    /// Returns the used (checked out) peers.
    ///
    /// Mirrors the C++ `getUsedPeers`.
    pub fn get_used_peers(&self) -> &[Rc<Peer>] {
        &self.used_peers
    }

    /// Returns the dropped peers, most recently dropped first.
    ///
    /// Mirrors the C++ `getDroppedPeers`.
    pub fn get_dropped_peers(&self) -> &[Rc<Peer>] {
        &self.dropped_peers
    }

    /// Returns true when at least one unused peer is available.
    ///
    /// Mirrors the C++ `isPeerAvailable`.
    pub fn is_peer_available(&self) -> bool {
        !self.unused_peers.is_empty()
    }

    /// Returns true if `ipaddr` is on the bad-peer list and has not
    /// expired. Expired entries are purged (C++ erases them here).
    ///
    /// Mirrors the C++ `isBadPeer`.
    pub fn is_bad_peer(&mut self, ipaddr: &str) -> bool {
        let expired = match self.bad_peers.get(ipaddr) {
            None => return false,
            Some(&expiry) => expiry <= Timer::new(),
        };
        if expired {
            self.bad_peers.remove(ipaddr);
            false
        } else {
            true
        }
    }

    /// Marks `ipaddr` as a bad peer for a random timeout of at least 120
    /// seconds (variable, to avoid many bad peers waking up at once),
    /// purging expired entries when the last cleanup is at least an hour
    /// old.
    ///
    /// Mirrors the C++ `addBadPeer`.
    pub fn add_bad_peer(&mut self, ipaddr: &str) {
        let now = Timer::new();
        if self.last_bad_peer_cleaned.difference(&now) >= Duration::from_secs(3600) {
            self.bad_peers.retain(|_, expiry| *expiry > now);
            self.last_bad_peer_cleaned = now;
        }
        // We use variable timeout to avoid many bad peers wake up at once.
        let randomizer = SimpleRandomizer::get_instance();
        let secs = std::cmp::max(randomizer.get_random_number(601), 120);
        let mut t = Timer::new();
        t.advance(Duration::from_secs(secs as u64));
        self.bad_peers.insert(ipaddr.to_string(), t);
    }

    /// Removes up to `del_size` peers from the back of the unused pool.
    ///
    /// Mirrors the C++ `deleteUnusedPeer`.
    pub fn delete_unused_peer(&mut self, del_size: usize) {
        let mut del_size = del_size;
        while del_size > 0 && !self.unused_peers.is_empty() {
            let peer = self.unused_peers.pop();
            if let Some(peer) = peer {
                self.on_erasing_peer(&peer);
            }
            del_size -= 1;
        }
    }

    /// Checks out the oldest unused peer for `cuid`.
    ///
    /// Mirrors the C++ `checkoutPeer`. Returns `None` when no peer is
    /// available.
    pub fn checkout_peer(&mut self, cuid: i64) -> Option<Rc<Peer>> {
        if !self.is_peer_available() {
            return None;
        }
        let peer = self.unused_peers.remove(0);
        if self.get_state(&peer).map_or(0, |s| s.used_by) != 0 {
            // C++ logs a warning that the peer already has a CUID set.
        }
        self.state_mut(&peer).used_by = cuid;
        self.used_peers.push(Rc::clone(&peer));
        Some(peer)
    }

    /// Returns a checked-out peer to the pool.
    ///
    /// Mirrors the C++ `returnPeer`: only peers present in the used set are
    /// processed; the peer is removed from the used set, its session state
    /// is reset and (when it disconnected gracefully and is not an incoming
    /// peer) it is moved to the dropped list.
    pub fn return_peer(&mut self, peer: &Rc<Peer>) {
        let pos = match self.used_peers.iter().position(|p| Rc::ptr_eq(p, peer)) {
            Some(pos) => pos,
            None => {
                // C++ logs a warning: cannot find peer in usedPeers_.
                return;
            }
        };
        self.used_peers.remove(pos);
        self.on_returning_peer(peer);
        self.on_erasing_peer(peer);
    }

    /// Called when a peer is removed from the unused pool.
    ///
    /// Mirrors the C++ `onErasingPeer`: forgets the peer's (ip, port) so
    /// it can be added again later.
    pub fn on_erasing_peer(&mut self, peer: &Rc<Peer>) {
        self.uniq_peers
            .remove(&(peer.get_ip().to_string(), peer.get_port()));
    }

    /// Called when a used peer is returned.
    ///
    /// Mirrors the C++ `onReturningPeer`: active peers that disconnected
    /// gracefully (and are not incoming) are dropped; the peer's CUID is
    /// reset to 0.
    pub fn on_returning_peer(&mut self, peer: &Rc<Peer>) {
        if peer.is_active() {
            let should_drop = self
                .get_state(peer)
                .map_or(false, |s| s.disconnected_gracefully && !s.incoming);
            if should_drop {
                if let Some(state) = self.peer_state.get_mut(&state_key(peer)) {
                    // C++: peer->startDrop();
                    state.drop_start_time = Some(Timer::new());
                }
                self.add_dropped_peer(peer);
            }
            // C++ executes the choking algorithm when an unchoked,
            // interested peer disconnects; the choking algorithm is not
            // migrated yet, so execute_choke is a no-op.
            if !peer.am_choking() && peer.peer_interested() {
                self.execute_choke();
            }
        }
        // C++: peer->usedBy(0);
        if let Some(state) = self.peer_state.get_mut(&state_key(peer)) {
            state.used_by = 0;
        }
    }

    /// Sets the BitTorrent runtime.
    ///
    /// Mirrors the C++ `setBtRuntime`.
    pub fn set_bt_runtime(&mut self, bt_runtime: Rc<BtRuntime>) {
        self.bt_runtime = Some(bt_runtime);
    }

    /// Sets the maximum size of the unused peer list.
    ///
    /// Mirrors the C++ `setMaxPeerListSize`.
    pub fn set_max_peer_list_size(&mut self, max_peer_list_size: usize) {
        self.max_peer_list_size = max_peer_list_size;
    }
}

impl Default for DefaultPeerStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl PeerStorage for DefaultPeerStorage {
    fn execute_choke(&mut self) {
        // C++ delegates to BtSeederStateChoke or BtLeecherStateChoke
        // depending on PieceStorage::downloadFinished. The choking
        // algorithm is not migrated in this stage, so this is a no-op.
    }
}