// Migrated from aria2 test/ExtensionMessageRegistryTest.cc

use aria2_rs::bittorrent::extension_message_registry::{
    str_bt_extension, key_bt_extension, ExtensionMessageRegistry, MAX_EXTENSION, UT_METADATA,
    UT_PEX,
};

// C++ test verifies that strBtExtension() returns the correct extension names:
// UT_PEX -> "ut_pex", UT_METADATA -> "ut_metadata", and returns null for unknown IDs.
#[test]
fn test_str_bt_extension() {
    assert_eq!(str_bt_extension(UT_PEX), Some("ut_pex"));
    assert_eq!(str_bt_extension(UT_METADATA), Some("ut_metadata"));
    assert_eq!(str_bt_extension(100), None);
}

// C++ test verifies that keyBtExtension() returns the correct extension IDs:
// "ut_pex" -> UT_PEX, "ut_metadata" -> UT_METADATA, and returns MAX_EXTENSION for unknown names.
#[test]
fn test_key_bt_extension() {
    assert_eq!(key_bt_extension("ut_pex"), UT_PEX);
    assert_eq!(key_bt_extension("ut_metadata"), UT_METADATA);
    assert_eq!(key_bt_extension("unknown"), MAX_EXTENSION);
}

// C++ test verifies ExtensionMessageRegistry behavior:
// - Initially getExtensionMessageID(UT_PEX) returns 0
// - getExtensionName returns null for IDs 0, 1, and 100
// - After setExtensionMessageID(UT_PEX, 1), getExtensionName(1) returns "ut_pex"
//   and getExtensionMessageID(UT_PEX) returns 1
// - After setExtensionMessageID(UT_METADATA, 127), IDs are stored independently
// - After removeExtension(UT_PEX), UT_METADATA still has ID 127, UT_PEX resets to 0,
//   and getExtensionName(1) returns null
#[test]
fn test_get_extension_message_id() {
    let mut reg = ExtensionMessageRegistry::new();
    assert_eq!(reg.get_extension_message_id(UT_PEX), 0);
    assert_eq!(reg.get_extension_name(0), None);
    assert_eq!(reg.get_extension_name(1), None);
    assert_eq!(reg.get_extension_name(100), None);

    reg.set_extension_message_id(UT_PEX, 1);

    assert_eq!(reg.get_extension_name(1), Some("ut_pex"));
    assert_eq!(reg.get_extension_message_id(UT_PEX), 1);

    reg.set_extension_message_id(UT_METADATA, 127);

    assert_eq!(reg.get_extension_message_id(UT_METADATA), 127);
    assert_eq!(reg.get_extension_message_id(UT_PEX), 1);

    reg.remove_extension(UT_PEX);

    assert_eq!(reg.get_extension_message_id(UT_METADATA), 127);
    assert_eq!(reg.get_extension_message_id(UT_PEX), 0);
    assert_eq!(reg.get_extension_name(1), None);
}