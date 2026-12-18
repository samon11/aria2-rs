// Migrated from aria2 test/BtHaveMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_have_message::BtHaveMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{BtMessage, IndexBtMessage};
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::bittorrent::piece_storage::MockPieceStorage;

#[test]
fn test_create() {
    let mut msg = [0u8; 9];
    helper::create_peer_message_string(&mut msg, 5, 4);
    helper::set_int_param(&mut msg, 5, 12345);
    let pm = BtHaveMessage::create(&msg[4..], 5).unwrap();
    assert_eq!(pm.get_id(), 4);
    assert_eq!(pm.get_index(), 12345);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 10];
        helper::create_peer_message_string(&mut msg, 6, 4);
        BtHaveMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 9];
        helper::create_peer_message_string(&mut msg, 5, 5);
        BtHaveMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtHaveMessage::new();
    msg.set_index(12345);
    let mut data = [0u8; 9];
    helper::create_peer_message_string(&mut data, 5, 4);
    helper::set_int_param(&mut data, 5, 12345);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 9);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(16 * 1024, 256 * 1024);
        peer
    }));
    let mut msg = BtHaveMessage::new();
    msg.set_index(1);
    msg.set_peer(Rc::clone(&peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));
    msg.set_piece_storage(Rc::clone(&piece_storage));

    assert!(!peer.borrow().has_piece(msg.get_index()));

    msg.do_received_action().unwrap();

    assert!(peer.borrow().has_piece(msg.get_index()));
}

#[test]
fn test_do_received_action_good_bye_seeder() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("ip", 6000);
        peer.allocate_session_resource(1024, 2048);
        peer
    }));
    let mut msg = BtHaveMessage::new();
    msg.set_index(0);
    msg.set_peer(Rc::clone(&peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));
    msg.set_piece_storage(Rc::clone(&piece_storage));

    // peer is not seeder and client have not completed download
    msg.do_received_action().unwrap();

    piece_storage.borrow_mut().set_download_finished(true);

    // client have completed download but, peer is not seeder
    msg.do_received_action().unwrap();

    msg.set_index(1);
    piece_storage.borrow_mut().set_download_finished(false);

    // peer is a seeder but client have not completed download
    msg.do_received_action().unwrap();

    piece_storage.borrow_mut().set_download_finished(true);
    peer.borrow_mut().update_bitfield(1, 0);
    // peer is a seeder and client have completed download: Good-byeSeeder
    assert!(msg.do_received_action().is_err());
}

#[test]
fn test_to_string() {
    let mut msg = BtHaveMessage::new();
    msg.set_index(1);

    assert_eq!(msg.to_string_repr(), "have index=1");
}