// Migrated from aria2 test/DefaultBtRequestFactoryTest.cc
//
// The C++ suite wires a DefaultBtRequestFactory with a MockPieceStorage, a
// Peer, a MockBtMessageFactory2 (whose createRequestMessage returns a
// BtRequestMessage carrying the piece index and block index) and a
// MockBtMessageDispatcher.
//
// The read-only `BtRequestMessage` in aria2-rs has no block-index field, so
// the mock message factory records each (piece index, block index) request it
// is asked to build; the tests assert against that recorded list (sorted by
// (index, blockIndex) for the end-game case, mirroring the C++ sorter).

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_request_message::BtRequestMessage;
use aria2_rs::bittorrent::default_bt_request_factory::{
    BtMessageDispatcher, BtMessageFactory, BtPieceStorage, DefaultBtRequestFactory,
};
use aria2_rs::piece::Piece;

const K: i64 = 1024;

/// Mock piece storage that records the indices of cancelled pieces.
struct MockPieceStorage {
    cancelled: Rc<RefCell<Vec<i64>>>,
}

impl BtPieceStorage for MockPieceStorage {
    fn cancel_piece(&mut self, piece: &Rc<RefCell<Piece>>, _cuid: i64) {
        self.cancelled.borrow_mut().push(piece.borrow().get_index());
    }
}

/// Base mock dispatcher: nothing is outstanding and abort is a no-op.
struct MockBtMessageDispatcher;

impl BtMessageDispatcher for MockBtMessageDispatcher {
    fn do_abort_outstanding_request_action(&mut self, _piece: &Rc<RefCell<Piece>>) {}
    fn is_outstanding_request(&self, _index: usize, _block_index: usize) -> bool {
        false
    }
}

/// End-game mock dispatcher: only (index 0, block 0) is outstanding.
struct MockBtMessageDispatcher2;

impl BtMessageDispatcher for MockBtMessageDispatcher2 {
    fn do_abort_outstanding_request_action(&mut self, _piece: &Rc<RefCell<Piece>>) {}
    fn is_outstanding_request(&self, index: usize, block_index: usize) -> bool {
        index == 0 && block_index == 0
    }
}

/// Mock message factory that records each (piece index, block index) request
/// and returns a BtRequestMessage carrying the piece index.
struct MockBtMessageFactory {
    requested: Rc<RefCell<Vec<(i64, usize)>>>,
}

impl BtMessageFactory for MockBtMessageFactory {
    fn create_request_message(
        &mut self,
        piece: &Rc<RefCell<Piece>>,
        block_index: usize,
    ) -> BtRequestMessage {
        let index = piece.borrow().get_index();
        let mut msg = BtRequestMessage::new();
        msg.set_index(index as u32);
        self.requested.borrow_mut().push((index, block_index));
        msg
    }
}

/// Mirrors DefaultBtRequestFactoryTest::testAddTargetPiece.
#[test]
fn test_add_target_piece() {
    let mut factory = DefaultBtRequestFactory::new();

    let piece0 = Rc::new(RefCell::new(Piece::new(0, 160 * K)));
    factory.add_target_piece(Rc::clone(&piece0));
    assert_eq!(factory.count_target_piece(), 1);

    let mut p1 = Piece::new(1, 16 * K * 9);
    p1.complete_block(0);
    let piece1 = Rc::new(RefCell::new(p1));
    factory.add_target_piece(Rc::clone(&piece1));
    assert_eq!(factory.count_target_piece(), 2);

    // 10 missing blocks for the 160k piece + 8 for the 144k piece = 18.
    assert_eq!(factory.count_missing_block(), 18);
}

/// Mirrors DefaultBtRequestFactoryTest::testRemoveCompletedPiece.
#[test]
fn test_remove_completed_piece() {
    let mut factory = DefaultBtRequestFactory::new();
    factory.set_bt_message_dispatcher(Box::new(MockBtMessageDispatcher));

    let piece0 = Rc::new(RefCell::new(Piece::new(0, 16 * K)));
    let mut p1 = Piece::new(1, 16 * K);
    p1.set_all_block();
    let piece1 = Rc::new(RefCell::new(p1));
    factory.add_target_piece(Rc::clone(&piece0));
    factory.add_target_piece(Rc::clone(&piece1));
    assert_eq!(factory.count_target_piece(), 2);

    factory.remove_completed_piece();
    assert_eq!(factory.count_target_piece(), 1);
    assert_eq!(factory.get_target_pieces()[0].borrow().get_index(), 0);
}

