// Migrated from aria2 test/BtHandshakeMessageTest.cc
use aria2_rs::bittorrent::bt_handshake_message::BtHandshakeMessage;

const BTPSTR: &str = "BitTorrent protocol";

fn create_handshake_message_data() -> [u8; 68] {
    let mut msg = [0u8; 68];
    msg[0] = 19;
    msg[1..20].copy_from_slice(BTPSTR.as_bytes());
    let reserved = [0x00u8, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x04];
    msg[20..28].copy_from_slice(&reserved);
    let info_hash = [0xffu8; 20];
    msg[28..48].copy_from_slice(&info_hash);
    let peer_id = [0xf0u8; 20];
    msg[48..68].copy_from_slice(&peer_id);
    msg
}

#[test]
fn test_create() {
    let msg_data = create_handshake_message_data();
    let message = BtHandshakeMessage::create(&msg_data, 68).unwrap();
    assert_eq!(message.get_id(), 127);
    assert_eq!(message.get_pstrlen(), 19);
    // Verify pstr matches BTPSTR
    let pstr = message.get_pstr();
    assert_eq!(pstr.len(), BtHandshakeMessage::PSTR_LENGTH);
    assert_eq!(pstr, BTPSTR.as_bytes());
    // Verify reserved bytes
    let reserved = message.get_reserved();
    assert_eq!(reserved.len(), BtHandshakeMessage::RESERVED_LENGTH);
    assert_eq!(reserved, [0x00u8, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x04]);
    // Verify info hash
    let info_hash = message.get_info_hash();
    assert_eq!(info_hash, [0xffu8; 20]);
    // Verify peer id
    let peer_id = message.get_peer_id();
    assert_eq!(peer_id, [0xf0u8; 20]);
}

#[test]
fn test_create_message() {
    let info_hash = [0xffu8; 20];
    let peer_id = [0xf0u8; 20];

    let mut msg = BtHandshakeMessage::new();
    msg.set_info_hash(&info_hash);
    msg.set_peer_id(&peer_id);

    let data = create_handshake_message_data();
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 68);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_to_string() {
    let info_hash = [0xffu8; 20];
    let peer_id = [0xf0u8; 20];

    let mut msg = BtHandshakeMessage::new();
    msg.set_info_hash(&info_hash);
    msg.set_peer_id(&peer_id);

    assert_eq!(
        msg.to_string(),
        "handshake peerId=%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0%F0, reserved=0000000000100004"
    );
}

#[test]
fn test_set_dht_enabled() {
    let mut msg = BtHandshakeMessage::new();
    assert!(!msg.is_dht_enabled());
    msg.set_dht_enabled(false);
    assert!(!msg.is_dht_enabled());
    msg.set_dht_enabled(true);
    assert!(msg.is_dht_enabled());
}