// Migrated from aria2 test/BtSuggestPieceMessageTest.cc
use aria2_rs::bittorrent::bt_suggest_piece_message::BtSuggestPieceMessage;
use aria2_rs::bittorrent::helper;

#[test]
fn test_create() {
    let mut msg = [0u8; 9];
    helper::create_peer_message_string(&mut msg, 5, 13);
    helper::set_int_param(&mut msg, 5, 12345);
    let pm = BtSuggestPieceMessage::create(&msg[4..], 5).unwrap();
    assert_eq!(pm.get_id(), BtSuggestPieceMessage::ID);
    assert_eq!(pm.get_index(), 12345);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 10];
        helper::create_peer_message_string(&mut msg, 6, 13);
        BtSuggestPieceMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 9];
        helper::create_peer_message_string(&mut msg, 5, 14);
        BtSuggestPieceMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtSuggestPieceMessage::new();
    msg.set_index(12345);
    let mut data = [0u8; 9];
    helper::create_peer_message_string(&mut data, 5, 13);
    helper::set_int_param(&mut data, 5, 12345);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 9);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_to_string() {
    let mut msg = BtSuggestPieceMessage::new();
    msg.set_index(12345);
    assert_eq!(msg.to_string(), "suggest piece index=12345");
}