/// Mirrors DefaultBtRequestFactoryTest::testCreateRequestMessages.
#[test]
fn test_create_request_messages() {
    let requested = Rc::new(RefCell::new(Vec::<(i64, usize)>::new()));
    let mut factory = DefaultBtRequestFactory::new();
    factory.set_bt_message_factory(Box::new(MockBtMessageFactory {
        requested: Rc::clone(&requested),
    }));

    let piece0 = Rc::new(RefCell::new(Piece::new(0, 32 * K)));
    let piece1 = Rc::new(RefCell::new(Piece::new(1, 32 * K)));
    factory.add_target_piece(Rc::clone(&piece0));
    factory.add_target_piece(Rc::clone(&piece1));

    let msgs = factory.create_request_messages(3, false);
    assert_eq!(msgs.len(), 3);
    assert_eq!(msgs[0].get_index(), 0);
    assert_eq!(msgs[1].get_index(), 0);
    assert_eq!(msgs[2].get_index(), 1);
    assert_eq!(*requested.borrow(), vec![(0, 0), (0, 1), (1, 0)]);

    // piece0's blocks are now marked used, so only piece1 block1 remains.
    let msgs = factory.create_request_messages(3, false);
    assert_eq!(msgs.len(), 1);
    assert_eq!(
        *requested.borrow(),
        vec![(0, 0), (0, 1), (1, 0), (1, 1)]
    );
}

/// Mirrors DefaultBtRequestFactoryTest::testCreateRequestMessages_onEndGame.
#[test]
fn test_create_request_messages_on_end_game() {
    let requested = Rc::new(RefCell::new(Vec::<(i64, usize)>::new()));
    let mut factory = DefaultBtRequestFactory::new();
    factory.set_bt_message_dispatcher(Box::new(MockBtMessageDispatcher2));
    factory.set_bt_message_factory(Box::new(MockBtMessageFactory {
        requested: Rc::clone(&requested),
    }));

    let piece0 = Rc::new(RefCell::new(Piece::new(0, 32 * K)));
    let piece1 = Rc::new(RefCell::new(Piece::new(1, 32 * K)));
    factory.add_target_piece(Rc::clone(&piece0));
    factory.add_target_piece(Rc::clone(&piece1));

    let msgs = factory.create_request_messages(3, true);

    // The C++ test shuffles the missing blocks then sorts by
    // (index, blockIndex); sort the recorded calls to mirror that.
    let mut recorded = requested.borrow().clone();
    recorded.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    assert_eq!(msgs.len(), 3);
    assert_eq!(recorded, vec![(0, 1), (1, 0), (1, 1)]);
    assert_eq!(msgs[0].get_index(), 0);
    assert_eq!(msgs[1].get_index(), 1);
    assert_eq!(msgs[2].get_index(), 1);
}

/// Mirrors DefaultBtRequestFactoryTest::testRemoveTargetPiece.
#[test]
fn test_remove_target_piece() {
    let cancelled = Rc::new(RefCell::new(Vec::<i64>::new()));
    let mut factory = DefaultBtRequestFactory::new();
    factory.set_bt_message_dispatcher(Box::new(MockBtMessageDispatcher));
    factory.set_piece_storage(Box::new(MockPieceStorage {
        cancelled: Rc::clone(&cancelled),
    }));

    let piece0 = Rc::new(RefCell::new(Piece::new(0, 16 * K)));
    factory.add_target_piece(Rc::clone(&piece0));
    assert!(factory
        .get_target_pieces()
        .iter()
        .any(|p| p.borrow().get_index() == piece0.borrow().get_index()));

    factory.remove_target_piece(&piece0);
    assert!(!factory
        .get_target_pieces()
        .iter()
        .any(|p| p.borrow().get_index() == piece0.borrow().get_index()));
    // cancel_piece was invoked for the removed piece.
    assert_eq!(*cancelled.borrow(), vec![0]);
}

/// Mirrors DefaultBtRequestFactoryTest::testGetTargetPieceIndexes.
#[test]
fn test_get_target_piece_indexes() {
    let mut factory = DefaultBtRequestFactory::new();
    let piece1 = Rc::new(RefCell::new(Piece::new(1, 16 * K)));
    let piece3 = Rc::new(RefCell::new(Piece::new(3, 16 * K)));
    let piece5 = Rc::new(RefCell::new(Piece::new(5, 16 * K)));

    factory.add_target_piece(Rc::clone(&piece3));
    factory.add_target_piece(Rc::clone(&piece1));
    factory.add_target_piece(Rc::clone(&piece5));

    // Insertion order, not index order.
    assert_eq!(factory.get_target_piece_indexes(), vec![3, 1, 5]);
}