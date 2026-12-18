// Migrated from aria2 test/UTMetadataRequestExtensionMessageTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::extension_message_registry::UT_METADATA;
use aria2_rs::bittorrent::ut_metadata_request_extension_message::{
    BtExtendedMessageFactory, BtMessageDispatcher, MetadataPeer,
    UTMetadataRequestExtensionMessage, METADATA_PIECE_SIZE,
};
use aria2_rs::download_context::DownloadContext;
use aria2_rs::bittorrent::helper::TorrentAttribute;

/// Mirrors the C++ test `Peer` with the UT_METADATA extension assigned ID 1.
struct TestPeer {
    extension_ids: std::collections::HashMap<i32, u8>,
}

impl TestPeer {
    fn new() -> Self {
        let mut extension_ids = std::collections::HashMap::new();
        extension_ids.insert(UT_METADATA, 1);
        Self { extension_ids }
    }
}

impl MetadataPeer for TestPeer {
    fn get_extension_message_id(&self, key: i32) -> u8 {
        self.extension_ids.get(&key).copied().unwrap_or(0)
    }
}

/// Mirrors the C++ `MockBtMessageDispatcher`: collects queued messages.
/// The queue is a shared handle so the test can inspect and clear it while
/// the dispatcher is held as a trait object.
#[derive(Default)]
struct MockBtMessageDispatcher {
    message_queue: Rc<RefCell<Vec<Box<dyn ExtensionMessage>>>>,
}

impl BtMessageDispatcher for MockBtMessageDispatcher {
    fn add_message_to_queue(&mut self, message: Box<dyn ExtensionMessage>) {
        self.message_queue.borrow_mut().push(message);
    }
}

/// Mirrors the C++ `WrapExtBtMessageFactory`: wraps the extension message
/// (identity wrap is enough here since the dispatcher stores the boxed
/// message and tests inspect it through the ExtensionMessage trait).
struct WrapExtBtMessageFactory;

impl BtExtendedMessageFactory for WrapExtBtMessageFactory {
    fn create_bt_extended_message(
        &self,
        extension_message: Box<dyn ExtensionMessage>,
    ) -> Box<dyn ExtensionMessage> {
        extension_message
    }
}

struct TestFixture {
    dctx: Rc<RefCell<DownloadContext>>,
    message_factory: Rc<dyn BtExtendedMessageFactory>,
    dispatcher: Rc<RefCell<dyn BtMessageDispatcher>>,
    queue: Rc<RefCell<Vec<Box<dyn ExtensionMessage>>>>,
    peer: Rc<RefCell<dyn MetadataPeer>>,
}

