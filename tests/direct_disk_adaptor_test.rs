// Migrated from aria2-src/test/DirectDiskAdaptorTest.cc

use std::rc::Rc;
use std::cell::RefCell;

use aria2_rs::direct_disk_adaptor::DirectDiskAdaptor;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::disk_writer::{DiskWriter, DefaultDiskWriter};
use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::file::File;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::wr_disk_cache::{WrDiskCacheEntry, create_data_cell};

const TEST_OUT_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../aria2-src/test"
);

/// Mirrors DirectDiskAdaptorTest::testCutTrailingGarbage.
#[test]
fn test_cut_trailing_garbage() {
    let out_dir = std::env::temp_dir().join("aria2_direct_disk_adaptor_test_cut");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let fname = format!("{}/test_cut_trailing", out_str);
    // Create file with 256+100 bytes
    let data = vec![0u8; 356];
    std::fs::write(&fname, &data).unwrap();

    let mut entry = FileEntry::new(&fname, 256, 0);
    entry.set_offset(0);
    let file_entries = vec![entry.clone()];

    let mut adaptor = DirectDiskAdaptor::new();
    adaptor.set_disk_writer(Box::new(DefaultDiskWriter::new(&fname)));
    adaptor.set_total_length(256);
    adaptor.set_file_entries(file_entries);
    adaptor.open_file().unwrap();

    adaptor.cut_trailing_garbage().unwrap();

    assert_eq!(256, File::new(&fname).size());

    let _ = std::fs::remove_dir_all(&out_dir);
    let _ = entry; // suppress unused warning
}

/// Mirrors DirectDiskAdaptorTest::testWriteCache.
#[test]
fn test_write_cache() {
    let mut adaptor = DirectDiskAdaptor::new();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let dw = ByteArrayDiskWriter::with_buffer(Rc::clone(&buf));
    adaptor.set_disk_writer(Box::new(dw));

    let adaptor_rc: Rc<RefCell<DirectDiskAdaptor>> = Rc::new(RefCell::new(adaptor));
    let mut cache = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn aria2_rs::disk_adaptor::DiskAdaptor>>);

    // Test 1: cache two segments at offset 5
    let data1 = vec![b'1'; 4096];
    let data2 = vec![b'2'; 4094];
    cache.cache_data(create_data_cell(5, &data1, 0));
    cache.cache_data(create_data_cell(5 + 4096, &data2, 0));

    {
        let mut a = adaptor_rc.borrow_mut();
        a.write_cache(&cache);
    }

    let result = String::from_utf8_lossy(&buf.borrow()).into_owned();
    let combined: String = data1.iter().chain(data2.iter()).map(|&b| b as char).collect();
    assert_eq!(combined, &result[5..]);

    // Test 2: clear, cache single segment at offset 4k
    cache.clear();
    buf.borrow_mut().clear();
    cache.cache_data(create_data_cell(4096, &data1, 0));

    {
        let mut a = adaptor_rc.borrow_mut();
        a.write_cache(&cache);
    }

    let result = String::from_utf8_lossy(&buf.borrow()).into_owned();
    assert_eq!(data1.len(), result.len() - 4096);
    assert_eq!(&result[4096..], &combined[..4096]);

    // Test 3: clear, set existing string "???????", cache "abc" at 0 and "efg" at 4
    cache.clear();
    *buf.borrow_mut() = b"???????".to_vec();
    cache.cache_data(create_data_cell(0, b"abc", 0));
    cache.cache_data(create_data_cell(4, b"efg", 0));

    {
        let mut a = adaptor_rc.borrow_mut();
        a.write_cache(&cache);
    }

    let result = String::from_utf8_lossy(&buf.borrow()).into_owned();
    assert_eq!("abc?efg", result);

    let _ = TEST_OUT_DIR;
}