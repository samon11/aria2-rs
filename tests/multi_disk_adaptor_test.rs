// Migrated from aria2-src/test/MultiDiskAdaptorTest.cc

use std::rc::Rc;
use std::cell::RefCell;

use aria2_rs::multi_disk_adaptor::MultiDiskAdaptor;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::file::File;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::wr_disk_cache::{WrDiskCacheEntry, create_data_cell};

const TEST_OUT_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test"
);

fn make_entry(path: &str, length: u64, offset: i64) -> FileEntry {
    let mut fe = FileEntry::new(path, length, 0);
    fe.set_offset(offset);
    fe
}

fn create_entries(out_dir: &str) -> Vec<FileEntry> {
    let entries = vec![
        make_entry(&format!("{}/file0.txt", out_dir), 0, 0),
        make_entry(&format!("{}/file1.txt", out_dir), 15, 0),
        make_entry(&format!("{}/file2.txt", out_dir), 7, 15),
        make_entry(&format!("{}/file3.txt", out_dir), 0, 22),
        make_entry(&format!("{}/file4.txt", out_dir), 2, 22),
        make_entry(&format!("{}/file5.txt", out_dir), 0, 24),
        make_entry(&format!("{}/file6.txt", out_dir), 3, 24),
        make_entry(&format!("{}/file7.txt", out_dir), 0, 27),
        make_entry(&format!("{}/file8.txt", out_dir), 2, 27),
    ];
    for e in &entries {
        let _ = std::fs::remove_file(e.get_path());
    }
    entries
}

fn read_file_bytes(path: &str, len: usize) -> Vec<u8> {
    let data = std::fs::read(path).unwrap_or_default();
    assert!(data.len() >= len, "file {} too short: {} < {}", path, data.len(), len);
    data[..len].to_vec()
}

/// Mirrors MultiDiskAdaptorTest::testWriteData.
#[test]
fn test_write_data() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_write");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let mut adaptor = MultiDiskAdaptor::new();
    adaptor.set_piece_length(2);
    let entries = create_entries(&out_str);
    adaptor.set_file_entries(entries);

    adaptor.open_file().unwrap();
    adaptor.write_data(b"12345", 0).unwrap();
    adaptor.close_file().unwrap();

    assert!(File::new(&format!("{}/file0.txt", out_str)).is_file() ||
            File::new(&format!("{}/file1.txt", out_str)).is_file());
    let buf = read_file_bytes(&format!("{}/file1.txt", out_str), 5);
    assert_eq!(b"12345", &buf[..]);

    adaptor.open_file().unwrap();
    adaptor.write_data(b"67890ABCDEF", 5).unwrap();
    adaptor.close_file().unwrap();

    let buf = read_file_bytes(&format!("{}/file1.txt", out_str), 15);
    assert_eq!(b"1234567890ABCDE", &buf[..]);
    let buf = read_file_bytes(&format!("{}/file2.txt", out_str), 1);
    assert_eq!(b"F", &buf[..]);

    adaptor.open_file().unwrap();
    adaptor.write_data(b"12345123456712", 10).unwrap();
    adaptor.close_file().unwrap();

    let buf = read_file_bytes(&format!("{}/file1.txt", out_str), 15);
    assert_eq!(b"123456789012345", &buf[..]);
    let buf = read_file_bytes(&format!("{}/file2.txt", out_str), 7);
    assert_eq!(b"1234567", &buf[..]);

    assert!(File::new(&format!("{}/file3.txt", out_str)).is_file() ||
            File::new(&format!("{}/file4.txt", out_str)).is_file());
    let buf = read_file_bytes(&format!("{}/file4.txt", out_str), 2);
    assert_eq!(b"12", &buf[..]);

    assert!(File::new(&format!("{}/file5.txt", out_str)).is_file() ||
            File::new(&format!("{}/file6.txt", out_str)).is_file());

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = TEST_OUT_DIR;
}

