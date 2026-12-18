// Migrated from aria2-src/test/DefaultDiskWriterTest.cc

use aria2_rs::disk_writer::{DiskWriter, DefaultDiskWriter};

const TEST_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test/4096chunk.txt"
);

/// Mirrors DefaultDiskWriterTest::testSize.
#[test]
fn test_size() {
    let mut dw = DefaultDiskWriter::new(TEST_FILE);
    dw.enable_read_only();
    dw.open_existing_file(0).unwrap();
    assert_eq!(4096, dw.size());
}