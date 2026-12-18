// Migrated from aria2-src/test/DefaultPeerStorageTest.cc
//
// DefaultPeerStorage tracks unused/used/dropped BitTorrent peers: adding,
// checking out, returning and deleting peers, plus a "bad peer" list.
// The implementation lives in aria2_rs::default_peer_storage (also
// re-exported as aria2_rs::bittorrent::peer_storage::DefaultPeerStorage).
//
// One deliberate deviation from the C++ original: the per-peer session
// state that C++ Peer holds (usedBy cuid, disconnectedGracefully, incoming,
// drop start time) is kept in a side table inside the storage, keyed by
// peer identity, because src/bittorrent/peer.rs is out of scope for this
// task. The observable behavior of every test below is preserved.
//
// C++ setUp: a fresh Option and BtRuntime per test; peers are
// Peer("192.168.0.x", port) shared pointers.

use std::rc::Rc;

use aria2_rs::bt_runtime::BtRuntime;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::default_peer_storage::DefaultPeerStorage;

const M: i64 = 1024 * 1024;

/// Mirrors DefaultPeerStorageTest::testCountAllPeer.
///
/// A fresh storage reports count_all_peer() == 0. After adding two peers
/// (192.168.0.1:6889, 192.168.0.1:6890) the count is 2. Checking one peer
/// out moves it from the unused to the used pool, so the total stays 2.
/// Returning it removes it from the used pool without putting it back, so
/// the total drops to 1.
#[test]
fn test_count_all_peer() {
    let mut ps = DefaultPeerStorage::new();

    assert_eq!(ps.count_all_peer(), 0);
    for i in 0..2 {
        let peer = Rc::new(Peer::new("192.168.0.1", (6889 + i) as u16));
        ps.add_peer(&peer);
    }
    assert_eq!(ps.count_all_peer(), 2);
    let peer = ps.checkout_peer(1).unwrap();
    assert_eq!(ps.count_all_peer(), 2);
    ps.return_peer(&peer);
    assert_eq!(ps.count_all_peer(), 1);
}

/// Mirrors DefaultPeerStorageTest::testDeleteUnusedPeer.
///
/// Add three peers (192.168.0.1/2/3, port 6889). delete_unused_peer(2)
/// removes the two most recently added (the C++ deque pops from the back),
/// leaving exactly one unused peer whose IP is "192.168.0.1". Then
/// delete_unused_peer(100) removes everything.
#[test]
fn test_delete_unused_peer() {
    let mut ps = DefaultPeerStorage::new();

    let peer1 = Rc::new(Peer::new("192.168.0.1", 6889));
    let peer2 = Rc::new(Peer::new("192.168.0.2", 6889));
    let peer3 = Rc::new(Peer::new("192.168.0.3", 6889));

    assert!(ps.add_peer(&peer1));
    assert!(ps.add_peer(&peer2));
    assert!(ps.add_peer(&peer3));

    ps.delete_unused_peer(2);

    assert_eq!(ps.get_unused_peers().len(), 1);
    assert_eq!(ps.get_unused_peers()[0].get_ip(), "192.168.0.1");

    ps.delete_unused_peer(100);
    assert!(ps.get_unused_peers().is_empty());
}

