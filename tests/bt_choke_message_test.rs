// Migrated from aria2 test/BtChokeMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_choke_message::BtChokeMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{
    BtMessageDispatcher, BtRequestFactory, QueuedBtMessage,
};
use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
use aria2_rs::bittorrent::peer::Peer;

/// Shared state of the choke-message dispatcher mock.
#[derive(Default)]
struct ChokeDispatcherState {
    do_choked_action_called: bool,
}

/// Mirrors the C++ `MockBtMessageDispatcher2` in BtChokeMessageTest.cc:
/// records whether `doChokedAction` / `doChokingAction` were called.
struct MockChokeDispatcher {
    state: Rc<RefCell<ChokeDispatcherState>>,
}

impl BtMessageDispatcher for MockChokeDispatcher {
    fn add_message_to_queue(&mut self, _message: Box<dyn QueuedBtMessage>) {}

    fn do_choked_action(&mut self) {
        self.state.borrow_mut().do_choked_action_called = true;
    }

    fn do_cancel_sending_piece_action(&mut self, _index: usize, _begin: i32, _length: i32) {}

    fn get_outstanding_request(
        &self,
        _index: usize,
        _begin: i32,
        _length: i32,
    ) -> Option<Rc<RefCell<RequestSlot>>> {
        None
    }

    fn remove_outstanding_request(&mut self, _slot: &Rc<RefCell<RequestSlot>>) {}
}

/// Shared state of the choke-message request factory mock.
#[derive(Default)]
struct RequestFactoryState {
    do_choked_action_called: bool,
}

/// Mirrors the C++ `MockBtRequestFactory2` in BtChokeMessageTest.cc.
struct MockChokeRequestFactory {
    state: Rc<RefCell<RequestFactoryState>>,
}

impl BtRequestFactory for MockChokeRequestFactory {
    fn do_choked_action(&mut self) {
        self.state.borrow_mut().do_choked_action_called = true;
    }
}

#[test]
fn test_create() {
    let mut msg = [0u8; 5];
    helper::create_peer_message_string(&mut msg, 1, 0);
    let pm = BtChokeMessage::create(&msg[4..], 1).unwrap();
    assert_eq!(pm.get_id(), 0);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 0);
        BtChokeMessage::create(&msg[4..], 2)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 1);
        BtChokeMessage::create(&msg[4..], 1)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let msg = BtChokeMessage::new();
    let mut data = [0u8; 5];
    helper::create_peer_message_string(&mut data, 1, 0);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 5);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    // Mirrors the C++ test: after doReceivedAction, the dispatcher's
    // doChokedAction is called and peer->peerChoking() becomes true.
    let peer = Rc::new(RefCell::new({
        let mut peer = Peer::new("host", 6969);
        peer.allocate_session_resource(1024, 1_000_000);
        peer
    }));
    let mut msg = BtChokeMessage::new();
    msg.set_peer(Rc::clone(&peer));

    let state = Rc::new(RefCell::new(ChokeDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockChokeDispatcher {
            state: Rc::clone(&state),
        }));
    let rf_state = Rc::new(RefCell::new(RequestFactoryState::default()));
    let request_factory: Rc<RefCell<dyn BtRequestFactory>> =
        Rc::new(RefCell::new(MockChokeRequestFactory {
            state: Rc::clone(&rf_state),
        }));
    msg.set_bt_message_dispatcher(dispatcher);
    msg.set_bt_request_factory(request_factory);

    msg.do_received_action().unwrap();

    assert!(state.borrow().do_choked_action_called);
    assert!(peer.borrow().peer_choking());
    assert!(rf_state.borrow().do_choked_action_called);
}

#[test]
fn test_to_string() {
    let msg = BtChokeMessage::new();
    assert_eq!(msg.to_string_repr(), "choke");
}