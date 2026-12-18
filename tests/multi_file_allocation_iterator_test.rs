// Migrated from aria2 test/MultiFileAllocationIteratorTest.cc

use aria2_rs::multi_disk_adaptor::MultiDiskAdaptor;
use aria2_rs::disk_writer::{DiskWriter, DefaultDiskWriter};
use aria2_rs::file::File;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::file_allocation_iterator::FileAllocationIterator;

const K1: i64 = 1024;

fn make_entry(path: &str, length: u64, offset: i64, requested: bool) -> FileEntry {
    let mut fe = FileEntry::new(path, length, 0);
    fe.set_offset(offset);
    fe.set_requested(requested);
    fe
}

/// C++ testAllocate: Tests that MultiFileAllocationIterator allocates
/// correct file sizes for multiple files via MultiDiskAdaptor.
#[test]
fn test_allocate() {
    let out_dir = std::env::temp_dir().join("aria2_multi_alloc_test");
    let _ = std::fs::remove_dir_all(&out_dir);
    let store_dir = out_dir.join("alloc_store");
    std::fs::create_dir_all(&store_dir).unwrap();
    let store_str = store_dir.to_string_lossy().into_owned();

    let length1: i64 = 32769;
    let length2: i64 = 0;
    let length3: i64 = 8;
    let length4: i64 = 10;
    let length5: i64 = 20;
    let length6: i64 = 30;

    let mut offset: i64 = 0;
    let file_entry1 = make_entry(&format!("{}/file1", store_str), length1 as u64, offset, true);
    offset += length1;
    let file_entry2 = make_entry(&format!("{}/file2", store_str), length2 as u64, offset, true);
    offset += length2;
    let file_entry3 = make_entry(&format!("{}/file3", store_str), length3 as u64, offset, true);
    offset += length3;
    let file_entry4 = make_entry(&format!("{}/file4", store_str), length4 as u64, offset, false);
    offset += length4;
    let file_entry5 = make_entry(&format!("{}/file5", store_str), length5 as u64, offset, true);
    offset += length5;
    let file_entry6 = make_entry(&format!("{}/file6", store_str), length6 as u64, offset, false);

    let fs = vec![file_entry1.clone(), file_entry2.clone(), file_entry3.clone(),
                  file_entry4.clone(), file_entry5.clone(), file_entry6.clone()];

    // Remove any existing files
    for fe in &fs {
        let _ = std::fs::remove_file(fe.get_path());
    }

    let mut disk_adaptor = MultiDiskAdaptor::new();
    disk_adaptor.set_piece_length(1);
    disk_adaptor.set_file_entries(fs.clone());

    disk_adaptor.init_and_open_file().unwrap();

    let mut allocitr = disk_adaptor.file_allocation_iterator();
    while !allocitr.finished() {
        allocitr.allocate_chunk().unwrap();
    }

    assert_eq!(length1, File::new(file_entry1.get_path()).size());
    assert_eq!(length2, File::new(file_entry2.get_path()).size());
    assert_eq!(length3, File::new(file_entry3.get_path()).size());
    assert!(!File::new(file_entry4.get_path()).is_file());
    assert_eq!(length5, File::new(file_entry5.get_path()).size());
    assert!(!File::new(file_entry6.get_path()).is_file());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// C++ testMakeDiskWriterEntries: Tests that MultiFileAllocationIterator
/// correctly creates DiskWriterEntry objects for each file.
#[test]
fn test_make_disk_writer_entries() {
    let out_dir = std::env::temp_dir().join("aria2_multi_alloc_test_mke");
    let _ = std::fs::remove_dir_all(&out_dir);
    let store_dir = out_dir.join("mke_store");
    std::fs::create_dir_all(&store_dir).unwrap();
    let store_str = store_dir.to_string_lossy().into_owned();

    let fs = vec![
        make_entry(&format!("{}/file1", store_str), 1536, 0, true),
        make_entry(&format!("{}/file2", store_str), 2048, 1536, false),
        make_entry(&format!("{}/file3", store_str), 1024, 3584, true),
        make_entry(&format!("{}/file4", store_str), 1024, 4608, false),
        make_entry(&format!("{}/file5", store_str), 1024, 5632, false),
        make_entry(&format!("{}/file6", store_str), 1024, 6656, false),
        make_entry(&format!("{}/file7", store_str), 256, 7680, false),
        make_entry(&format!("{}/file8", store_str), 255, 7936, true),
        make_entry(&format!("{}/file9", store_str), 1025, 8191, false),
        make_entry(&format!("{}/fileA", store_str), 1024, 9216, false),
        make_entry(&format!("{}/fileB", store_str), 1024, 10240, true),
    ];

    // Remove all files
    for fe in &fs {
        let _ = std::fs::remove_file(fe.get_path());
    }

    // Create empty file4
    std::fs::write(fs[3].get_path(), b"").unwrap();

    let mut disk_adaptor = MultiDiskAdaptor::new();
    disk_adaptor.set_file_entries(fs.clone());
    disk_adaptor.set_piece_length(K1);
    disk_adaptor.open_file().unwrap();

    let allocitr = disk_adaptor.file_allocation_iterator();
    let entries = allocitr.get_disk_writer_entries();
    assert_eq!(11, entries.len());

    // file1: requested, needs allocation, has disk writer
    assert_eq!(fs[0].get_path(), entries[0].get_file_path());
    assert!(entries[0].needs_file_allocation());
    assert!(entries[0].has_disk_writer());

    // file2: not requested, but spans file1's last piece -> needs allocation, has dw
    assert_eq!(fs[1].get_path(), entries[1].get_file_path());
    assert!(entries[1].needs_file_allocation());
    assert!(entries[1].has_disk_writer());

    // file3: requested
    assert_eq!(fs[2].get_path(), entries[2].get_file_path());
    assert!(entries[2].needs_file_allocation());
    assert!(entries[2].has_disk_writer());

    // file4: not requested, but file exists -> has dw, no allocation needed
    assert_eq!(fs[3].get_path(), entries[3].get_file_path());
    assert!(!entries[3].needs_file_allocation());
    assert!(entries[3].has_disk_writer());

    // file5: not requested, no overlap -> no dw
    assert_eq!(fs[4].get_path(), entries[4].get_file_path());
    assert!(!entries[4].needs_file_allocation());
    assert!(!entries[4].has_disk_writer());

    // file6: not requested, but backward pass finds overlap -> needs alloc, has dw
    assert_eq!(fs[5].get_path(), entries[5].get_file_path());
    assert!(entries[5].needs_file_allocation());
    assert!(entries[5].has_disk_writer());

    // file7: not requested, backward pass -> needs alloc, has dw
    assert_eq!(fs[6].get_path(), entries[6].get_file_path());
    assert!(entries[6].needs_file_allocation());
    assert!(entries[6].has_disk_writer());

    // file8: requested
    assert_eq!(fs[7].get_path(), entries[7].get_file_path());
    assert!(entries[7].needs_file_allocation());
    assert!(entries[7].has_disk_writer());

    // file9: not requested, but file9 has length 1025 which spans into fileA's range
    // Actually file9 is not requested and no overlap from backward pass
    assert_eq!(fs[8].get_path(), entries[8].get_file_path());
    assert!(!entries[8].needs_file_allocation());
    assert!(entries[8].has_disk_writer());

    // fileA: not requested, no dw
    assert_eq!(fs[9].get_path(), entries[9].get_file_path());
    assert!(!entries[9].needs_file_allocation());
    assert!(!entries[9].has_disk_writer());

    // fileB: requested
    assert_eq!(fs[10].get_path(), entries[10].get_file_path());
    assert!(entries[10].needs_file_allocation());
    assert!(entries[10].has_disk_writer());

    disk_adaptor.close_file().unwrap();
    let _ = std::fs::remove_dir_all(&out_dir);
}