/// Mirrors DefaultPeerStorageTest::testAddPeer.
///
/// With max_peer_list_size = 2 and a BtRuntime set: adding 192.168.0.1 and
/// 192.168.0.2 succeeds, adding 192.168.0.3 fails (list full). The unused
/// list holds 2 peers ordered by insertion ("192.168.0.1" first). Adding a
/// duplicate (192.168.0.2 again) fails, and adding 192.168.0.3 still fails;
/// the unused list is unchanged. After checkout_peer(1) (returns
/// 192.168.0.1), adding 192.168.0.1 again fails (it is a used peer now).
#[test]
fn test_add_peer() {
    let mut ps = DefaultPeerStorage::new();
    let bt_runtime = Rc::new(BtRuntime::new());
    ps.set_max_peer_list_size(2);
    ps.set_bt_runtime(bt_runtime);

    let peer1 = Rc::new(Peer::new("192.168.0.1", 6889));
    let peer2 = Rc::new(Peer::new("192.168.0.2", 6889));
    let peer3 = Rc::new(Peer::new("192.168.0.3", 6889));

    assert!(ps.add_peer(&peer1));
    assert!(ps.add_peer(&peer2));
    assert!(!ps.add_peer(&peer3));

    assert_eq!(ps.get_unused_peers().len(), 2);
    assert_eq!(ps.get_unused_peers()[0].get_ip(), "192.168.0.1");

    assert!(!ps.add_peer(&peer2));
    assert!(!ps.add_peer(&peer3));

    assert_eq!(ps.get_unused_peers().len(), 2);
    assert_eq!(ps.get_unused_peers()[0].get_ip(), "192.168.0.1");

    assert_eq!(
        ps.checkout_peer(1).unwrap().get_ip(),
        peer1.get_ip()
    );
    assert!(!ps.add_peer(&peer1));
}

/// Mirrors DefaultPeerStorageTest::testAddAndCheckoutPeer.
///
/// peer2 and peer3 deliberately share address 192.168.0.2:6889. Add peer1
/// and peer2: 2 unused peers. checkout_peer(1) returns peer1
/// (192.168.0.1), leaving 1 unused. add_and_checkout_peer(peer1, 2) fails
/// because peer1 is already checked out. add_and_checkout_peer(peer3, 2)
/// succeeds: the unused peer with the same address (peer2) is replaced by
/// peer3, which is checked out and returned (same object identity).
#[test]
fn test_add_and_checkout_peer() {
    let mut ps = DefaultPeerStorage::new();
    let bt_runtime = Rc::new(BtRuntime::new());

    ps.set_bt_runtime(bt_runtime);

    let peer1 = Rc::new(Peer::new("192.168.0.1", 6889));
    // peer2 and peer3 have the same address and port deliberately.
    let peer2 = Rc::new(Peer::new("192.168.0.2", 6889));
    let peer3 = Rc::new(Peer::new("192.168.0.2", 6889));

    assert!(ps.add_peer(&peer1));
    assert!(ps.add_peer(&peer2));
    assert_eq!(ps.get_unused_peers().len(), 2);

    let used_peer = ps.checkout_peer(1).unwrap();

    assert_eq!(ps.get_unused_peers().len(), 1);
    assert_eq!(used_peer.get_ip(), peer1.get_ip());
    // Since peer1 is already used, this fails.
    assert!(ps.add_and_checkout_peer(&peer1, 2).is_none());
    assert_eq!(ps.get_unused_peers().len(), 1);

    // Since peer2 is not used yet, this succeeds.
    let used_peer = ps.add_and_checkout_peer(&peer3, 2).unwrap();

    assert_eq!(ps.get_unused_peers().len(), 0);
    assert_eq!(used_peer.get_ip(), peer2.get_ip());
    assert!(Rc::ptr_eq(&used_peer, &peer3));
}

/// Mirrors DefaultPeerStorageTest::testIsPeerAvailable.
///
/// A fresh storage with a BtRuntime reports is_peer_available() == false.
/// After adding one peer it is true; after checking that peer out it is
/// false again.
#[test]
fn test_is_peer_available() {
    let mut ps = DefaultPeerStorage::new();
    ps.set_bt_runtime(Rc::new(BtRuntime::new()));
    let peer1 = Rc::new(Peer::new("192.168.0.1", 6889));

    assert!(!ps.is_peer_available());
    ps.add_peer(&peer1);
    assert!(ps.is_peer_available());
    assert!(ps.checkout_peer(1).is_some());
    assert!(!ps.is_peer_available());
}

