// Migrated from aria2 GroupIdTest.cc

use aria2_rs::group_id::{GroupId, GroupIdError};

#[test]
fn test_create() {
    GroupId::clear();
    let gid = GroupId::create();
    assert!(gid.is_some());
    let gid = gid.unwrap();
    assert_ne!(gid.get_numeric_id(), 0);
    // Importing the same numeric ID again should fail (already in use)
    assert!(GroupId::import(gid.get_numeric_id()).is_none());
    // Importing 0 should fail (reserved sentinel)
    assert!(GroupId::import(0).is_none());
}

#[test]
fn test_to_numeric_id() {
    // All zeros (16 '0' chars) should be invalid
    let hex = "0".repeat(16);
    assert_eq!(GroupId::to_numeric_id(&hex), Err(GroupIdError::Invalid));

    // All f's should be valid, equal to UINT64_MAX
    let hex = "f".repeat(16);
    assert_eq!(
        GroupId::to_numeric_id(&hex),
        Ok(u64::MAX)
    );

    // A known value
    assert_eq!(
        GroupId::to_numeric_id("1234567890abcdef"),
        Ok(1311768467294899695)
    );

    // 15 chars (too short) should be invalid
    let hex = "f".repeat(15);
    assert_eq!(GroupId::to_numeric_id(&hex), Err(GroupIdError::Invalid));

    // Empty string should be invalid
    assert_eq!(GroupId::to_numeric_id(""), Err(GroupIdError::Invalid));

    // Non-hex characters should be invalid
    assert_eq!(
        GroupId::to_numeric_id("1234567890abcdeg"),
        Err(GroupIdError::Invalid)
    );
}

#[test]
fn test_expand_unique() {
    GroupId::clear();

    let _ids: Vec<Option<GroupId>> = vec![
        GroupId::import(0xff80000000010000),
        GroupId::import(0xff80000000020001),
        GroupId::import(0xfff8000000030000),
    ];
    // All imports should succeed
    for id in &_ids {
        assert!(id.is_some());
    }

    // "ff8" matches two groups -> not unique
    assert_eq!(
        GroupId::expand_unique("ff8"),
        Err(GroupIdError::NotUnique)
    );

    // "ffg" has non-hex char -> invalid
    assert_eq!(
        GroupId::expand_unique("ffg"),
        Err(GroupIdError::Invalid)
    );

    // 17 chars -> invalid (too long)
    let long_prefix = "a".repeat(17);
    assert_eq!(
        GroupId::expand_unique(&long_prefix),
        Err(GroupIdError::Invalid)
    );

    // Empty string -> invalid
    assert_eq!(GroupId::expand_unique(""), Err(GroupIdError::Invalid));

    // "ff800000000" matches multiple -> not unique
    assert_eq!(
        GroupId::expand_unique("ff800000000"),
        Err(GroupIdError::NotUnique)
    );

    // Exact match for first group
    assert_eq!(
        GroupId::expand_unique("ff8000000001"),
        Ok(0xff80000000010000)
    );
    assert_eq!(
        GroupId::to_hex(0xff80000000010000),
        "ff80000000010000"
    );

    // Exact match for second group
    assert_eq!(
        GroupId::expand_unique("ff8000000002"),
        Ok(0xff80000000020001)
    );
    assert_eq!(
        GroupId::to_hex(0xff80000000020001),
        "ff80000000020001"
    );

    // Exact match for third group
    assert_eq!(
        GroupId::expand_unique("fff800000003"),
        Ok(0xfff8000000030000)
    );
    assert_eq!(
        GroupId::to_hex(0xfff8000000030000),
        "fff8000000030000"
    );

    // "ff80000000031" matches nothing -> not found
    assert_eq!(
        GroupId::expand_unique("ff80000000031"),
        Err(GroupIdError::NotFound)
    );
}

#[test]
fn test_to_hex() {
    assert_eq!(GroupId::to_hex(1311768467294899695), "1234567890abcdef");
    assert_eq!(GroupId::to_hex(1), "0000000000000001");
}

#[test]
fn test_to_abbrev_hex() {
    assert_eq!(GroupId::to_abbrev_hex(1311768467294899695), "123456");
    assert_eq!(GroupId::to_abbrev_hex(1), "000000");
}