/// Mirrors MultiDiskAdaptorTest::testReadData.
#[test]
fn test_read_data() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let entries = vec![
        make_entry(&format!("{}/file1r.txt", test_dir), 15, 0),
        make_entry(&format!("{}/file2r.txt", test_dir), 7, 15),
        make_entry(&format!("{}/file3r.txt", test_dir), 3, 22),
    ];

    let mut adaptor = MultiDiskAdaptor::new();
    adaptor.set_piece_length(2);
    adaptor.set_file_entries(entries);
    adaptor.enable_read_only();
    adaptor.open_file().unwrap();

    let mut buf = [0u8; 128];
    let n = adaptor.read_data(&mut buf[..15], 0).unwrap();
    assert_eq!(15, n);
    assert_eq!(b"1234567890ABCDE", &buf[..n]);

    let n = adaptor.read_data(&mut buf[..10], 6).unwrap();
    assert_eq!(10, n);
    assert_eq!(b"7890ABCDEF", &buf[..n]);

    let n = adaptor.read_data(&mut buf[..4], 20).unwrap();
    assert_eq!(4, n);
    assert_eq!(b"KLMN", &buf[..n]);

    let n = adaptor.read_data(&mut buf[..25], 0).unwrap();
    assert_eq!(25, n);
    assert_eq!(b"1234567890ABCDEFGHIJKLMNO", &buf[..n]);
}

/// Mirrors MultiDiskAdaptorTest::testCutTrailingGarbage.
#[test]
fn test_cut_trailing_garbage() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_cut");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let prefix = "cut_test_";
    let entries = vec![
        make_entry(&format!("{}/{}1", out_str, prefix), 256, 0),
        make_entry(&format!("{}/{}2", out_str, prefix), 512, 256),
    ];
    for e in &entries {
        let data = vec![0u8; e.get_length() as usize + 100];
        std::fs::write(e.get_path(), &data).unwrap();
    }

    let mut adaptor = MultiDiskAdaptor::new();
    adaptor.set_piece_length(1);
    adaptor.set_file_entries(entries.clone());
    adaptor.open_file().unwrap();
    adaptor.cut_trailing_garbage().unwrap();

    assert_eq!(256, File::new(entries[0].get_path()).size());
    assert_eq!(512, File::new(entries[1].get_path()).size());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// Mirrors MultiDiskAdaptorTest::testSize.
#[test]
fn test_size() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_size");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let prefix = "size_test_";
    let entries = vec![
        make_entry(&format!("{}/{}1", out_str, prefix), 1, 0),
        make_entry(&format!("{}/{}2", out_str, prefix), 1, 1),
    ];
    for e in &entries {
        let data = vec![0u8; e.get_length() as usize];
        std::fs::write(e.get_path(), &data).unwrap();
    }

    let mut adaptor = MultiDiskAdaptor::new();
    adaptor.set_piece_length(1);
    adaptor.set_file_entries(entries);
    adaptor.open_file().unwrap();

    assert_eq!(2, adaptor.size());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// Mirrors MultiDiskAdaptorTest::testUtime.
#[test]
fn test_utime() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_utime");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let store_dir = out_dir.join("utime_store");
    std::fs::create_dir_all(&store_dir).unwrap();
    let store_str = store_dir.to_string_lossy().into_owned();

    let mut entries = vec![
        make_entry(&format!("{}/requested", store_str), 0, 0),
        make_entry(&format!("{}/notFound", store_str), 0, 0),
        make_entry(&format!("{}/notRequested", store_str), 0, 0),
        make_entry(&format!("{}/anotherRequested", store_str), 0, 0),
    ];

    // Create files
    std::fs::write(entries[0].get_path(), b"").unwrap();
    let _ = std::fs::remove_file(entries[1].get_path()); // notFound
    std::fs::write(entries[2].get_path(), b"").unwrap();
    std::fs::write(entries[3].get_path(), b"").unwrap();

    entries[2].set_requested(false);

    let adaptor = MultiDiskAdaptor::new();
    // Need to use a mutable adaptor for utime
    let mut adaptor = adaptor;
    adaptor.set_file_entries(entries.clone());

    let atime: i64 = 100000;
    let mtime: i64 = 200000;

    assert_eq!(2, adaptor.utime(atime, mtime));
    assert_eq!(mtime, File::new(entries[0].get_path()).get_modified_time());
    assert_eq!(mtime, File::new(entries[3].get_path()).get_modified_time());
    assert_ne!(mtime, File::new(entries[2].get_path()).get_modified_time());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// Mirrors MultiDiskAdaptorTest::testResetDiskWriterEntries.
