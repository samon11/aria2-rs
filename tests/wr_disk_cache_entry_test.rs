// Migrated from aria2 test/WrDiskCacheEntryTest.cc

use std::rc::Rc;
use std::cell::RefCell;

use aria2_rs::direct_disk_adaptor::DirectDiskAdaptor;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::wr_disk_cache::{WrDiskCacheEntry, DataCell, create_data_cell};

/// C++ testWriteToDisk: Tests that WrDiskCacheEntry::writeToDisk() flushes
/// cached data to disk, gaps between data cells are filled with zeros,
/// and the entry size is reset to zero after writing.
#[test]
fn test_write_to_disk() {
    let mut adaptor = DirectDiskAdaptor::new();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let dw = ByteArrayDiskWriter::with_buffer(Rc::clone(&buf));
    adaptor.set_disk_writer(Box::new(dw));
    let adaptor_rc: Rc<RefCell<DirectDiskAdaptor>> = Rc::new(RefCell::new(adaptor));

    let mut e = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);
    // createDataCell(0, "??01234567", 2) -> caches "01234567" at goff=0
    e.cache_data(create_data_cell(0, b"??01234567", 2));
    // createDataCell(8, "890") -> caches "890" at goff=8
    e.cache_data(create_data_cell(8, b"890", 0));
    e.write_to_disk();

    assert_eq!(0, e.get_size());
    assert_eq!("01234567890", String::from_utf8_lossy(&buf.borrow()).into_owned());
}

/// C++ testAppend: Tests that WrDiskCacheEntry::append() correctly appends
/// data to the last cached cell when there is remaining capacity, and
/// returns 0 when the data cannot be appended.
#[test]
fn test_append() {
    let mut adaptor = DirectDiskAdaptor::new();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let dw = ByteArrayDiskWriter::with_buffer(Rc::clone(&buf));
    adaptor.set_disk_writer(Box::new(dw));
    let adaptor_rc: Rc<RefCell<DirectDiskAdaptor>> = Rc::new(RefCell::new(adaptor));

    let mut e = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);

    // Create a DataCell manually: goff=0, offset=2, capacity=6, len=3, data="??foo"
    let cell = Rc::new(RefCell::new(DataCell {
        goff: 0,
        data: b"??foo\0\0\0".to_vec(), // 8 bytes: offset(2) + capacity(6)
        offset: 2,
        len: 3,
        capacity: 6,
    }));
    e.cache_data(Rc::clone(&cell));

    // append(3, "barbaz", 6) -> appends "bar" (3 bytes, limited by remaining capacity)
    let appended = e.append(3, b"barbaz");
    assert_eq!(3, appended);
    assert_eq!(6, cell.borrow().len);
    assert_eq!(6, e.get_size());

    // append(7, "FOO", 3) -> goff=7, but last cell goff+len = 0+6 = 6 != 7, so returns 0
    assert_eq!(0, e.append(7, b"FOO"));
}

/// C++ testClear: Tests that WrDiskCacheEntry::clear() discards all cached
/// data without writing to disk, resetting the entry size to zero.
#[test]
fn test_clear() {
    let mut adaptor = DirectDiskAdaptor::new();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let dw = ByteArrayDiskWriter::with_buffer(Rc::clone(&buf));
    adaptor.set_disk_writer(Box::new(dw));
    let adaptor_rc: Rc<RefCell<DirectDiskAdaptor>> = Rc::new(RefCell::new(adaptor));

    let mut e = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);
    e.cache_data(create_data_cell(0, b"foo", 0));
    e.clear();

    assert_eq!(0, e.get_size());
    assert_eq!("", String::from_utf8_lossy(&buf.borrow()).into_owned());
}