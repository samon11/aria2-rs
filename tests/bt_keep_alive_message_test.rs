// Migrated from aria2 test/BtKeepAliveMessageTest.cc

use aria2_rs::bittorrent::bt_keep_alive_message::BtKeepAliveMessage;
use aria2_rs::bittorrent::message::BtMessage;

#[test]
fn test_create_message() {
    let data = [0u8; 4];
    let message = BtKeepAliveMessage::new();
    assert_eq!(message.get_id(), 99);
    let rawmsg = message.create_message();
    assert_eq!(rawmsg.len(), 4);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_to_string() {
    let msg = BtKeepAliveMessage::new();
    assert_eq!(msg.to_string_repr(), "keep alive");
}