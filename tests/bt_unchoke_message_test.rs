// Migrated from aria2 test/BtUnchokeMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_unchoke_message::BtUnchokeMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::BtMessage;
use aria2_rs::bittorrent::peer::Peer;

#[test]
fn test_create() {
    let mut msg = [0u8; 5];
    helper::create_peer_message_string(&mut msg, 1, 1);
    let pm = BtUnchokeMessage::create(&msg[4..], 1).unwrap();
    assert_eq!(pm.get_id(), 1);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 1);
        BtUnchokeMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 2);
        BtUnchokeMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let msg = BtUnchokeMessage::new();
    let mut data = [0u8; 5];
    helper::create_peer_message_string(&mut data, 1, 1);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 5);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(1024, 1_000_000);
        peer.peer_choking_set(true);
        peer
    }));
    let mut msg = BtUnchokeMessage::new();
    msg.set_peer(Rc::clone(&peer));

    assert!(peer.borrow().peer_choking());
    msg.do_received_action().unwrap();
    assert!(!peer.borrow().peer_choking());
}

#[test]
fn test_to_string() {
    let msg = BtUnchokeMessage::new();
    assert_eq!(msg.to_string_repr(), "unchoke");
}