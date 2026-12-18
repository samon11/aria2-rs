// Migrated from aria2 test/BtRejectMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_reject_message::BtRejectMessage;
use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{BtMessageDispatcher, BtMessageError, QueuedBtMessage};
use aria2_rs::bittorrent::peer::Peer;

/// Shared state of the reject-message dispatcher mock.
#[derive(Default)]
struct RejectDispatcherState {
    slot: Option<Rc<RefCell<RequestSlot>>>,
}

/// Mirrors the C++ `MockBtMessageDispatcher2` in BtRejectMessageTest.cc:
/// holds an optional outstanding request slot and locates / removes it by
/// `(index, begin, length)`.
struct MockRejectDispatcher {
    state: Rc<RefCell<RejectDispatcherState>>,
}

impl BtMessageDispatcher for MockRejectDispatcher {
    fn add_message_to_queue(&mut self, _message: Box<dyn QueuedBtMessage>) {}

    fn do_choked_action(&mut self) {}

    fn do_cancel_sending_piece_action(&mut self, _index: usize, _begin: i32, _length: i32) {}

    fn get_outstanding_request(
        &self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Option<Rc<RefCell<RequestSlot>>> {
        let state = self.state.borrow();
        if let Some(slot) = &state.slot {
            let s = slot.borrow();
            if s.get_index() == index && s.get_begin() == begin && s.get_length() == length {
                return Some(Rc::clone(slot));
            }
        }
        None
    }

    fn remove_outstanding_request(&mut self, slot: &Rc<RefCell<RequestSlot>>) {
        let mut state = self.state.borrow_mut();
        if let Some(existing) = &state.slot {
            if existing.borrow().equals(&slot.borrow()) {
                state.slot = None;
            }
        }
    }
}

#[test]
fn test_create() {
    let mut msg = [0u8; 17];
    helper::create_peer_message_string(&mut msg, 13, 16);
    helper::set_int_param(&mut msg, 5, 12345);
    helper::set_int_param(&mut msg, 9, 256);
    helper::set_int_param(&mut msg, 13, 1024);
    let pm = BtRejectMessage::create(&msg[4..], 13).unwrap();
    assert_eq!(pm.get_id(), 16);
    assert_eq!(pm.get_index(), 12345);
    assert_eq!(pm.get_begin(), 256);
    assert_eq!(pm.get_length(), 1024);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 18];
        helper::create_peer_message_string(&mut msg, 14, 16);
        BtRejectMessage::create(&msg[4..], 14)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 17];
        helper::create_peer_message_string(&mut msg, 13, 17);
        BtRejectMessage::create(&msg[4..], 13)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtRejectMessage::new();
    msg.set_index(12345);
    msg.set_begin(256);
    msg.set_length(1024);
    let mut data = [0u8; 17];
    helper::create_peer_message_string(&mut data, 13, 16);
    helper::set_int_param(&mut data, 5, 12345);
    helper::set_int_param(&mut data, 9, 256);
    helper::set_int_param(&mut data, 13, 1024);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 17);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let mut peer = Peer::new("host", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    peer.set_fast_extension_enabled(true);
    let peer = Rc::new(RefCell::new(peer));

    let state = Rc::new(RefCell::new(RejectDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockRejectDispatcher {
            state: Rc::clone(&state),
        }));

    let mut msg = BtRejectMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    msg.set_bt_message_dispatcher(Rc::clone(&dispatcher));

    state.borrow_mut().slot = Some(Rc::new(RefCell::new(RequestSlot::new(
        1, 16, 32, 2, None,
    ))));

    assert!(dispatcher.borrow().get_outstanding_request(1, 16, 32).is_some());

    msg.do_received_action().unwrap();

    assert!(dispatcher.borrow().get_outstanding_request(1, 16, 32).is_none());
}

#[test]
fn test_do_received_action_no_match() {
    let mut peer = Peer::new("host", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    peer.set_fast_extension_enabled(true);
    let peer = Rc::new(RefCell::new(peer));

    let state = Rc::new(RefCell::new(RejectDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockRejectDispatcher {
            state: Rc::clone(&state),
        }));

    let mut msg = BtRejectMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    msg.set_bt_message_dispatcher(Rc::clone(&dispatcher));

    // The slot does not match the message, so it must survive.
    state.borrow_mut().slot = Some(Rc::new(RefCell::new(RequestSlot::new(
        2, 16, 32, 2, None,
    ))));

    assert!(dispatcher.borrow().get_outstanding_request(2, 16, 32).is_some());

    msg.do_received_action().unwrap();

    assert!(dispatcher.borrow().get_outstanding_request(2, 16, 32).is_some());
}

#[test]
fn test_do_received_action_fast_extension_disabled() {
    let mut peer = Peer::new("host", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    // Fast extension stays disabled.
    let peer = Rc::new(RefCell::new(peer));

    let state = Rc::new(RefCell::new(RejectDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockRejectDispatcher {
            state: Rc::clone(&state),
        }));

    let mut msg = BtRejectMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    msg.set_bt_message_dispatcher(Rc::clone(&dispatcher));

    state.borrow_mut().slot = Some(Rc::new(RefCell::new(RequestSlot::new(
        1, 16, 32, 2, None,
    ))));

    assert!(dispatcher.borrow().get_outstanding_request(1, 16, 32).is_some());

    // The C++ test expects DL_ABORT_EX; the slot must survive.
    let result = msg.do_received_action();
    assert_eq!(result, Err(BtMessageError::FastExtensionDisabled));
    assert!(dispatcher.borrow().get_outstanding_request(1, 16, 32).is_some());
}

#[test]
fn test_to_string() {
    let mut msg = BtRejectMessage::new();
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    assert_eq!(msg.to_string(), "reject index=1, begin=16, length=32");
}