fn setup() -> TestFixture {
    let mut dctx = DownloadContext::new(0, 0);
    dctx.set_torrent_attrs(TorrentAttribute::default());
    let queue: Rc<RefCell<Vec<Box<dyn ExtensionMessage>>>> = Rc::new(RefCell::new(Vec::new()));
    let dispatcher: Rc<RefCell<dyn BtMessageDispatcher>> = Rc::new(RefCell::new(
        MockBtMessageDispatcher {
            message_queue: Rc::clone(&queue),
        },
    ));
    let peer: Rc<RefCell<dyn MetadataPeer>> = Rc::new(RefCell::new(TestPeer::new()));
    TestFixture {
        dctx: Rc::new(RefCell::new(dctx)),
        message_factory: Rc::new(WrapExtBtMessageFactory),
        dispatcher,
        queue,
        peer,
    }
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testGetExtensionMessageID.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Asserts that
/// get_extension_message_id() returns 1.
#[test]
fn test_get_extension_message_id() {
    let msg = UTMetadataRequestExtensionMessage::new(1);
    assert_eq!(msg.get_extension_message_id(), 1);
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testGetExtensionName.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Asserts that
/// get_extension_name() returns "ut_metadata".
#[test]
fn test_get_extension_name() {
    let msg = UTMetadataRequestExtensionMessage::new(1);
    assert_eq!(msg.get_extension_name(), "ut_metadata");
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testGetBencodedData.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Sets index to
/// 99. Asserts that get_payload() returns "d8:msg_typei0e5:piecei99ee".
#[test]
fn test_get_bencoded_data() {
    let mut msg = UTMetadataRequestExtensionMessage::new(1);
    msg.set_index(99);
    assert_eq!(
        String::from_utf8_lossy(&msg.get_payload()),
        "d8:msg_typei0e5:piecei99ee"
    );
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testToString.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Sets index to
/// 100. Asserts that to_string() returns "ut_metadata request piece=100".
#[test]
fn test_to_string() {
    let mut msg = UTMetadataRequestExtensionMessage::new(1);
    msg.set_index(100);
    assert_eq!(msg.to_string_repr(), "ut_metadata request piece=100");
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testDoReceivedAction_reject.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Sets index to
/// 10. Configures download context, peer, message factory, and
/// dispatcher. Calls do_received_action(). Asserts a
/// UTMetadataRejectExtensionMessage is dispatched with index 10 and
/// extension message ID 1.
#[test]
fn test_do_received_action_reject() {
    let fixture = setup();
    let mut msg = UTMetadataRequestExtensionMessage::new(1);
    msg.set_index(10);
    msg.set_download_context(Rc::clone(&fixture.dctx));
    msg.set_peer(Rc::clone(&fixture.peer));
    msg.set_bt_message_factory(Rc::clone(&fixture.message_factory));
    msg.set_bt_message_dispatcher(Rc::clone(&fixture.dispatcher));
    msg.do_received_action().expect("do_received_action");

    let queue = fixture.queue.borrow();
    assert_eq!(queue.len(), 1);
    let m = &queue[0];
    assert_eq!(m.get_extension_message_id(), 1);
    assert_eq!(m.to_string_repr(), "ut_metadata reject piece=10");
    assert_eq!(
        String::from_utf8_lossy(&m.get_payload()),
        "d8:msg_typei2e5:piecei10ee"
    );
}

/// Mirrors UTMetadataRequestExtensionMessageTest::testDoReceivedAction_data.
///
/// Creates a UTMetadataRequestExtensionMessage with ID 1. Sets index to
/// 1. Configures download context, peer, message factory, and
/// dispatcher. Sets up torrent attributes with metadata = two
/// METADATA_PIECE_SIZE blocks ('0' * 16384 + '1' * 16384),
/// metadataSize = 32768. Calls do_received_action(). Asserts a
/// UTMetadataDataExtensionMessage is dispatched with index 1, data =
/// second piece, totalSize = 32768, and extension message ID 1. Clears
/// the dispatcher queue. Sets index to 2. Appends a third piece (100
/// bytes of '2') and updates metadataSize. Calls do_received_action()
/// again. Asserts a UTMetadataDataExtensionMessage with index 2, data =
/// third piece, and totalSize = metadataSize. Sets index to 3 (out of
/// range). Calls do_received_action() and asserts an error is returned.
#[test]
fn test_do_received_action_data() {
    let fixture = setup();
    let mut msg = UTMetadataRequestExtensionMessage::new(1);
    msg.set_index(1);
    msg.set_download_context(Rc::clone(&fixture.dctx));
    msg.set_peer(Rc::clone(&fixture.peer));
    msg.set_bt_message_factory(Rc::clone(&fixture.message_factory));
    msg.set_bt_message_dispatcher(Rc::clone(&fixture.dispatcher));

    let mut metadata_size = METADATA_PIECE_SIZE * 2;
    {
        let mut dctx = fixture.dctx.borrow_mut();
        let attrs = dctx.get_torrent_attrs_mut().unwrap();
        let first = vec![b'0'; METADATA_PIECE_SIZE];
        let second = vec![b'1'; METADATA_PIECE_SIZE];
        attrs.metadata = [first, second].concat();
        attrs.metadata_size = metadata_size;
    }
    let second: Vec<u8> = vec![b'1'; METADATA_PIECE_SIZE];

    msg.do_received_action().expect("do_received_action");

    {
        let queue = fixture.queue.borrow();
        assert_eq!(queue.len(), 1);
        let m = &queue[0];
        assert_eq!(m.get_extension_message_id(), 1);
        assert_eq!(m.to_string_repr(), "ut_metadata data piece=1");
        // Payload = bencoded header + piece data.
        let payload = m.get_payload();
        let header = b"d8:msg_typei1e5:piecei1e10:total_sizei32768ee".to_vec();
        assert_eq!(&payload[..header.len()], &header[..]);
        assert_eq!(&payload[header.len()..], &second[..]);
    }

    fixture.queue.borrow_mut().clear();

    msg.set_index(2);

    metadata_size += 100;
    let third: Vec<u8> = vec![b'2'; 100];
    {
        let mut dctx = fixture.dctx.borrow_mut();
        let attrs = dctx.get_torrent_attrs_mut().unwrap();
        attrs.metadata.extend_from_slice(&third);
        attrs.metadata_size = metadata_size;
    }

    msg.do_received_action().expect("do_received_action");

    {
        let queue = fixture.queue.borrow();
        assert_eq!(queue.len(), 1);
        let m = &queue[0];
        assert_eq!(m.to_string_repr(), "ut_metadata data piece=2");
        let payload = m.get_payload();
        let header = format!(
            "d8:msg_typei1e5:piecei2e10:total_sizei{}ee",
            metadata_size
        )
        .into_bytes();
        assert_eq!(&payload[..header.len()], &header[..]);
        assert_eq!(&payload[header.len()..], &third[..]);
    }

    msg.set_index(3);

    // Out of range: do_received_action must fail.
    let result = msg.do_received_action();
    assert!(result.is_err());
}