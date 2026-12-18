// Migrated from aria2 test/UTMetadataRejectExtensionMessageTest.cc

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::ut_metadata_reject_extension_message::UTMetadataRejectExtensionMessage;

/// Mirrors UTMetadataRejectExtensionMessageTest::testGetExtensionMessageID.
///
/// Creates a UTMetadataRejectExtensionMessage with ID 1. Asserts that
/// get_extension_message_id() returns 1.
#[test]
fn test_get_extension_message_id() {
    let msg = UTMetadataRejectExtensionMessage::new(1);
    assert_eq!(msg.get_extension_message_id(), 1);
}

/// Mirrors UTMetadataRejectExtensionMessageTest::testGetBencodedReject.
///
/// Creates a UTMetadataRejectExtensionMessage with ID 1. Sets index to 1.
/// Asserts that get_payload() returns "d8:msg_typei2e5:piecei1ee".
#[test]
fn test_get_bencoded_reject() {
    let mut msg = UTMetadataRejectExtensionMessage::new(1);
    msg.set_index(1);
    assert_eq!(
        String::from_utf8_lossy(&msg.get_payload()),
        "d8:msg_typei2e5:piecei1ee"
    );
}

/// Mirrors UTMetadataRejectExtensionMessageTest::testToString.
///
/// Creates a UTMetadataRejectExtensionMessage with ID 1. Sets index to
/// 100. Asserts that to_string() returns "ut_metadata reject piece=100".
#[test]
fn test_to_string() {
    let mut msg = UTMetadataRejectExtensionMessage::new(1);
    msg.set_index(100);
    assert_eq!(msg.to_string_repr(), "ut_metadata reject piece=100");
}

/// Mirrors UTMetadataRejectExtensionMessageTest::testDoReceivedAction.
///
/// Creates a UTMetadataRejectExtensionMessage with ID 1. Sets index to 0.
/// Calls do_received_action() and asserts that an error is returned (the
/// reject message indicates the remote peer cannot fulfill the request,
/// so the download should be aborted).
#[test]
fn test_do_received_action() {
    let mut msg = UTMetadataRejectExtensionMessage::new(1);
    msg.set_index(0);
    let result = msg.do_received_action();
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err(),
        "Drop connection because peer didn't offer metadata."
    );
}