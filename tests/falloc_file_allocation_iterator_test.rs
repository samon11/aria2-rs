// Migrated from aria2 test/FallocFileAllocationIteratorTest.cc

use aria2_rs::disk_writer::{DiskWriter, DefaultDiskWriter};
use aria2_rs::file::File;
use aria2_rs::file_allocation_iterator::{FileAllocationIterator, FallocFileAllocationIterator};

const K40: i64 = 40 * 1024;

/// C++ testAllocate: Tests that FallocFileAllocationIterator can allocate
/// file space. Creates a 10-byte file, then allocates 40_k bytes starting at
/// offset 10, and verifies the final file size is 40_k.
#[test]
fn test_allocate() {
    let out_dir = std::env::temp_dir().join("aria2_falloc_test");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let fname = out_dir.join("test_allocate");
    let fname_str = fname.to_string_lossy().into_owned();

    // Create a 10-byte file
    std::fs::write(&fname_str, b"0123456789").unwrap();
    let f = File::new(&fname_str);
    assert_eq!(10, f.size());

    let mut writer = DefaultDiskWriter::new(&fname_str);
    let offset: i64 = 10;
    let total_length: i64 = K40;

    // Open the existing file
    writer.open_existing_file(total_length).unwrap();

    let mut itr = FallocFileAllocationIterator::new(Box::new(writer), offset, total_length);

    itr.allocate_chunk().unwrap();
    assert!(itr.finished());

    assert_eq!(K40, File::new(&fname_str).size());

    let _ = std::fs::remove_dir_all(&out_dir);
}