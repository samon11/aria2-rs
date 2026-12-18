// Migrated from aria2-src/test/PeerConnectionTest.cc

use aria2_rs::bittorrent::peer_connection::{PeerConnection, MAX_BUFFER_CAPACITY};

#[test]
fn test_reserve_buffer() {
    // C++ constructs PeerConnection(1, null Peer, null SocketCore);
    // in Rust the null dependencies are simply omitted.
    let mut con = PeerConnection::new(1);
    con.preset_buffer(b"foo");
    assert_eq!(con.get_buffer_capacity(), MAX_BUFFER_CAPACITY);
    assert_eq!(con.get_buffer_length(), 3);

    let new_length: usize = 128 * 1024; // 128_k
    con.reserve_buffer(new_length);

    assert_eq!(con.get_buffer_capacity(), new_length);
    assert_eq!(con.get_buffer_length(), 3);
    assert_eq!(&con.get_buffer()[..3], b"foo");
}