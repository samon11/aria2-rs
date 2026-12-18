// Migrated from aria2 test/UTMetadataDataExtensionMessageTest.cc

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use sha1::{Digest, Sha1};

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::helper::TorrentAttribute;
use aria2_rs::bittorrent::ut_metadata_data_extension_message::{
    MetadataDataPieceStorage, UTMetadataDataExtensionMessage,
};
use aria2_rs::bittorrent::ut_metadata_request_extension_message::METADATA_PIECE_SIZE;
use aria2_rs::bittorrent::ut_metadata_request_tracker::UTMetadataRequestTracker;
use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::direct_disk_adaptor::DirectDiskAdaptor;
use aria2_rs::download_context::DownloadContext;

/// Mirrors the C++ `MockPieceStorage` + `DirectDiskAdaptor` +
/// `ByteArrayDiskWriter` combination used by the C++ test: writes go
/// through the disk adaptor into a shared in-memory buffer. The buffer and
/// the finished flag are shared handles so the test can inspect them while
/// the storage is held as a trait object.
struct MockPieceStorage {
    adaptor: DirectDiskAdaptor,
    buffer: Rc<RefCell<Vec<u8>>>,
    download_finished: Rc<Cell<bool>>,
}

impl MetadataDataPieceStorage for MockPieceStorage {
    fn write_data(&mut self, data: &[u8], offset: i64) -> Result<(), String> {
        self.adaptor
            .write_data(data, offset)
            .map_err(|e| e.to_string())
    }

    fn complete_piece(&mut self, _index: u32) {}

    fn download_finished(&self) -> bool {
        self.download_finished.get()
    }

    fn mark_piece_missing(&mut self, _index: u32) {}

    fn read_metadata(&self) -> Vec<u8> {
        self.buffer.borrow().clone()
    }
}

/// Mirrors UTMetadataDataExtensionMessageTest::testGetExtensionMessageID.
///
/// Creates a UTMetadataDataExtensionMessage with ID 1. Asserts that
/// get_extension_message_id() returns 1.
#[test]
fn test_get_extension_message_id() {
    let msg = UTMetadataDataExtensionMessage::new(1);
    assert_eq!(msg.get_extension_message_id(), 1);
}

/// Mirrors UTMetadataDataExtensionMessageTest::testGetBencodedData.
///
/// Creates a UTMetadataDataExtensionMessage with ID 1. Sets index to 1,
/// total_size to 16384, and data to a 16384-byte string of '0'
/// characters. Asserts that get_payload() returns the expected bencoded
/// dictionary: "d8:msg_typei1e5:piecei1e10:total_sizei16384ee" followed
/// by the raw data bytes.
#[test]
fn test_get_bencoded_data() {
    let data = vec![b'0'; METADATA_PIECE_SIZE];

    let mut msg = UTMetadataDataExtensionMessage::new(1);
    msg.set_index(1);
    msg.set_total_size(data.len());
    msg.set_data(data.clone());

    let mut expected = b"d8:msg_typei1e5:piecei1e10:total_sizei16384ee".to_vec();
    expected.extend_from_slice(&data);
    assert_eq!(msg.get_payload(), expected);
}

/// Mirrors UTMetadataDataExtensionMessageTest::testToString.
///
/// Creates a UTMetadataDataExtensionMessage with ID 1. Sets index to
/// 100. Asserts that to_string() returns "ut_metadata data piece=100".
#[test]
fn test_to_string() {
    let mut msg = UTMetadataDataExtensionMessage::new(1);
    msg.set_index(100);
    assert_eq!(msg.to_string_repr(), "ut_metadata data piece=100");
}

/// Mirrors UTMetadataDataExtensionMessageTest::testDoReceivedAction.
///
/// Sets up a DirectDiskAdaptor with a ByteArrayDiskWriter, a
/// MockPieceStorage, a UTMetadataRequestTracker, and a DownloadContext
/// with torrent attributes containing the SHA-1 info hash of the
/// expected metadata. Creates two metadata pieces (16384 bytes each of
/// '0' and '1'). Adds index 1 to the tracker, creates a data message
/// with piece1 data, and calls do_received_action(). Asserts the
/// tracker no longer tracks index 1. Sets download_finished. Tries
/// index 0 (not tracked) - should be ignored. Then adds index 0 to the
/// tracker and calls do_received_action() again. Asserts the full
/// metadata (piece0 + piece1) was written to disk.
#[test]
fn test_do_received_action() {
    let buffer: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
    let download_finished = Rc::new(Cell::new(false));
    let mut adaptor = DirectDiskAdaptor::new();
    adaptor.set_disk_writer(Box::new(ByteArrayDiskWriter::with_buffer(Rc::clone(
        &buffer,
    ))));
    let piece_storage: Rc<RefCell<dyn MetadataDataPieceStorage>> = Rc::new(RefCell::new(
        MockPieceStorage {
            adaptor,
            buffer: Rc::clone(&buffer),
            download_finished: Rc::clone(&download_finished),
        },
    ));
    let tracker = Rc::new(RefCell::new(UTMetadataRequestTracker::new()));

    let piece0 = vec![b'0'; METADATA_PIECE_SIZE];
    let piece1 = vec![b'1'; METADATA_PIECE_SIZE];
    let metadata = [piece0.clone(), piece1.clone()].concat();

    let mut hasher = Sha1::new();
    hasher.update(&metadata);
    let info_hash: Vec<u8> = hasher.finalize().to_vec();

    let mut dctx = DownloadContext::new(metadata.len() as u64, METADATA_PIECE_SIZE as u64);
    let mut attrs = TorrentAttribute::default();
    attrs.info_hash = info_hash;
    dctx.set_torrent_attrs(attrs);
    let dctx = Rc::new(RefCell::new(dctx));

    let mut m = UTMetadataDataExtensionMessage::new(1);
    m.set_piece_storage(Rc::clone(&piece_storage));
    m.set_ut_metadata_request_tracker(Rc::clone(&tracker));
    m.set_download_context(Rc::clone(&dctx));

    m.set_index(1);
    m.set_data(piece1.clone());

    tracker.borrow_mut().add(1);
    m.do_received_action().expect("do_received_action");
    assert!(!tracker.borrow().tracks(1));

    download_finished.set(true);
    // If piece is not tracked, it is ignored.
    m.set_index(0);
    m.set_data(piece0.clone());
    m.do_received_action().expect("ignored untracked piece");
    // The buffer still holds only the hole + piece1 written at offset 16384.
    {
        let buf = buffer.borrow();
        assert_eq!(buf.len(), METADATA_PIECE_SIZE * 2);
        assert_eq!(&buf[METADATA_PIECE_SIZE..], &piece1[..]);
    }

    tracker.borrow_mut().add(0);
    m.do_received_action().expect("do_received_action");

    assert_eq!(*buffer.borrow(), metadata);
}