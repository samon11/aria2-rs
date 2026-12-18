// Migrated from aria2 test/InorderURISelectorTest.cc
//
// The `InorderURISelector` type already exists in aria2-rs: it was migrated
// together with the rest of the FileEntry URI machinery in
// `src/file_entry.rs` (next to the `URISelector` trait), so this test drives
// that existing implementation instead of introducing a duplicate module.

use aria2_rs::file_entry::{FileEntry, InorderURISelector, URISelector};

/// Mirrors InorderURISelectorTest::testSelect.
///
/// C++ fixture (setUp): a FileEntry with URIs ["http://alpha/file",
/// "ftp://alpha/file", "http://bravo/file"] and a fresh InorderURISelector.
///
/// Repeated select(&fileEntry, usedHosts) with an empty usedHosts vector
/// returns the URIs strictly in order:
/// - "http://alpha/file"
/// - "ftp://alpha/file"
/// - "http://bravo/file"
/// - "" (empty string once all URIs are exhausted)
#[test]
fn test_select() {
    let mut file_entry = FileEntry::default();
    file_entry.set_uris(&[
        "http://alpha/file".to_string(),
        "ftp://alpha/file".to_string(),
        "http://bravo/file".to_string(),
    ]);

    let sel = InorderURISelector;
    let used_hosts: Vec<(usize, String)> = Vec::new();

    assert_eq!(
        sel.select(&mut file_entry, &used_hosts),
        "http://alpha/file"
    );
    assert_eq!(sel.select(&mut file_entry, &used_hosts), "ftp://alpha/file");
    assert_eq!(sel.select(&mut file_entry, &used_hosts), "http://bravo/file");
    assert_eq!(sel.select(&mut file_entry, &used_hosts), "");
}
