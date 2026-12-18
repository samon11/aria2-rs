// Migrated from aria2 test/UTPexExtensionMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::helper::pack_compact;
use aria2_rs::bittorrent::ut_pex_extension_message::{
    PexPeer, PexPeerStorage, UTPexExtensionMessage, DEFAULT_MAX_DROPPED_PEER,
    DEFAULT_MAX_FRESH_PEER,
};

/// Mirrors the C++ `MockPeerStorage`: collects every peer added through
/// [`PexPeerStorage::add_peer`] (the C++ mock stores them as "unused
/// peers"). The peer list is a shared handle so the test can inspect it
/// while the storage is held as a trait object.
#[derive(Default)]
struct MockPeerStorage {
    unused_peers: Rc<RefCell<Vec<PexPeer>>>,
}

impl PexPeerStorage for MockPeerStorage {
    fn add_peer(&mut self, peer: &PexPeer) {
        self.unused_peers.borrow_mut().push(peer.clone());
    }
}

/// Mirrors UTPexExtensionMessageTest::testGetExtensionMessageID.
///
/// Creates a UTPexExtensionMessage with ID 1. Asserts that
/// get_extension_message_id() returns 1.
#[test]
fn test_get_extension_message_id() {
    let msg = UTPexExtensionMessage::new(1);
    assert_eq!(msg.get_extension_message_id(), 1);
}

/// Mirrors UTPexExtensionMessageTest::testGetExtensionName.
///
/// Creates a UTPexExtensionMessage with ID 1. Asserts that
/// get_extension_name() returns "ut_pex".
#[test]
fn test_get_extension_name() {
    let msg = UTPexExtensionMessage::new(1);
    assert_eq!(msg.get_extension_name(), "ut_pex");
}

/// Mirrors UTPexExtensionMessageTest::testGetBencodedData.
///
/// Creates a UTPexExtensionMessage with ID 1. Adds 4 IPv4 peers (2
/// fresh, 2 dropped) and 2 IPv6 peers (1 fresh, 1 dropped). Builds the
/// expected bencoded payload with added, added.f, added6, added6.f,
/// dropped, and dropped6 sections using packcompact encoding. Asserts
/// that get_payload() matches the expected bytes.
#[test]
fn test_get_bencoded_data() {
    let mut msg = UTPexExtensionMessage::new(1);
    let mut p1 = PexPeer::new("192.168.0.1", 6881);
    p1.set_seeder(true); // added seeder, check add.f flag
    assert!(msg.add_fresh_peer(&p1));
    let p2 = PexPeer::new("10.1.1.2", 9999);
    assert!(msg.add_fresh_peer(&p2));
    let mut p3 = PexPeer::new("192.168.0.2", 6882);
    p3.start_drop();
    assert!(msg.add_dropped_peer(&p3));
    let mut p4 = PexPeer::new("10.1.1.3", 10000);
    p4.start_drop();
    assert!(msg.add_dropped_peer(&p4));

    let p5 = PexPeer::new("1002:1035:4527:3546:7854:1237:3247:3217", 6881);
    assert!(msg.add_fresh_peer(&p5));
    let mut p6 = PexPeer::new("2001:db8:bd05:1d2:288a:1fc0:1:10ee", 6882);
    p6.start_drop();
    assert!(msg.add_dropped_peer(&p6));

    let pack = |peer: &PexPeer| {
        let mut compact = [0u8; 18];
        let len = pack_compact(&mut compact, peer.get_ip_address(), peer.get_port());
        compact[..len].to_vec()
    };
    let (c1, c2, c3, c4, c5, c6) = (pack(&p1), pack(&p2), pack(&p3), pack(&p4), pack(&p5), pack(&p6));
    assert_eq!(c1.len(), 6);
    assert_eq!(c5.len(), 18);

    let mut expected = b"d5:added12:".to_vec();
    expected.extend_from_slice(&c1);
    expected.extend_from_slice(&c2);
    expected.extend_from_slice(b"7:added.f2:\x02\x00");
    expected.extend_from_slice(b"6:added618:");
    expected.extend_from_slice(&c5);
    expected.extend_from_slice(b"8:added6.f1:\x00");
    expected.extend_from_slice(b"7:dropped12:");
    expected.extend_from_slice(&c3);
    expected.extend_from_slice(&c4);
    expected.extend_from_slice(b"8:dropped618:");
    expected.extend_from_slice(&c6);
    expected.push(b'e');

    assert_eq!(msg.get_payload(), expected);
}

