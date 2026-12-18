// Migrated from aria2 test/BtAllowedFastMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_allowed_fast_message::BtAllowedFastMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::peer::Peer;

#[test]
fn test_create() {
    let mut msg = [0u8; 9];
    helper::create_peer_message_string(&mut msg, 5, 17);
    helper::set_int_param(&mut msg, 5, 12345);
    let pm = BtAllowedFastMessage::create(&msg[4..], 5).unwrap();
    assert_eq!(pm.get_id(), 17);
    assert_eq!(pm.get_index(), 12345);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 10];
        helper::create_peer_message_string(&mut msg, 6, 17);
        BtAllowedFastMessage::create(&msg[4..], 6)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 9];
        helper::create_peer_message_string(&mut msg, 5, 18);
        BtAllowedFastMessage::create(&msg[4..], 5)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtAllowedFastMessage::new();
    msg.set_index(12345);
    let mut data = [0u8; 9];
    helper::create_peer_message_string(&mut data, 5, 17);
    helper::set_int_param(&mut data, 5, 12345);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 9);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let mut peer = Peer::new("localhost", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    peer.set_fast_extension_enabled(true);
    let peer = Rc::new(RefCell::new(peer));

    let mut msg = BtAllowedFastMessage::new();
    msg.set_index(1);
    msg.set_peer(Rc::clone(&peer));
    assert!(!peer.borrow().is_in_peer_allowed_index_set(1));
    msg.do_received_action().unwrap();
    assert!(peer.borrow().is_in_peer_allowed_index_set(1));

    peer.borrow_mut().set_fast_extension_enabled(false);
    // The C++ test expects DL_ABORT_EX when the fast extension is disabled.
    assert!(msg.do_received_action().is_err());
}

#[test]
fn test_on_send_complete() {
    let mut peer = Peer::new("localhost", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    peer.set_fast_extension_enabled(true);
    let peer = Rc::new(RefCell::new(peer));

    let mut msg = BtAllowedFastMessage::new();
    msg.set_index(1);
    msg.set_peer(Rc::clone(&peer));
    assert!(!peer.borrow().is_in_am_allowed_index_set(1));
    let pu = msg.get_progress_update();
    pu.update(0, true);
    assert!(peer.borrow().is_in_am_allowed_index_set(1));
}

#[test]
fn test_to_string() {
    let mut msg = BtAllowedFastMessage::new();
    msg.set_index(1);
    assert_eq!(msg.to_string(), "allowed fast index=1");
}