// Migrated from aria2 test/BtHaveAllMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_have_all_message::BtHaveAllMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::BtMessage;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::bittorrent::piece_storage::MockPieceStorage;

#[test]
fn test_create() {
    let mut msg = [0u8; 5];
    helper::create_peer_message_string(&mut msg, 1, 14);
    let pm = BtHaveAllMessage::create(&msg[4..], 1).unwrap();
    assert_eq!(pm.get_id(), 14);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 14);
        BtHaveAllMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 15);
        BtHaveAllMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let msg = BtHaveAllMessage::new();
    let mut data = [0u8; 5];
    helper::create_peer_message_string(&mut data, 1, 14);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 5);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(16 * 1024, 256 * 1024);
        peer.set_fast_extension_enabled(true);
        peer
    }));
    let mut msg = BtHaveAllMessage::new();
    msg.set_peer(Rc::clone(&peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));
    msg.set_piece_storage(Rc::clone(&piece_storage));

    msg.do_received_action().unwrap();

    assert!(peer.borrow().is_seeder());

    peer.borrow_mut().set_fast_extension_enabled(false);

    // fast extension disabled: an error must be returned
    assert!(msg.do_received_action().is_err());
}

#[test]
fn test_do_received_action_good_bye_seeder() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("ip", 6000);
        peer.allocate_session_resource(1024, 1024);
        peer.set_fast_extension_enabled(true);
        peer
    }));
    let mut msg = BtHaveAllMessage::new();
    msg.set_peer(Rc::clone(&peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));
    msg.set_piece_storage(Rc::clone(&piece_storage));

    piece_storage.borrow_mut().set_download_finished(true);

    // peer becomes a seeder while the client has completed the download:
    // Good-byeSeeder error must be returned
    assert!(msg.do_received_action().is_err());
}