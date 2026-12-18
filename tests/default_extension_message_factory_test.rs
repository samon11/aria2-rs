// Migrated from aria2-src/test/DefaultExtensionMessageFactoryTest.cc
//
// DefaultExtensionMessageFactory::create_message dispatches on the first
// byte of the payload (the extension message ID) and builds the matching
// extension message: ID 0 is the handshake, other IDs are looked up in the
// ExtensionMessageRegistry (UT_PEX, UT_METADATA, ...). Unknown IDs raise an
// Exception.
//
// The factory returns `Box<dyn ExtensionMessage>`, which (lacking downcast
// support) is verified through the trait's observable methods:
// get_extension_message_id, to_string_repr and get_payload.

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessageFactory;
use aria2_rs::bittorrent::default_extension_message_factory::DefaultExtensionMessageFactory;
use aria2_rs::bittorrent::extension_message_registry::{
    ExtensionMessageRegistry, UT_METADATA, UT_PEX,
};
use aria2_rs::bittorrent::handshake_extension_message::HandshakePeer;

/// A peer stub sufficient for factory construction; the factory only forwards
/// it to a handshake message, whose received action is not exercised here.
struct NoopPeer;

impl HandshakePeer for NoopPeer {
    fn set_port(&mut self, _port: u16) {}
    fn set_extension(&mut self, _key: i32, _id: u8) {}
    fn get_extension_message_id(&self, _key: i32) -> u8 {
        0
    }
    fn is_seeder(&self) -> bool {
        false
    }
    fn set_seeder(&mut self, _seeder: bool) {}
    fn reconfigure_session_resource(&mut self, _piece_length: u64, _total_length: u64) {}
}

fn make_factory(registry: ExtensionMessageRegistry) -> DefaultExtensionMessageFactory {
    let peer: Rc<RefCell<dyn HandshakePeer>> = Rc::new(RefCell::new(NoopPeer));
    DefaultExtensionMessageFactory::new(peer, Rc::new(registry))
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_unknown.
///
/// The peer's UT_PEX extension is set to 255 and the factory is asked to
/// create a message from the single byte 0xFF. Since no extension message
/// with ID 255 is registered, createMessage must throw an Exception.
#[test]
fn test_create_message_unknown() {
    let factory = make_factory(ExtensionMessageRegistry::new());
    let result = factory.create_message(&[255], 1);
    assert!(result.is_err());
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_Handshake.
///
/// Data is the single byte 0x00 followed by the bencoded dictionary
/// "d1:v5:aria2e". The factory must build a HandshakeExtensionMessage whose
/// client version is "aria2".
#[test]
fn test_create_message_handshake() {
    let factory = make_factory(ExtensionMessageRegistry::new());
    let mut data = vec![0u8];
    data.extend_from_slice(b"d1:v5:aria2e");
    let msg = factory
        .create_message(&data, data.len())
        .expect("handshake message");
    assert_eq!(msg.get_extension_message_id(), 0);
    assert!(msg.to_string_repr().contains("client=aria2"));
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_UTPex.
///
/// The registry assigns ID 1 to UT_PEX. The payload is the ID byte followed
/// by the bencoded dictionary with added/added.f/dropped compact peers. The
/// resulting UTPexExtensionMessage must report extension message ID 1.
#[test]
fn test_create_message_ut_pex() {
    let mut registry = ExtensionMessageRegistry::new();
    registry.set_extension_message_id(UT_PEX, 1);
    let factory = make_factory(registry);

    // packcompact IPv4 peers: 4-byte address + 2-byte big-endian port.
    let c1: [u8; 6] = [192, 168, 0, 1, 0x1a, 0xe1]; // 192.168.0.1:6881
    let c2: [u8; 6] = [10, 1, 1, 2, 0x27, 0x0f]; // 10.1.1.2:9999
    let c3: [u8; 6] = [192, 168, 0, 2, 0x1a, 0xe2]; // 192.168.0.2:6882
    let c4: [u8; 6] = [10, 1, 1, 3, 0x27, 0x10]; // 10.1.1.3:10000
    let added = [c1, c2].concat();
    let added_f = [0x00u8, 0x00];
    let dropped = [c3, c4].concat();

    let mut data = vec![1u8];
    data.extend_from_slice(b"d5:added12:");
    data.extend_from_slice(&added);
    data.extend_from_slice(b"7:added.f2:");
    data.extend_from_slice(&added_f);
    data.extend_from_slice(b"7:dropped12:");
    data.extend_from_slice(&dropped);
    data.push(b'e');

    let msg = factory
        .create_message(&data, data.len())
        .expect("ut_pex message");
    assert_eq!(msg.get_extension_message_id(), 1);
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_UTMetadataRequest.
///
/// The registry assigns ID 1 to UT_METADATA. The payload is the ID byte
/// followed by "d8:msg_typei0e5:piecei1ee". The resulting
/// UTMetadataRequestExtensionMessage must report index 1.
#[test]
fn test_create_message_ut_metadata_request() {
    let mut registry = ExtensionMessageRegistry::new();
    registry.set_extension_message_id(UT_METADATA, 1);
    let factory = make_factory(registry);

    let mut data = vec![1u8];
    data.extend_from_slice(b"d8:msg_typei0e5:piecei1ee");
    let msg = factory
        .create_message(&data, data.len())
        .expect("ut_metadata request");
    assert!(msg.to_string_repr().contains("piece=1"));
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_UTMetadataData.
///
/// The registry assigns ID 1 to UT_METADATA. The payload is the ID byte
/// followed by "d8:msg_typei1e5:piecei1e10:total_sizei300ee" plus 10 zero
/// bytes. The resulting UTMetadataDataExtensionMessage must report index 1,
/// total size 300 and data "0000000000" (10 zero bytes).
#[test]
fn test_create_message_ut_metadata_data() {
    let mut registry = ExtensionMessageRegistry::new();
    registry.set_extension_message_id(UT_METADATA, 1);
    let factory = make_factory(registry);

    let mut data = vec![1u8];
    data.extend_from_slice(b"d8:msg_typei1e5:piecei1e10:total_sizei300ee");
    data.extend_from_slice(&[0u8; 10]);
    let msg = factory
        .create_message(&data, data.len())
        .expect("ut_metadata data");
    assert!(msg.to_string_repr().contains("piece=1"));

    let payload = msg.get_payload();
    let payload_str = String::from_utf8_lossy(&payload).to_string();
    assert!(payload_str.contains("total_sizei300e"));
    assert_eq!(&payload[payload.len() - 10..], &[0u8; 10]);
}

/// Mirrors DefaultExtensionMessageFactoryTest::testCreateMessage_UTMetadataReject.
///
/// The registry assigns ID 1 to UT_METADATA. The payload is the ID byte
/// followed by "d8:msg_typei2e5:piecei1ee". The resulting
/// UTMetadataRejectExtensionMessage must report index 1.
#[test]
fn test_create_message_ut_metadata_reject() {
    let mut registry = ExtensionMessageRegistry::new();
    registry.set_extension_message_id(UT_METADATA, 1);
    let factory = make_factory(registry);

    let mut data = vec![1u8];
    data.extend_from_slice(b"d8:msg_typei2e5:piecei1ee");
    let msg = factory
        .create_message(&data, data.len())
        .expect("ut_metadata reject");
    assert!(msg.to_string_repr().contains("piece=1"));
}