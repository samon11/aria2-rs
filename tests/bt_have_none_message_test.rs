// Migrated from aria2 test/BtHaveNoneMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_have_none_message::BtHaveNoneMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::BtMessage;
use aria2_rs::bittorrent::peer::Peer;

#[test]
fn test_create() {
    let mut msg = [0u8; 5];
    helper::create_peer_message_string(&mut msg, 1, 15);
    let pm = BtHaveNoneMessage::create(&msg[4..], 1).unwrap();
    assert_eq!(pm.get_id(), 15);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 15);
        BtHaveNoneMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 16);
        BtHaveNoneMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let msg = BtHaveNoneMessage::new();
    let mut data = [0u8; 5];
    helper::create_peer_message_string(&mut data, 1, 15);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 5);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(1024, 1_000_000);
        peer.set_fast_extension_enabled(true);
        peer
    }));
    let mut msg = BtHaveNoneMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.do_received_action().unwrap();

    peer.borrow_mut().set_fast_extension_enabled(false);
    // fast extension disabled: an error must be returned
    assert!(msg.do_received_action().is_err());
}

#[test]
fn test_to_string() {
    let msg = BtHaveNoneMessage::new();
    assert_eq!(msg.to_string_repr(), "have none");
}