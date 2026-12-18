// Migrated from aria2 test/SingleFileAllocationIteratorTest.cc

use aria2_rs::disk_writer::{DiskWriter, DefaultDiskWriter};
use aria2_rs::file::File;
use aria2_rs::file_allocation_iterator::{FileAllocationIterator, SingleFileAllocationIterator};

const K32: i64 = 32 * 1024;
const K8: i64 = 8 * 1024;
const K40: i64 = 40 * 1024;

/// C++ testAllocate: Tests that SingleFileAllocationIterator correctly
/// extends a file to the specified total length. Creates a 10-byte file,
/// allocates 40_k bytes starting at offset 10, and verifies the final file
/// size is 40_k.
#[test]
fn test_allocate() {
    let out_dir = std::env::temp_dir().join("aria2_single_alloc_test");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let fname = out_dir.join("test_allocate");
    let fname_str = fname.to_string_lossy().into_owned();

    // Create a 10-byte file
    std::fs::write(&fname_str, b"0123456789").unwrap();
    let x = File::new(&fname_str);
    assert_eq!(10, x.size());

    let mut writer = DefaultDiskWriter::new(&fname_str);
    let offset: i64 = 10;
    let total_length: i64 = K32 + K8; // 40_k

    // Open the existing file
    writer.open_existing_file(total_length).unwrap();

    let mut itr = SingleFileAllocationIterator::new(Box::new(writer), offset, total_length);
    itr.init();

    while !itr.finished() {
        itr.allocate_chunk().unwrap();
    }

    assert_eq!(K40, File::new(&fname_str).size());

    let _ = std::fs::remove_dir_all(&out_dir);
}