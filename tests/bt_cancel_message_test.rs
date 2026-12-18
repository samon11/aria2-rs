// Migrated from aria2 test/BtCancelMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_cancel_message::BtCancelMessage;
use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{BtMessageDispatcher, QueuedBtMessage};

/// Shared state of the cancel-message dispatcher mock.
#[derive(Default)]
struct CancelDispatcherState {
    index: usize,
    begin: i32,
    length: i32,
}

/// Mirrors the C++ `MockBtMessageDispatcher2` in BtCancelMessageTest.cc:
/// records the arguments of `doCancelSendingPieceAction`.
struct MockCancelDispatcher {
    state: Rc<RefCell<CancelDispatcherState>>,
}

impl BtMessageDispatcher for MockCancelDispatcher {
    fn add_message_to_queue(&mut self, _message: Box<dyn QueuedBtMessage>) {}

    fn do_choked_action(&mut self) {}

    fn do_cancel_sending_piece_action(&mut self, index: usize, begin: i32, length: i32) {
        let mut state = self.state.borrow_mut();
        state.index = index;
        state.begin = begin;
        state.length = length;
    }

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

#[test]
fn test_create() {
    let mut msg = [0u8; 17];
    helper::create_peer_message_string(&mut msg, 13, 8);
    helper::set_int_param(&mut msg, 5, 12345);
    helper::set_int_param(&mut msg, 9, 256);
    helper::set_int_param(&mut msg, 13, 1024);
    let pm = BtCancelMessage::create(&msg[4..], 13).unwrap();
    assert_eq!(pm.get_id(), 8);
    assert_eq!(pm.get_index(), 12345);
    assert_eq!(pm.get_begin(), 256);
    assert_eq!(pm.get_length(), 1024);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 18];
        helper::create_peer_message_string(&mut msg, 14, 8);
        BtCancelMessage::create(&msg[4..], 14)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 17];
        helper::create_peer_message_string(&mut msg, 13, 9);
        BtCancelMessage::create(&msg[4..], 13)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtCancelMessage::new();
    msg.set_index(12345);
    msg.set_begin(256);
    msg.set_length(1024);
    let mut data = [0u8; 17];
    helper::create_peer_message_string(&mut data, 13, 8);
    helper::set_int_param(&mut data, 5, 12345);
    helper::set_int_param(&mut data, 9, 256);
    helper::set_int_param(&mut data, 13, 1024);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 17);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let state = Rc::new(RefCell::new(CancelDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockCancelDispatcher {
            state: Rc::clone(&state),
        }));
    let mut msg = BtCancelMessage::new();
    msg.set_index(1);
    msg.set_begin(32 * 1024);
    msg.set_length(16 * 1024);
    msg.set_bt_message_dispatcher(dispatcher);

    msg.do_received_action().unwrap();
    assert_eq!(state.borrow().index, msg.get_index() as usize);
    assert_eq!(state.borrow().begin, msg.get_begin() as i32);
    assert_eq!(state.borrow().length, msg.get_length() as i32);
}