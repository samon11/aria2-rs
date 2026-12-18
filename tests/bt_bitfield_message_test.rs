// Migrated from aria2 test/BtBitfieldMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_bitfield_message::BtBitfieldMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::BtMessageError;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::bittorrent::piece_storage::MockPieceStorage;
use aria2_rs::util;

#[test]
fn test_create() {
    let mut msg = [0u8; 7];
    helper::create_peer_message_string(&mut msg, 3, 5);
    let bitfield = [0xffu8, 0xff];
    msg[5..].copy_from_slice(&bitfield);
    let pm = BtBitfieldMessage::create(&msg[4..], 3).unwrap();
    assert_eq!(pm.get_id(), 5);
    assert_eq!(pm.get_bitfield(), &bitfield[..]);
    assert_eq!(pm.get_bitfield_length(), 2);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 5);
        BtBitfieldMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 7];
        helper::create_peer_message_string(&mut msg, 3, 6);
        BtBitfieldMessage::create(&msg[4..], 3)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtBitfieldMessage::new();
    let bitfield = [0xffu8, 0xff];
    msg.set_bitfield(&bitfield);
    let mut data = [0u8; 7];
    helper::create_peer_message_string(&mut data, 3, 5);
    data[5..].copy_from_slice(&bitfield);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 7);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let mut peer = Peer::new("host1", 6969);
    peer.allocate_session_resource(16 * 1024, 256 * 1024);
    let peer = Rc::new(RefCell::new(peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));

    let mut msg = BtBitfieldMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_piece_storage(Rc::clone(&piece_storage));
    msg.set_bitfield(&[0xff, 0xff]);

    assert_eq!(util::to_hex(&peer.borrow().get_bitfield()), "0000");
    msg.do_received_action().unwrap();
    assert_eq!(util::to_hex(&peer.borrow().get_bitfield()), "ffff");
}

#[test]
fn test_do_received_action_good_bye_seeder() {
    let mut peer = Peer::new("ip", 6000);
    peer.allocate_session_resource(1024, 1024);
    let peer = Rc::new(RefCell::new(peer));
    let piece_storage = Rc::new(RefCell::new(MockPieceStorage::new()));

    let mut msg = BtBitfieldMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_piece_storage(Rc::clone(&piece_storage));
    let mut bitfield = [0x00u8];
    msg.set_bitfield(&bitfield);

    // peer is not seeder and client have not completed download
    msg.do_received_action().unwrap();

    piece_storage.borrow_mut().set_download_finished(true);

    // client completed download, but peer is not seeder
    msg.do_received_action().unwrap();

    piece_storage.borrow_mut().set_download_finished(false);
    bitfield[0] = 0x80;
    msg.set_bitfield(&bitfield);

    // peer is seeder, but client have not completed download
    msg.do_received_action().unwrap();

    piece_storage.borrow_mut().set_download_finished(true);

    // peer is seeder and client completed download: good-bye seeder
    assert_eq!(
        msg.do_received_action(),
        Err(BtMessageError::GoodByeSeeder)
    );
}

#[test]
fn test_to_string() {
    let mut msg = BtBitfieldMessage::new();
    let bitfield = [0xffu8, 0xff];
    msg.set_bitfield(&bitfield);
    assert_eq!(msg.to_string(), "bitfield ffff");
}