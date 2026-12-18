// Migrated from aria2 test/DefaultBtMessageDispatcherTest.cc
//
// The C++ setUp wires an Option (PREF_DIR "."), a RequestGroup, a
// DownloadContext loaded from test.torrent via bittorrent::load, a Peer with
// an allocated session resource, a MockBtMessageFactory2, a RequestGroupMan
// and a DefaultBtMessageDispatcher.
//
// `bittorrent::load` is not implemented in aria2-rs (it lives in the
// read-only helper.rs), so the DownloadContext here is built with the same
// piece length / total length the torrent would provide; the assertions do
// not depend on the torrent contents.
//
// The read-only bt_*_message.rs types share no common base trait, so the
// queued messages are mocks implementing the dispatcher's BtMessageActions
// trait. The message factory's createCancelMessage likewise returns a mock
// (the test only asserts the queue/slot sizes, not the cancel message type).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use aria2_rs::bittorrent::default_bt_message_dispatcher::{
    BtMessageActions, BtMessageFactoryActions, DefaultBtMessageDispatcher, RequestSlot,
};
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use aria2_rs::piece::Piece;
use aria2_rs::request_group_man::RequestGroupMan;
use aria2_rs::wallclock::wallclock;

const K: i64 = 1024;
const M: i64 = 1024 * 1024;
const MY_PIECE_LENGTH: i64 = 16 * K;

/// Tracks which lifecycle hooks fired on a queued message.
#[derive(Default)]
struct EventCheck {
    on_queued_called: bool,
    send_called: bool,
    do_cancel_action_called: bool,
}

/// Mirrors the C++ MockBtMessage2.
struct MockBtMessage {
    events: Rc<RefCell<EventCheck>>,
    uploading: bool,
}

impl BtMessageActions for MockBtMessage {
    fn on_queued(&mut self) {
        self.events.borrow_mut().on_queued_called = true;
    }
    fn send(&mut self) {
        self.events.borrow_mut().send_called = true;
    }
    fn on_cancel_sending_piece_event(&mut self, _index: usize, _begin: i32, _length: i32) {
        self.events.borrow_mut().do_cancel_action_called = true;
    }
    fn is_uploading(&self) -> bool {
        self.uploading
    }
    fn set_uploading(&mut self, uploading: bool) {
        self.uploading = uploading;
    }
}

/// Mirrors the C++ MockBtMessageFactory2: createCancelMessage returns a
/// (mock) message carrying the requested block range.
struct MockBtMessageFactory;

impl BtMessageFactoryActions for MockBtMessageFactory {
    fn create_cancel_message(
        &mut self,
        _index: usize,
        _begin: i32,
        _length: i32,
    ) -> Box<dyn BtMessageActions> {
        Box::new(MockBtMessage {
            events: Rc::new(RefCell::new(EventCheck::default())),
            uploading: false,
        })
    }
}

fn make_peer() -> Rc<RefCell<Peer>> {
    let mut peer = Peer::new("192.168.0.1", 6969);
    peer.allocate_session_resource(MY_PIECE_LENGTH as usize, (80 * K) as usize);
    Rc::new(RefCell::new(peer))
}

fn make_dispatcher(peer: &Rc<RefCell<Peer>>) -> DefaultBtMessageDispatcher {
    let mut dispatcher = DefaultBtMessageDispatcher::new();
    let dctx = Rc::new(RefCell::new(DownloadContext::with_params(
        MY_PIECE_LENGTH as u64,
        (80 * K) as u64,
        "test.torrent",
    )));
    dispatcher.set_peer(Rc::clone(peer));
    dispatcher.set_download_context(dctx);
    dispatcher.set_bt_message_factory(Box::new(MockBtMessageFactory));
    dispatcher.set_cuid(1);
    dispatcher.set_request_group_man(Rc::new(RefCell::new(RequestGroupMan::new(
        vec![],
        0,
        Options::new(),
    ))));
    dispatcher
}

/// Serializes the tests that manipulate the process-global wall clock so they
/// do not observe each other's reset/advance.
fn time_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Mirrors DefaultBtMessageDispatcherTest::testAddMessage.
#[test]
fn test_add_message() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let events = Rc::new(RefCell::new(EventCheck::default()));
    dispatcher.add_message_to_queue(Box::new(MockBtMessage {
        events: Rc::clone(&events),
        uploading: false,
    }));

    assert!(events.borrow().on_queued_called);
    assert_eq!(dispatcher.get_message_queue().len(), 1);
}

