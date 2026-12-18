// Migrated from aria2 test/BtPieceMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_piece_message::{
    BtCancelSendingPieceEvent, BtPieceMessage,
};
use aria2_rs::bittorrent::bt_reject_message::BtRejectMessage;
use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{BtMessageDispatcher, BtMessageFactory, QueuedBtMessage};
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::download_context::DownloadContext;

/// Shared state of the piece-message dispatcher mock.
#[derive(Default)]
struct PieceDispatcherState {
    message_queue: Vec<Box<dyn QueuedBtMessage>>,
}

/// Mirrors the C++ `MockBtMessageDispatcher`: collects the messages added
/// to the outbound queue.
struct MockPieceDispatcher {
    state: Rc<RefCell<PieceDispatcherState>>,
}

impl BtMessageDispatcher for MockPieceDispatcher {
    fn add_message_to_queue(&mut self, message: Box<dyn QueuedBtMessage>) {
        self.state.borrow_mut().message_queue.push(message);
    }

    fn do_choked_action(&mut self) {}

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

/// Mirrors the C++ `MockBtMessageFactory2` in BtPieceMessageTest.cc:
/// `createRejectMessage` returns a real `BtRejectMessage`.
struct MockPieceFactory;

impl BtMessageFactory for MockPieceFactory {
    fn create_piece_message(
        &mut self,
        _index: usize,
        _begin: i32,
        _length: i32,
    ) -> Box<dyn QueuedBtMessage> {
        Box::new(BtPieceMessage::new())
    }