/// Mirrors UTPexExtensionMessageTest::testToString.
///
/// Creates a UTPexExtensionMessage with ID 1. Adds 2 fresh peers (one
/// with the seeder flag) and 2 dropped peers. Asserts that to_string()
/// returns "ut_pex added=2, dropped=2".
#[test]
fn test_to_string() {
    let mut msg = UTPexExtensionMessage::new(1);
    let mut p1 = PexPeer::new("192.168.0.1", 6881);
    p1.set_seeder(true); // added seeder, check add.f flag
    msg.add_fresh_peer(&p1);
    let p2 = PexPeer::new("10.1.1.2", 9999);
    msg.add_fresh_peer(&p2);
    let mut p3 = PexPeer::new("192.168.0.2", 6882);
    p3.start_drop();
    msg.add_dropped_peer(&p3);
    let mut p4 = PexPeer::new("10.1.1.3", 10000);
    p4.start_drop();
    msg.add_dropped_peer(&p4);
    assert_eq!(msg.to_string_repr(), "ut_pex added=2, dropped=2");
}

/// Mirrors UTPexExtensionMessageTest::testDoReceivedAction.
///
/// Creates a UTPexExtensionMessage with ID 1. Adds 2 fresh peers (IPv4
/// and IPv6) and 2 dropped peers (IPv4 and IPv6). Sets a
/// MockPeerStorage. Calls do_received_action(). Asserts that
/// peer_storage has 4 unused peers with the correct IP addresses and
/// ports.
#[test]
fn test_do_received_action() {
    let mut msg = UTPexExtensionMessage::new(1);
    let mut p1 = PexPeer::new("192.168.0.1", 6881);
    p1.set_seeder(true); // added seeder, check add.f flag
    msg.add_fresh_peer(&p1);
    let p2 = PexPeer::new("1002:1035:4527:3546:7854:1237:3247:3217", 9999);
    msg.add_fresh_peer(&p2);
    let mut p3 = PexPeer::new("192.168.0.2", 6882);
    p3.start_drop();
    msg.add_dropped_peer(&p3);
    let mut p4 = PexPeer::new("2001:db8:bd05:1d2:288a:1fc0:1:10ee", 10000);
    p4.start_drop();
    msg.add_dropped_peer(&p4);

    let unused_peers: Rc<RefCell<Vec<PexPeer>>> = Rc::new(RefCell::new(Vec::new()));
    let peer_storage: Rc<RefCell<dyn PexPeerStorage>> = Rc::new(RefCell::new(MockPeerStorage {
        unused_peers: Rc::clone(&unused_peers),
    }));
    msg.set_peer_storage(Rc::clone(&peer_storage));

    msg.do_received_action().expect("do_received_action");

    let peers = unused_peers.borrow();
    assert_eq!(peers.len(), 4);
    assert_eq!(peers[0].get_ip_address(), "192.168.0.1");
    assert_eq!(peers[0].get_port(), 6881);
    assert_eq!(
        peers[1].get_ip_address(),
        "1002:1035:4527:3546:7854:1237:3247:3217"
    );
    assert_eq!(peers[1].get_port(), 9999);
    assert_eq!(peers[2].get_ip_address(), "192.168.0.2");
    assert_eq!(
        peers[3].get_ip_address(),
        "2001:db8:bd05:1d2:288a:1fc0:1:10ee"
    );
}

