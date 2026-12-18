// Migrated from aria2 test/BtNotInterestedMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_not_interested_message::BtNotInterestedMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::BtMessage;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::bittorrent::peer_storage::MockPeerStorage;

#[test]
fn test_create() {
    let mut msg = [0u8; 5];
    helper::create_peer_message_string(&mut msg, 1, 3);
    let pm = BtNotInterestedMessage::create(&msg[4..], 1).unwrap();
    assert_eq!(pm.get_id(), 3);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 3);
        BtNotInterestedMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 4);
        BtNotInterestedMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let msg = BtNotInterestedMessage::new();
    let mut data = [0u8; 5];
    helper::create_peer_message_string(&mut data, 1, 3);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 5);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(1024, 1_000_000);
        peer.peer_interested_set(true);
        peer
    }));

    let peer_storage = Rc::new(RefCell::new(MockPeerStorage::new()));

    let mut msg = BtNotInterestedMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_peer_storage(Rc::clone(&peer_storage));

    assert!(peer.borrow().peer_interested());
    msg.do_received_action().unwrap();
    assert!(!peer.borrow().peer_interested());
    assert_eq!(peer_storage.borrow().get_num_choke_executed(), 0);

    peer.borrow_mut().am_choking_set(false);
    msg.do_received_action().unwrap();
    assert_eq!(peer_storage.borrow().get_num_choke_executed(), 1);
}

#[test]
fn test_to_string() {
    let msg = BtNotInterestedMessage::new();
    assert_eq!(msg.to_string_repr(), "not interested");
}