/// Mirrors DefaultBtMessageDispatcherTest::testSendMessages.
#[test]
fn test_send_messages() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let events1 = Rc::new(RefCell::new(EventCheck::default()));
    let mut msg1 = MockBtMessage {
        events: Rc::clone(&events1),
        uploading: false,
    };
    msg1.set_uploading(false);
    let events2 = Rc::new(RefCell::new(EventCheck::default()));
    let mut msg2 = MockBtMessage {
        events: Rc::clone(&events2),
        uploading: false,
    };
    msg2.set_uploading(false);

    dispatcher.add_message_to_queue(Box::new(msg1));
    dispatcher.add_message_to_queue(Box::new(msg2));
    dispatcher.send_messages_internal();

    assert!(events1.borrow().send_called);
    assert!(events2.borrow().send_called);
}

/// Mirrors DefaultBtMessageDispatcherTest::testSendMessages_underUploadLimit.
///
/// Both messages are uploading, but the upload limit is not exceeded, so both
/// are sent.
#[test]
fn test_send_messages_under_upload_limit() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let events1 = Rc::new(RefCell::new(EventCheck::default()));
    let mut msg1 = MockBtMessage {
        events: Rc::clone(&events1),
        uploading: false,
    };
    msg1.set_uploading(true);
    let events2 = Rc::new(RefCell::new(EventCheck::default()));
    let mut msg2 = MockBtMessage {
        events: Rc::clone(&events2),
        uploading: false,
    };
    msg2.set_uploading(true);

    dispatcher.add_message_to_queue(Box::new(msg1));
    dispatcher.add_message_to_queue(Box::new(msg2));
    dispatcher.send_messages_internal();

    assert!(events1.borrow().send_called);
    assert!(events2.borrow().send_called);
}

/// Mirrors DefaultBtMessageDispatcherTest::testDoCancelSendingPieceAction.
#[test]
fn test_do_cancel_sending_piece_action() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let events1 = Rc::new(RefCell::new(EventCheck::default()));
    dispatcher.add_message_to_queue(Box::new(MockBtMessage {
        events: Rc::clone(&events1),
        uploading: false,
    }));
    let events2 = Rc::new(RefCell::new(EventCheck::default()));
    dispatcher.add_message_to_queue(Box::new(MockBtMessage {
        events: Rc::clone(&events2),
        uploading: false,
    }));

    dispatcher.do_cancel_sending_piece_action(0, 0, 0);

    assert!(events1.borrow().do_cancel_action_called);
    assert!(events2.borrow().do_cancel_action_called);
}

/// Mirrors DefaultBtMessageDispatcherTest::testCheckRequestSlotAndDoNecessaryThing.
///
/// The request has not timed out and the block is not complete, so nothing
/// happens: the queue stays empty and the slot remains.
#[test]
fn test_check_request_slot_and_do_necessary_thing() {
    let _guard = time_lock();
    wallclock().reset();

    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let piece = Rc::new(RefCell::new(Piece::new(0, MY_PIECE_LENGTH)));
    let index = piece.borrow().get_missing_unused_block_index().unwrap();
    assert_eq!(index, 0);

    dispatcher.set_request_timeout(Duration::from_secs(60));
    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        0,
        0,
        MY_PIECE_LENGTH as i32,
        0,
        Some(Rc::clone(&piece)),
    ))));

    dispatcher.check_request_slot_and_do_necessary_thing();

    assert_eq!(dispatcher.get_message_queue().len(), 0);
    assert_eq!(dispatcher.get_request_slots().len(), 1);
}

/// Mirrors DefaultBtMessageDispatcherTest::testCheckRequestSlotAndDoNecessaryThing_timeout.
///
/// The request slot is forced to have timed out: the block use bit is cleared,
/// the slot is removed and the peer is marked snubbing.
#[test]
fn test_check_request_slot_and_do_necessary_thing_timeout() {
    let _guard = time_lock();
    wallclock().reset();

    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let piece = Rc::new(RefCell::new(Piece::new(0, MY_PIECE_LENGTH)));
    let index = piece.borrow().get_missing_unused_block_index().unwrap();
    assert_eq!(index, 0);

    dispatcher.set_request_timeout(Duration::from_secs(60));
    let mut slot = RequestSlot::new(0, 0, MY_PIECE_LENGTH as i32, 0, Some(Rc::clone(&piece)));
    // Force the slot to have timed out.
    slot.set_dispatched_time(Duration::ZERO);
    dispatcher.add_outstanding_request(Rc::new(RefCell::new(slot)));
    // Advance the clock past the request timeout.
    wallclock().advance(Duration::from_secs(61));

    dispatcher.check_request_slot_and_do_necessary_thing();

    assert_eq!(dispatcher.get_message_queue().len(), 0);
    assert_eq!(dispatcher.get_request_slots().len(), 0);
    assert!(!piece.borrow().is_block_used(0));
    assert!(peer.borrow().snubbing());
}

