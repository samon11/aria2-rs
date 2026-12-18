// Migrated from aria2 test/UTMetadataRequestFactoryTest.cc

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::extension_message_registry::UT_METADATA;
use aria2_rs::bittorrent::ut_metadata_request_extension_message::{
    BtExtendedMessageFactory, BtMessageDispatcher, MetadataPeer,
};
use aria2_rs::bittorrent::ut_metadata_request_factory::{
    MetadataRequestPieceStorage, UTMetadataRequestFactory,
};
use aria2_rs::bittorrent::ut_metadata_request_tracker::UTMetadataRequestTracker;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::piece::Piece;

/// Mirrors the C++ `MockPieceStorage2`: hands out the preloaded missing
/// indexes in order, ignoring the excluded set.
struct MockPieceStorage2 {
    missing_indexes: VecDeque<usize>,
}

impl MetadataRequestPieceStorage for MockPieceStorage2 {
    fn get_missing_piece(
        &mut self,
        _excluded_indexes: &[usize],
        _cuid: i64,
    ) -> Option<Piece> {
        if self.missing_indexes.is_empty() {
            None
        } else {
            let index = self.missing_indexes.pop_front().unwrap();
            Some(Piece::new(index as i64, 0))
        }
    }
}

/// Mirrors the C++ test `Peer` with the UT_METADATA extension assigned ID 1.
struct TestPeer;

impl MetadataPeer for TestPeer {
    fn get_extension_message_id(&self, key: i32) -> u8 {
        if key == UT_METADATA {
            1
        } else {
            0
        }
    }
}

/// Mirrors the C++ `MockBtMessageDispatcher`.
#[derive(Default)]
struct MockBtMessageDispatcher {
    #[allow(dead_code)]
    message_queue: Vec<Box<dyn ExtensionMessage>>,
}

impl BtMessageDispatcher for MockBtMessageDispatcher {
    fn add_message_to_queue(&mut self, message: Box<dyn ExtensionMessage>) {
        self.message_queue.push(message);
    }
}

/// Mirrors the C++ `WrapExtBtMessageFactory` (identity wrap).
struct WrapExtBtMessageFactory;

impl BtExtendedMessageFactory for WrapExtBtMessageFactory {
    fn create_bt_extended_message(
        &self,
        extension_message: Box<dyn ExtensionMessage>,
    ) -> Box<dyn ExtensionMessage> {
        extension_message
    }
}

/// Mirrors UTMetadataRequestFactoryTest::testCreate.
///
/// Creates a UTMetadataRequestFactory with a DownloadContext configured
/// for METADATA_PIECE_SIZE (total metadata size = 2 * METADATA_PIECE_SIZE).
/// Sets up a MockPieceStorage2 with missing indexes [0, 1]. Creates a
/// Peer, a WrapExtBtMessageFactory, and a UTMetadataRequestTracker.
/// Calls factory.create(1, &ps) three times. Asserts: first call returns
/// 1 message, second call returns 1 message (next missing piece), third
/// call returns 0 messages (no more missing pieces).
#[test]
fn test_create() {
    let dctx = Rc::new(RefCell::new(DownloadContext::new(
        (2 * aria2_rs::bittorrent::ut_metadata_request_extension_message::METADATA_PIECE_SIZE)
            as u64,
        aria2_rs::bittorrent::ut_metadata_request_extension_message::METADATA_PIECE_SIZE as u64,
    )));
    let mut ps = MockPieceStorage2 {
        missing_indexes: VecDeque::from(vec![0, 1]),
    };
    let message_factory: Rc<dyn BtExtendedMessageFactory> = Rc::new(WrapExtBtMessageFactory);
    let peer: Rc<RefCell<dyn MetadataPeer>> = Rc::new(RefCell::new(TestPeer));
    let tracker = Rc::new(RefCell::new(UTMetadataRequestTracker::new()));

    let mut factory = UTMetadataRequestFactory::new();
    factory.set_download_context(Rc::clone(&dctx));
    factory.set_bt_message_factory(Rc::clone(&message_factory));
    factory.set_bt_message_dispatcher(Rc::new(RefCell::new(
        MockBtMessageDispatcher::default(),
    )));
    factory.set_peer(Rc::clone(&peer));
    factory.set_ut_metadata_request_tracker(Rc::clone(&tracker));

    let msgs = factory.create(1, &mut ps).expect("create");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].to_string_repr(), "ut_metadata request piece=0");
    assert_eq!(msgs[0].get_extension_message_id(), 1);

    let msgs = factory.create(1, &mut ps).expect("create");
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].to_string_repr(), "ut_metadata request piece=1");

    let msgs = factory.create(1, &mut ps).expect("create");
    assert_eq!(msgs.len(), 0);

    // Both dispatched indexes are now tracked.
    assert_eq!(tracker.borrow().get_all_tracked_index(), vec![0, 1]);
}