/// Mirrors UTPexExtensionMessageTest::testCreate.
///
/// Builds a raw byte buffer containing the extension message ID byte
/// (1) followed by a bencoded dictionary with added, added.f, added6,
/// added6.f, dropped, and dropped6 sections. Calls
/// UTPexExtensionMessage::create() with this data. Asserts the message
/// has extension ID 1, 3 fresh peers, and 3 dropped peers with correct
/// IP addresses and ports. Also tests that calling create() with
/// empty data returns an error.
#[test]
fn test_create() {
    let pack = |addr: &str, port: u16| {
        let mut compact = [0u8; 18];
        let len = pack_compact(&mut compact, addr, port);
        compact[..len].to_vec()
    };
    let c1 = pack("192.168.0.1", 6881);
    let c2 = pack("10.1.1.2", 9999);
    let c3 = pack("192.168.0.2", 6882);
    let c4 = pack("10.1.1.3", 10000);
    let c5 = pack("1002:1035:4527:3546:7854:1237:3247:3217", 6997);
    let c6 = pack("2001:db8:bd05:1d2:288a:1fc0:1:10ee", 6998);

    let mut data = vec![1u8];
    data.extend_from_slice(b"d5:added12:");
    data.extend_from_slice(&c1);
    data.extend_from_slice(&c2);
    data.extend_from_slice(b"7:added.f2:\x02\x00");
    data.extend_from_slice(b"6:added618:");
    data.extend_from_slice(&c5);
    data.extend_from_slice(b"8:added6.f1:\x00");
    data.extend_from_slice(b"7:dropped12:");
    data.extend_from_slice(&c3);
    data.extend_from_slice(&c4);
    data.extend_from_slice(b"8:dropped618:");
    data.extend_from_slice(&c6);
    data.push(b'e');

    let msg = UTPexExtensionMessage::create(&data).expect("create");
    assert_eq!(msg.get_extension_message_id(), 1);
    assert_eq!(msg.get_fresh_peers().len(), 3);
    assert_eq!(msg.get_fresh_peers()[0].get_ip_address(), "192.168.0.1");
    assert_eq!(msg.get_fresh_peers()[0].get_port(), 6881);
    assert_eq!(msg.get_fresh_peers()[1].get_ip_address(), "10.1.1.2");
    assert_eq!(msg.get_fresh_peers()[1].get_port(), 9999);
    assert_eq!(
        msg.get_fresh_peers()[2].get_ip_address(),
        "1002:1035:4527:3546:7854:1237:3247:3217"
    );
    assert_eq!(msg.get_fresh_peers()[2].get_port(), 6997);

    assert_eq!(msg.get_dropped_peers().len(), 3);
    assert_eq!(msg.get_dropped_peers()[0].get_ip_address(), "192.168.0.2");
    assert_eq!(msg.get_dropped_peers()[0].get_port(), 6882);
    assert_eq!(msg.get_dropped_peers()[1].get_ip_address(), "10.1.1.3");
    assert_eq!(msg.get_dropped_peers()[1].get_port(), 10000);
    assert_eq!(
        msg.get_dropped_peers()[2].get_ip_address(),
        "2001:db8:bd05:1d2:288a:1fc0:1:10ee"
    );
    assert_eq!(msg.get_dropped_peers()[2].get_port(), 6998);

    // 0 length data must fail.
    let result = UTPexExtensionMessage::create(b"");
    assert!(result.is_err());
}

/// Mirrors UTPexExtensionMessageTest::testAddFreshPeer.
///
/// Creates a UTPexExtensionMessage with ID 1. Adds a fresh peer
/// (192.168.0.1:6881) - asserts add_fresh_peer returns true. Adds a
/// peer whose first_contact_time is 61 seconds in the past - asserts
/// add_fresh_peer returns false (peer is too old). Adds an incoming
/// peer - asserts add_fresh_peer returns false.
#[test]
fn test_add_fresh_peer() {
    let mut msg = UTPexExtensionMessage::new(1);
    let p1 = PexPeer::new("192.168.0.1", 6881);
    assert!(msg.add_fresh_peer(&p1));
    let mut p2 = PexPeer::new("10.1.1.2", 9999);
    p2.set_first_contact_time(
        Instant::now()
            .checked_sub(Duration::from_secs(61))
            .unwrap(),
    );
    assert!(!msg.add_fresh_peer(&p2));
    let p3 = PexPeer::new_incoming("10.1.1.3", 9999);
    assert!(!msg.add_fresh_peer(&p3));
}

