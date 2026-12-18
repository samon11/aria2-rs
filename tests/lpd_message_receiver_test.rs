// Migrated from aria2 test/LpdMessageReceiverTest.cc

use aria2_rs::bittorrent::lpd_message::{from_hex, MemoryDatagramTransport};
use aria2_rs::bittorrent::lpd_message_dispatcher::create_lpd_request;
use aria2_rs::bittorrent::lpd_message_receiver::LpdMessageReceiver;

const INFO_HASH_STRING: &str = "cd41c7fdddfd034a15a04d7ff881216e01c4ceaf";
const MULTICAST_ADDR: &str = "239.192.152.143";
const MULTICAST_PORT: u16 = 6771;

/// C++ testReceiveMessage: Tests that LpdMessageReceiver correctly receives
/// and parses Local Peer Discovery multicast messages. Verifies:
/// 1. A valid LPD request is received with correct info hash and port.
/// 2. A message with a bad (truncated) info hash is rejected.
/// 3. A message with port 0 is rejected.
/// 4. When no data is available, receiveMessage returns null.
#[test]
fn test_receive_message() {
    let transport = MemoryDatagramTransport::new();
    let mut receiver = LpdMessageReceiver::new(MULTICAST_ADDR, MULTICAST_PORT);
    assert!(receiver.init(Box::new(transport.clone())));

    // 1. Valid request.
    let info_hash = from_hex(INFO_HASH_STRING).expect("valid hex info hash");
    let request = create_lpd_request(MULTICAST_ADDR, MULTICAST_PORT, &info_hash, 6000);
    transport.enqueue("192.168.0.1", request.into_bytes());
    let msg = receiver.receive_message().expect("valid message");
    assert_eq!(msg.info_hash_hex(), INFO_HASH_STRING);
    assert_eq!(msg.peer.get_port(), 6000);

    // 2. Bad infohash (19 bytes instead of 20) is rejected.
    let bad_info_hash_string = "cd41c7fdddfd034a15a04d7ff881216e01c4ce";
    let bad_info_hash = from_hex(bad_info_hash_string).expect("valid hex");
    let request = create_lpd_request(MULTICAST_ADDR, MULTICAST_PORT, &bad_info_hash, 6000);
    transport.enqueue("192.168.0.1", request.into_bytes());
    assert!(receiver.receive_message().is_none());

    // 3. Bad port (0) is rejected.
    let request = create_lpd_request(MULTICAST_ADDR, MULTICAST_PORT, &info_hash, 0);
    transport.enqueue("192.168.0.1", request.into_bytes());
    assert!(receiver.receive_message().is_none());

    // 4. No data available.
    assert!(receiver.receive_message().is_none());
}