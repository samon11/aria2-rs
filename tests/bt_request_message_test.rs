// Migrated from aria2 test/BtRequestMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_piece_message::BtPieceMessage;
use aria2_rs::bittorrent::bt_reject_message::BtRejectMessage;
use aria2_rs::bittorrent::bt_request_message::{BtAbortOutstandingRequestEvent, BtRequestMessage};
use aria2_rs::bittorrent::default_bt_message_dispatcher::RequestSlot;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::message::{
    BtMessageDispatcher, BtMessageFactory, QueuedBtMessage, RangeBtMessageValidator,
    MAX_BLOCK_LENGTH,
};
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::bittorrent::piece_storage::MockPieceStorage;
use aria2_rs::piece::Piece;

/// Shared state of the request-message dispatcher mock.
#[derive(Default)]
struct RequestDispatcherState {
    message_queue: Vec<Box<dyn QueuedBtMessage>>,
}

/// Mirrors the C++ `MockBtMessageDispatcher`: collects the messages added
/// to the outbound queue.
struct MockRequestDispatcher {
    state: Rc<RefCell<RequestDispatcherState>>,
}

impl BtMessageDispatcher for MockRequestDispatcher {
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

/// Mirrors the C++ `MockBtMessageFactory2` in BtRequestMessageTest.cc:
/// creates real piece / reject messages.
struct MockRequestFactory;

impl BtMessageFactory for MockRequestFactory {
    fn create_piece_message(
        &mut self,
        index: usize,
        begin: i32,
        length: i32,
    ) -> Box<dyn QueuedBtMessage> {
        let mut msg = BtPieceMessage::new();
        msg.set_index(index as u32);
        msg.set_begin(begin as u32);
        msg.set_block_length(length as usize);
        Box::new(msg)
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

/// Mirrors the C++ test fixture `setUp`: a request message for
/// index=1, begin=16, length=32, block_index=2 wired to a mocked
/// dispatcher, factory and piece storage (piece 1 available).
fn setup() -> (
    Rc<RefCell<Peer>>,
    Rc<RefCell<RequestDispatcherState>>,
    BtRequestMessage,
) {
    let piece_storage = Rc::new(RefCell::new({
        let mut piece_storage = MockPieceStorage::new();
        // Mirrors the C++ MockPieceStorage2: hasPiece(index) == index == 1.
        piece_storage.add_available_piece(1);
        piece_storage
    }));

    let mut peer = Peer::new("host", 6969);
    peer.allocate_session_resource(16 * 1024, 256 * 1024);
    let peer = Rc::new(RefCell::new(peer));

    let state = Rc::new(RefCell::new(RequestDispatcherState::default()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> =
        Rc::new(RefCell::new(MockRequestDispatcher {
            state: Rc::clone(&state),
        }));

    let mut msg = BtRequestMessage::new();
    msg.set_peer(Rc::clone(&peer));
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    msg.set_block_index(2);
    msg.set_bt_message_dispatcher(dispatcher);
    msg.set_bt_message_factory(Box::new(MockRequestFactory));
    msg.set_piece_storage(piece_storage);

    (peer, state, msg)
}

#[test]
fn test_create() {
    let mut msg = [0u8; 17];
    helper::create_peer_message_string(&mut msg, 13, 6);
    helper::set_int_param(&mut msg, 5, 12345);
    helper::set_int_param(&mut msg, 9, 256);
    helper::set_int_param(&mut msg, 13, 1024);
    let pm = BtRequestMessage::create(&msg[4..], 13).unwrap();
    assert_eq!(pm.get_id(), 6);
    assert_eq!(pm.get_index(), 12345);
    assert_eq!(pm.get_begin(), 256);
    assert_eq!(pm.get_length(), 1024);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 18];
        helper::create_peer_message_string(&mut msg, 14, 6);
        BtRequestMessage::create(&msg[4..], 14)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 17];
        helper::create_peer_message_string(&mut msg, 13, 7);
        BtRequestMessage::create(&msg[4..], 13)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let mut msg = BtRequestMessage::new();
    msg.set_index(12345);
    msg.set_begin(256);
    msg.set_length(1024);
    let mut data = [0u8; 17];
    helper::create_peer_message_string(&mut data, 13, 6);
    helper::set_int_param(&mut data, 5, 12345);
    helper::set_int_param(&mut data, 9, 256);
    helper::set_int_param(&mut data, 13, 1024);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 17);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action_has_piece_and_am_not_choking() {
    let (peer, state, mut msg) = setup();
    peer.borrow_mut().am_choking_set(false);
    msg.do_received_action().unwrap();

    let state_ref = state.borrow();
    assert_eq!(state_ref.message_queue.len(), 1);
    assert_eq!(state_ref.message_queue[0].get_id(), BtPieceMessage::ID);
    let piece_msg = state_ref.message_queue[0]
        .as_any()
        .downcast_ref::<BtPieceMessage>()
        .unwrap();
    assert_eq!(piece_msg.get_index(), 1);
    assert_eq!(piece_msg.get_begin(), 16);
    assert_eq!(piece_msg.get_block_length(), 32);
}

#[test]
fn test_do_received_action_has_piece_and_am_choking_and_fast_extension_enabled() {
    let (peer, state, mut msg) = setup();
    peer.borrow_mut().am_choking_set(true);
    peer.borrow_mut().set_fast_extension_enabled(true);
    msg.do_received_action().unwrap();

    let state_ref = state.borrow();
    assert_eq!(state_ref.message_queue.len(), 1);
    assert_eq!(state_ref.message_queue[0].get_id(), BtRejectMessage::ID);
    let reject_msg = state_ref.message_queue[0]
        .as_any()
        .downcast_ref::<BtRejectMessage>()
        .unwrap();
    assert_eq!(reject_msg.get_index(), 1);
    assert_eq!(reject_msg.get_begin(), 16);
    assert_eq!(reject_msg.get_length(), 32);
}

#[test]
fn test_do_received_action_has_piece_and_am_choking_and_fast_extension_disabled() {
    let (peer, state, mut msg) = setup();
    // The peer starts out choking; fast extension stays disabled.
    let _ = &peer;
    msg.do_received_action().unwrap();

    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_do_received_action_doesnt_have_piece_and_fast_extension_enabled() {
    let (peer, state, mut msg) = setup();
    msg.set_index(2);
    peer.borrow_mut().am_choking_set(false);
    peer.borrow_mut().set_fast_extension_enabled(true);
    msg.do_received_action().unwrap();

    let state_ref = state.borrow();
    assert_eq!(state_ref.message_queue.len(), 1);
    assert_eq!(state_ref.message_queue[0].get_id(), BtRejectMessage::ID);
    let reject_msg = state_ref.message_queue[0]
        .as_any()
        .downcast_ref::<BtRejectMessage>()
        .unwrap();
    assert_eq!(reject_msg.get_index(), 2);
    assert_eq!(reject_msg.get_begin(), 16);
    assert_eq!(reject_msg.get_length(), 32);
}

#[test]
fn test_do_received_action_doesnt_have_piece_and_fast_extension_disabled() {
    let (peer, state, mut msg) = setup();
    msg.set_index(2);
    peer.borrow_mut().am_choking_set(false);
    // Fast extension stays disabled.
    msg.do_received_action().unwrap();

    assert_eq!(state.borrow().message_queue.len(), 0);
}

#[test]
fn test_handle_abort_request_event() {
    let (_peer, _state, mut msg) = setup();
    let piece = Rc::new(RefCell::new(Piece::new(1, 16 * 1024)));
    assert!(!msg.is_invalidate());
    msg.on_abort_outstanding_request_event(&BtAbortOutstandingRequestEvent::new(Rc::clone(
        &piece,
    )));
    assert!(msg.is_invalidate());
}

#[test]
fn test_handle_abort_request_event_index_no_match() {
    let (_peer, _state, mut msg) = setup();
    let piece = Rc::new(RefCell::new(Piece::new(2, 16 * 1024)));
    assert!(!msg.is_invalidate());
    msg.on_abort_outstanding_request_event(&BtAbortOutstandingRequestEvent::new(Rc::clone(
        &piece,
    )));
    assert!(!msg.is_invalidate());
}

#[test]
fn test_handle_abort_request_event_already_invalidated() {
    let (_peer, _state, mut msg) = setup();
    let piece = Rc::new(RefCell::new(Piece::new(1, 16 * 1024)));
    msg.set_invalidate(true);
    assert!(msg.is_invalidate());
    msg.on_abort_outstanding_request_event(&BtAbortOutstandingRequestEvent::new(Rc::clone(
        &piece,
    )));
    assert!(msg.is_invalidate());
}

#[test]
fn test_to_string() {
    let mut msg = BtRequestMessage::new();
    msg.set_index(1);
    msg.set_begin(16);
    msg.set_length(32);
    assert_eq!(msg.to_string_repr(), "request index=1, begin=16, length=32");
}

#[test]
fn test_validate() {
    let mut msg = BtRequestMessage::new();
    msg.set_index(0);
    msg.set_begin(0);
    msg.set_length(16 * 1024);
    msg.set_bt_message_validator(Box::new(RangeBtMessageValidator::new(
        1024,
        256 * 1024,
    )));
    msg.validate().unwrap();
}

#[test]
fn test_validate_length_too_long() {
    let mut msg = BtRequestMessage::new();
    msg.set_index(0);
    msg.set_begin(0);
    msg.set_length((MAX_BLOCK_LENGTH + 1) as u32);
    msg.set_bt_message_validator(Box::new(RangeBtMessageValidator::new(
        1024,
        256 * 1024,
    )));
    let err = msg.validate().unwrap_err();
    assert_eq!(
        err,
        format!(
            "Length too long: {} > {}KB",
            MAX_BLOCK_LENGTH + 1,
            MAX_BLOCK_LENGTH / 1024
        )
    );
}