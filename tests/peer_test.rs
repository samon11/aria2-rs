// Migrated from aria2-src/test/PeerTest.cc

use aria2_rs::bittorrent::peer::Peer;

/// Mirrors PeerTest::setUp: Peer("localhost", 6969) with a session
/// resource of 1_k piece length and 1_m total length.
fn setup() -> Peer {
    let mut peer = Peer::new("localhost", 6969);
    peer.allocate_session_resource(1024, 1024 * 1024);
    peer
}

#[test]
fn test_peer_allowed_index_set() {
    // Mirrors PeerTest::testPeerAllowedIndexSet.
    let mut peer = setup();
    assert!(!peer.is_in_peer_allowed_index_set(0));
    peer.add_peer_allowed_index(0);
    assert!(peer.is_in_peer_allowed_index_set(0));
}

#[test]
fn test_am_allowed_index_set() {
    // Mirrors PeerTest::testAmAllowedIndexSet.
    let mut peer = setup();
    assert!(!peer.is_in_am_allowed_index_set(0));
    peer.add_am_allowed_index(0);
    assert!(peer.is_in_am_allowed_index_set(0));
}

#[test]
fn test_count_seeder() {
    // Mirrors PeerTest::testCountSeeder. The C++ countSeeder() free
    // function counts peers whose bitfield marks every piece as done;
    // in Rust this is expressed by filtering on Peer::is_seeder.
    let hosts = [
        "192.168.0.1",
        "192.168.0.2",
        "192.168.0.3",
        "192.168.0.4",
        "192.168.0.5",
    ];
    let mut peers: Vec<Peer> = hosts
        .iter()
        .map(|host| {
            let mut peer = Peer::new(host, 7000);
            peer.allocate_session_resource(1024, 8 * 1024);
            peer
        })
        .collect();

    // C++: setBitfield(&[0xff], 1) on peers 1, 3 and 4 makes them seeders.
    peers[1].set_all_bitfield();
    peers[3].set_all_bitfield();
    peers[4].set_all_bitfield();

    let seeder_count = peers.iter().filter(|p| p.is_seeder()).count();
    assert_eq!(seeder_count, 3);
}