/// Mirrors DefaultPeerStorageTest::testCheckoutPeer.
///
/// Add three peers (192.168.0.1/2/3, port 1000). checkout_peer(i + 1) for
/// i in 0..3 returns the peers in insertion order (same IP). Checking out
/// one more than available (checkout_peer(4)) yields no peer.
#[test]
fn test_checkout_peer() {
    let mut ps = DefaultPeerStorage::new();

    let peers: Vec<Rc<Peer>> = vec![
        Rc::new(Peer::new("192.168.0.1", 1000)),
        Rc::new(Peer::new("192.168.0.2", 1000)),
        Rc::new(Peer::new("192.168.0.3", 1000)),
    ];

    for peer in &peers {
        ps.add_peer(peer);
    }

    for (i, peer) in peers.iter().enumerate() {
        let p = ps.checkout_peer(i as i64 + 1).unwrap();
        assert_eq!(p.get_ip(), peer.get_ip());
    }
    assert!(ps.checkout_peer(peers.len() as i64 + 1).is_none());
}

/// Mirrors DefaultPeerStorageTest::testReturnPeer.
///
/// peer1 = ("192.168.0.1", 0), peer2 = ("192.168.0.2", 6889) marked
/// disconnected gracefully, peer3 = ("192.168.0.1", 6889); all with session
/// resources allocated (1MiB chunk length, 10MiB total). After adding all
/// three, checkouts 1..3 succeed and get_used_peers() holds 3 peers.
///
/// return_peer(peer2): peer2 is active and disconnected gracefully, so it
/// is removed from the used peers (size 2) and moved to the dropped peers
/// (size 1).
///
/// return_peer(peer1): peer1 is active but did not disconnect gracefully,
/// so it is simply removed from the used peers (size 1) and the dropped
/// list is unchanged (still 1).
#[test]
fn test_return_peer() {
    let mut ps = DefaultPeerStorage::new();

    let mut peer1_raw = Peer::new("192.168.0.1", 0);
    peer1_raw.allocate_session_resource(M as usize, (10 * M) as usize);
    let peer1 = Rc::new(peer1_raw);
    let mut peer2_raw = Peer::new("192.168.0.2", 6889);
    peer2_raw.allocate_session_resource(M as usize, (10 * M) as usize);
    let peer2 = Rc::new(peer2_raw);
    let mut peer3_raw = Peer::new("192.168.0.1", 6889);
    peer3_raw.allocate_session_resource(M as usize, (10 * M) as usize);
    let peer3 = Rc::new(peer3_raw);
    ps.set_disconnected_gracefully(&peer2, true);
    ps.add_peer(&peer1);
    ps.add_peer(&peer2);
    ps.add_peer(&peer3);
    for i in 1..=3 {
        assert!(ps.checkout_peer(i).is_some());
    }
    assert_eq!(ps.get_used_peers().len(), 3);

    // peer2 removed from the container
    ps.return_peer(&peer2);
    assert_eq!(ps.get_used_peers().len(), 2);
    assert!(!ps.get_used_peers().iter().any(|p| Rc::ptr_eq(p, &peer2)));
    assert_eq!(ps.get_dropped_peers().len(), 1);

    // peer1 removed from the container
    ps.return_peer(&peer1);
    assert_eq!(ps.get_used_peers().len(), 1);
    assert!(!ps.get_used_peers().iter().any(|p| Rc::ptr_eq(p, &peer1)));
    assert_eq!(ps.get_dropped_peers().len(), 1);
}

/// Mirrors DefaultPeerStorageTest::testOnErasingPeer.
///
/// The C++ test body is an empty placeholder ("// test this") with no
/// assertions. It is kept as a no-op for parity; no library code required.
#[test]
fn test_on_erasing_peer() {
    // Intentionally empty: the C++ testOnErasingPeer has no assertions.
}

/// Mirrors DefaultPeerStorageTest::testAddBadPeer.
///
/// add_bad_peer("192.168.0.1") makes is_bad_peer("192.168.0.1") true while
/// is_bad_peer("192.168.0.2") stays false.
#[test]
fn test_add_bad_peer() {
    let mut ps = DefaultPeerStorage::new();
    ps.add_bad_peer("192.168.0.1");
    assert!(ps.is_bad_peer("192.168.0.1"));
    assert!(!ps.is_bad_peer("192.168.0.2"));
}