/// Mirrors UTPexExtensionMessageTest::testAddDroppedPeer.
///
/// Creates a UTPexExtensionMessage with ID 1. Adds a peer that has not
/// been dropped - asserts add_dropped_peer returns false. Marks a peer
/// as dropped (startDrop) and adds it as fresh - asserts add_fresh_peer
/// returns true. Marks another peer as dropped and incoming - asserts
/// add_dropped_peer returns false.
#[test]
fn test_add_dropped_peer() {
    let mut msg = UTPexExtensionMessage::new(1);
    let p1 = PexPeer::new("192.168.0.1", 6881);
    assert!(!msg.add_dropped_peer(&p1));
    let mut p2 = PexPeer::new("10.1.1.2", 9999);
    p2.start_drop();
    assert!(msg.add_fresh_peer(&p2));
    let mut p3 = PexPeer::new_incoming("10.1.1.3", 9999);
    p3.start_drop();
    assert!(!msg.add_dropped_peer(&p3));
}

/// Mirrors UTPexExtensionMessageTest::testFreshPeersAreFull.
///
/// Creates a UTPexExtensionMessage with ID 1. Asserts that
/// max_fresh_peer is 50 (default). Sets max_fresh_peer to 2. Adds one
/// peer - asserts fresh_peers_are_full() is false. Adds a second peer
/// - asserts fresh_peers_are_full() is true. Adds a third peer (over
/// the limit) - asserts fresh_peers_are_full() is still true.
#[test]
fn test_fresh_peers_are_full() {
    let mut msg = UTPexExtensionMessage::new(1);
    assert_eq!(msg.get_max_fresh_peer(), DEFAULT_MAX_FRESH_PEER);
    assert_eq!(DEFAULT_MAX_FRESH_PEER, 50);
    msg.set_max_fresh_peer(2);
    let p1 = PexPeer::new("192.168.0.1", 6881);
    assert!(msg.add_fresh_peer(&p1));
    assert!(!msg.fresh_peers_are_full());
    let p2 = PexPeer::new("10.1.1.2", 9999);
    assert!(msg.add_fresh_peer(&p2));
    assert!(msg.fresh_peers_are_full());
    let p3 = PexPeer::new("10.1.1.3", 9999);
    assert!(msg.add_fresh_peer(&p3));
    assert!(msg.fresh_peers_are_full());
}

/// Mirrors UTPexExtensionMessageTest::testDroppedPeersAreFull.
///
/// Creates a UTPexExtensionMessage with ID 1. Asserts that
/// max_dropped_peer is 50 (default). Sets max_dropped_peer to 2. Adds
/// one dropped peer - asserts dropped_peers_are_full() is false. Adds a
/// second dropped peer - asserts dropped_peers_are_full() is true. Adds
/// a third dropped peer (over the limit) - asserts
/// dropped_peers_are_full() is still true.
#[test]
fn test_dropped_peers_are_full() {
    let mut msg = UTPexExtensionMessage::new(1);
    assert_eq!(msg.get_max_dropped_peer(), DEFAULT_MAX_DROPPED_PEER);
    assert_eq!(DEFAULT_MAX_DROPPED_PEER, 50);
    msg.set_max_dropped_peer(2);
    let mut p1 = PexPeer::new("192.168.0.1", 6881);
    p1.start_drop();
    assert!(msg.add_dropped_peer(&p1));
    assert!(!msg.dropped_peers_are_full());
    let mut p2 = PexPeer::new("10.1.1.2", 9999);
    p2.start_drop();
    assert!(msg.add_dropped_peer(&p2));
    assert!(msg.dropped_peers_are_full());
    let mut p3 = PexPeer::new("10.1.1.3", 9999);
    p3.start_drop();
    assert!(msg.add_dropped_peer(&p3));
    assert!(msg.dropped_peers_are_full());
}