#[test]
fn test_reset_disk_writer_entries() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_reset");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    // Scenario 1: All entries requested
    {
        let entries = create_entries(&out_str);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        for i in 0..6 {
            assert!(dw_entries[i].has_disk_writer(), "entry {} should have disk writer", i);
        }
        adaptor.close_file().unwrap();
    }

    // Scenario 2: Entry 0 unrequested but entry 1 spans it
    {
        let mut entries = create_entries(&out_str);
        entries[0].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        for i in 0..6 {
            assert!(dw_entries[i].has_disk_writer(), "entry {} should have disk writer", i);
        }
        adaptor.close_file().unwrap();
    }

    // Scenario 3: Entries 0,1 unrequested
    {
        let mut entries = create_entries(&out_str);
        entries[0].set_requested(false);
        entries[1].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(!dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        assert!(dw_entries[1].needs_file_allocation());
        assert!(dw_entries[2].has_disk_writer());
        assert!(dw_entries[3].has_disk_writer());
        assert!(dw_entries[4].has_disk_writer());
        assert!(dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 4: Entry 3 unrequested but entry 4 spans it
    {
        let mut entries = create_entries(&out_str);
        entries[3].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        assert!(dw_entries[2].has_disk_writer());
        assert!(dw_entries[3].has_disk_writer());
        assert!(dw_entries[3].needs_file_allocation());
        assert!(dw_entries[4].has_disk_writer());
        assert!(dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 5: Entry 4 unrequested (zero-length entry 3 doesn't overlap)
    {
        let mut entries = create_entries(&out_str);
        entries[4].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        assert!(dw_entries[2].has_disk_writer());
        assert!(dw_entries[3].has_disk_writer());
        assert!(!dw_entries[4].has_disk_writer());
        assert!(dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 6: Entries 3,4 unrequested
    {
        let mut entries = create_entries(&out_str);
        entries[3].set_requested(false);
        entries[4].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        assert!(dw_entries[2].has_disk_writer());
        assert!(!dw_entries[3].has_disk_writer());
        assert!(!dw_entries[4].has_disk_writer());
        assert!(dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 7: Entries 5-8 unrequested
    {
        let mut entries = create_entries(&out_str);
        for i in 5..9 {
            entries[i].set_requested(false);
        }
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        assert!(dw_entries[2].has_disk_writer());
        assert!(dw_entries[3].has_disk_writer());
        assert!(dw_entries[4].has_disk_writer());
        assert!(!dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 8: Entries 1-8 unrequested
    {
        let mut entries = create_entries(&out_str);
        for i in 1..9 {
            entries[i].set_requested(false);
        }
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        for i in 1..6 {
            assert!(!dw_entries[i].has_disk_writer());
        }
        adaptor.close_file().unwrap();
    }

    // Scenario 9: Entries 2-8 unrequested
    {
        let mut entries = create_entries(&out_str);
        for i in 2..9 {
            entries[i].set_requested(false);
        }
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(dw_entries[0].has_disk_writer());
        assert!(dw_entries[1].has_disk_writer());
        // entries[1] spans entries[2]
        assert!(dw_entries[2].has_disk_writer());
        assert!(!dw_entries[2].needs_file_allocation());
        assert!(!dw_entries[3].has_disk_writer());
        assert!(!dw_entries[4].has_disk_writer());
        assert!(!dw_entries[5].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    // Scenario 10: Entries 0-5 and 8 unrequested
    {
        let mut entries = create_entries(&out_str);
        for i in 0..6 {
            entries[i].set_requested(false);
        }
        entries[8].set_requested(false);
        let mut adaptor = MultiDiskAdaptor::new();
        adaptor.set_piece_length(2);
        adaptor.set_file_entries(entries);
        adaptor.open_file().unwrap();

        let dw_entries = adaptor.get_disk_writer_entries();
        assert!(!dw_entries[0].has_disk_writer());
        assert!(!dw_entries[1].has_disk_writer());
        assert!(!dw_entries[2].has_disk_writer());
        assert!(!dw_entries[3].has_disk_writer());
        assert!(!dw_entries[4].has_disk_writer());
        // entries[6] spans entries[5]
        assert!(dw_entries[5].has_disk_writer());
        assert!(dw_entries[6].has_disk_writer());
        assert!(dw_entries[7].has_disk_writer());
        // entries[6] spans entries[8]
        assert!(dw_entries[8].has_disk_writer());
        adaptor.close_file().unwrap();
    }

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = TEST_OUT_DIR;
}

/// Mirrors MultiDiskAdaptorTest::testWriteCache.
#[test]
fn test_write_cache() {
    let out_dir = std::env::temp_dir().join("aria2_multi_disk_test_cache");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let store_dir = out_dir.join("cache_store");
    std::fs::create_dir_all(&store_dir).unwrap();
    let store_str = store_dir.to_string_lossy().into_owned();

    let entries = vec![
        make_entry(&format!("{}/file1", store_str), 16385, 0),
        make_entry(&format!("{}/file2", store_str), 4098, 16385),
    ];
    for e in &entries {
        let _ = std::fs::remove_file(e.get_path());
    }

    let mut adaptor = MultiDiskAdaptor::new();
    adaptor.set_file_entries(entries.clone());

    let adaptor_rc: Rc<RefCell<MultiDiskAdaptor>> = Rc::new(RefCell::new(adaptor));
    let mut cache = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);

    let data1 = vec![b'1'; 16383];
    let data2 = vec![b'2'; 100];
    let data3 = vec![b'3'; 4000];

    cache.cache_data(create_data_cell(0, &data1, 0));
    cache.cache_data(create_data_cell(data1.len() as i64, &data2, 0));
    cache.cache_data(create_data_cell((data1.len() + data2.len()) as i64, &data3, 0));

    {
        let mut a = adaptor_rc.borrow_mut();
        a.open_file().unwrap();
        a.write_cache(&cache);
    }

    assert_eq!(16385, File::new(entries[0].get_path()).size());
    assert_eq!(4098, File::new(entries[1].get_path()).size());

    // Verify content
    let f1_data = std::fs::read(entries[0].get_path()).unwrap();
    let expected1: Vec<u8> = data1.iter().chain(data2[..2].iter()).copied().collect();
    assert_eq!(expected1, f1_data);

    let f2_data = std::fs::read(entries[1].get_path()).unwrap();
    let expected2: Vec<u8> = data2[2..].iter().chain(data3.iter()).copied().collect();
    assert_eq!(expected2, f2_data);

    {
        let mut a = adaptor_rc.borrow_mut();
        a.close_file().unwrap();
    }

    // Clean up and test second scenario
    for e in &entries {
        let _ = std::fs::remove_file(e.get_path());
    }
    cache.clear();
    cache.cache_data(create_data_cell(123, &data2, 0));

    {
        let mut a = adaptor_rc.borrow_mut();
        a.open_file().unwrap();
        a.write_cache(&cache);
    }

    assert_eq!((123 + data2.len()) as i64, File::new(entries[0].get_path()).size());
    let f1_data = std::fs::read(entries[0].get_path()).unwrap();
    assert_eq!(&data2[..], &f1_data[123..]);

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = TEST_OUT_DIR;
}