    fn create_reject_message(
        &mut self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Box<dyn QueuedBtMessage> {
        Box::new(BtRejectMessage::new_with(index, begin, length))
    }
}

/// Mirrors the C++ test fixture `setUp`: a piece message for index=1,
/// begin=1k, block_length=16k wired to a mocked dispatcher and factory.
fn setup() -> (Rc<RefCell<Peer>>, Rc<RefCell<PieceDispatcherState>>, BtPieceMessage) {
    let download_context = Rc::new(RefCell::new(DownloadContext::with_params(
        16 * 1024,
        256 * 1024,
        "/path/to/file",
    )));

    let mut peer = Peer::new("host", 6969);
    peer.allocate_session_resource(16 * 1024, 256 * 1024);
    let peer = Rc::new(RefCell::new(peer));

    let state = Rc::new(RefCell::new(PieceDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockPieceDispatcher {
            state: Rc::clone(&state),
        }));

    let mut msg = BtPieceMessage::new();
    msg.set_index(1);
    msg.set_begin(1024);
    msg.set_block_length(16 * 1024);
    msg.set_download_context(download_context);
    msg.set_peer(Rc::clone(&peer));
    msg.set_bt_message_dispatcher(dispatcher);
    msg.set_bt_message_factory(Box::new(MockPieceFactory));

    (peer, state, msg)
}

#[test]
fn test_create() {
    let mut msg = [0u8; 15];
    let data = [0xffu8; 2];
    helper::create_peer_message_string(&mut msg, 11, 7);
    helper::set_int_param(&mut msg, 5, 12345);
    helper::set_int_param(&mut msg, 9, 256);
    msg[13..15].copy_from_slice(&data);
    let pm = BtPieceMessage::create(&msg[4..], 11).unwrap();
    assert_eq!(pm.get_id(), 7);
    assert_eq!(pm.get_index(), 12345);
    assert_eq!(pm.get_begin(), 256);
    assert_eq!(pm.get_block_length(), 2);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 13];
        helper::create_peer_message_string(&mut msg, 9, 7);
        BtPieceMessage::create(&msg[4..], 9)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 15];
        helper::create_peer_message_string(&mut msg, 11, 8);
        BtPieceMessage::create(&msg[4..], 11)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message_header() {
    let mut msg = BtPieceMessage::new();
    msg.set_index(12345);
    msg.set_begin(256);
    msg.set_block_length(1024);
    let mut data = [0u8; 13];
    helper::create_peer_message_string(&mut data, 9 + 1024, 7);
    helper::set_int_param(&mut data, 5, 12345);
    helper::set_int_param(&mut data, 9, 256);
    let mut rawmsg = [0u8; 13];
    msg.create_message_header(&mut rawmsg);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_choking_event() {
    let (peer, state, mut msg) = setup();

    assert!(!msg.is_invalidate());
    assert!(!peer.borrow().is_in_am_allowed_index_set(1));
    assert!(!peer.borrow().fast_extension_enabled());

    msg.on_choking_event();

    assert!(msg.is_invalidate());
    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_choking_event_allowed_fast_enabled() {
    let (peer, state, mut msg) = setup();
    peer.borrow_mut().set_fast_extension_enabled(true);

    assert!(!msg.is_invalidate());
    assert!(!peer.borrow().is_in_am_allowed_index_set(1));
    assert!(peer.borrow().fast_extension_enabled());

    msg.on_choking_event();

    assert!(msg.is_invalidate());
    let state_ref = state.borrow();
    assert_eq!(state_ref.message_queue.len(), 1);
    let rej = state_ref.message_queue[0]
        .as_any()
        .downcast_ref::<BtRejectMessage>()
        .unwrap();
    assert_eq!(rej.get_index(), 1);
    assert_eq!(rej.get_begin(), 1024);
    assert_eq!(rej.get_length(), 16 * 1024);
}

#[test]
fn test_choking_event_in_am_allowed_index_set() {
    let (peer, state, mut msg) = setup();
    peer.borrow_mut().set_fast_extension_enabled(true);
    peer.borrow_mut().add_am_allowed_index(1);

    assert!(!msg.is_invalidate());
    assert!(peer.borrow().is_in_am_allowed_index_set(1));
    assert!(peer.borrow().fast_extension_enabled());

    msg.on_choking_event();

    assert!(!msg.is_invalidate());
    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_choking_event_invalidate() {
    let (peer, state, mut msg) = setup();
    msg.set_invalidate(true);
    assert!(msg.is_invalidate());
    assert!(!peer.borrow().is_in_am_allowed_index_set(1));
    assert!(!peer.borrow().fast_extension_enabled());

    msg.on_choking_event();

    assert!(msg.is_invalidate());
    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_cancel_sending_piece_event() {
    let (_peer, _state, mut msg) = setup();

    assert!(!msg.is_invalidate());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(1, 1024, 16 * 1024));

    assert!(msg.is_invalidate());
}

#[test]
fn test_cancel_sending_piece_event_no_match() {
    let (_peer, _state, mut msg) = setup();

    assert!(!msg.is_invalidate());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(0, 1024, 16 * 1024));

    assert!(!msg.is_invalidate());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(1, 0, 16 * 1024));

    assert!(!msg.is_invalidate());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(1, 1024, 0));

    assert!(!msg.is_invalidate());
}

#[test]
fn test_cancel_sending_piece_event_allowed_fast_enabled() {
    let (peer, state, mut msg) = setup();
    peer.borrow_mut().set_fast_extension_enabled(true);
    assert!(!msg.is_invalidate());
    assert!(peer.borrow().fast_extension_enabled());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(1, 1024, 16 * 1024));

    assert!(msg.is_invalidate());
    let state_ref = state.borrow();
    assert_eq!(state_ref.message_queue.len(), 1);
    let rej = state_ref.message_queue[0]
        .as_any()
        .downcast_ref::<BtRejectMessage>()
        .unwrap();
    assert_eq!(rej.get_index(), 1);
    assert_eq!(rej.get_begin(), 1024);
    assert_eq!(rej.get_length(), 16 * 1024);
}

#[test]
fn test_cancel_sending_piece_event_invalidate() {
    let (peer, state, mut msg) = setup();
    msg.set_invalidate(true);
    peer.borrow_mut().set_fast_extension_enabled(true);
    assert!(msg.is_invalidate());
    assert!(peer.borrow().fast_extension_enabled());

    msg.on_cancel_sending_piece_event(&BtCancelSendingPieceEvent::new(1, 1024, 16 * 1024));

    assert!(msg.is_invalidate());
    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_to_string() {
    let mut msg = BtPieceMessage::new();
    msg.set_index(1);
    msg.set_begin(1024);
    msg.set_block_length(16384);
    assert_eq!(msg.to_string_repr(), "piece index=1, begin=1024, length=16384");
}