/// Mirrors DefaultBtMessageDispatcherTest::testCheckRequestSlotAndDoNecessaryThing_completeBlock.
///
/// The block completed while the request was outstanding, so a cancel message
/// is queued and the slot is removed.
#[test]
fn test_check_request_slot_and_do_necessary_thing_complete_block() {
    let _guard = time_lock();
    wallclock().reset();

    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let piece = Rc::new(RefCell::new(Piece::new(0, MY_PIECE_LENGTH)));
    piece.borrow_mut().complete_block(0);

    dispatcher.set_request_timeout(Duration::from_secs(60));
    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        0,
        0,
        MY_PIECE_LENGTH as i32,
        0,
        Some(Rc::clone(&piece)),
    ))));

    dispatcher.check_request_slot_and_do_necessary_thing();

    assert_eq!(dispatcher.get_message_queue().len(), 1);
    assert_eq!(dispatcher.get_request_slots().len(), 0);
}

/// Mirrors DefaultBtMessageDispatcherTest::testCountOutstandingRequest.
#[test]
fn test_count_outstanding_request() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        0,
        0,
        MY_PIECE_LENGTH as i32,
        0,
        None,
    ))));
    assert_eq!(dispatcher.count_outstanding_request(), 1);
}

/// Mirrors DefaultBtMessageDispatcherTest::testIsOutstandingRequest.
#[test]
fn test_is_outstanding_request() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        0,
        0,
        MY_PIECE_LENGTH as i32,
        0,
        None,
    ))));

    assert!(dispatcher.is_outstanding_request(0, 0));
    assert!(!dispatcher.is_outstanding_request(0, 1));
    assert!(!dispatcher.is_outstanding_request(1, 0));
    assert!(!dispatcher.is_outstanding_request(1, 1));
}

/// Mirrors DefaultBtMessageDispatcherTest::testGetOutstandingRequest.
#[test]
fn test_get_outstanding_request() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        1,
        K as i32,
        MY_PIECE_LENGTH as i32,
        10,
        None,
    ))));

    assert!(dispatcher
        .get_outstanding_request(1, K as i32, MY_PIECE_LENGTH as i32)
        .is_some());
    assert!(dispatcher
        .get_outstanding_request(1, K as i32, (17 * K) as i32)
        .is_none());
    assert!(dispatcher
        .get_outstanding_request(1, (2 * K) as i32, MY_PIECE_LENGTH as i32)
        .is_none());
    assert!(dispatcher
        .get_outstanding_request(2, K as i32, MY_PIECE_LENGTH as i32)
        .is_none());
}

/// Mirrors DefaultBtMessageDispatcherTest::testRemoveOutstandingRequest.
#[test]
fn test_remove_outstanding_request() {
    let peer = make_peer();
    let mut dispatcher = make_dispatcher(&peer);

    let piece = Rc::new(RefCell::new(Piece::new(1, M)));
    let block_index = piece.borrow().get_missing_unused_block_index().unwrap();
    // The C++ getMissingUnusedBlockIndex marks the returned block used.
    piece.borrow_mut().set_block_used(block_index);
    let index = piece.borrow().get_index() as usize;
    let block_length = piece.borrow().get_block_length() as i32;
    let begin = (block_index * block_length as i64) as i32;
    let length = block_length;

    dispatcher.add_outstanding_request(Rc::new(RefCell::new(RequestSlot::new(
        index,
        begin,
        length,
        block_index as usize,
        Some(Rc::clone(&piece)),
    ))));

    let slot = dispatcher
        .get_outstanding_request(index, begin, length)
        .expect("slot present");
    assert!(piece.borrow().is_block_used(block_index));

    dispatcher.remove_outstanding_request(&slot);

    assert!(dispatcher
        .get_outstanding_request(index, begin, length)
        .is_none());
    assert!(!piece.borrow().is_block_used(block_index));
}