// Migrated from aria2 test/WrDiskCacheTest.cc

use std::rc::Rc;
use std::cell::RefCell;

use aria2_rs::direct_disk_adaptor::DirectDiskAdaptor;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::wr_disk_cache::{WrDiskCache, WrDiskCacheEntry, create_data_cell};

/// C++ testAdd: Tests that WrDiskCache correctly accumulates data in
/// entries and flushes to disk when capacity is exceeded.
#[test]
fn test_add() {
    let mut adaptor = DirectDiskAdaptor::new();
    let buf = Rc::new(RefCell::new(Vec::new()));
    let dw = ByteArrayDiskWriter::with_buffer(Rc::clone(&buf));
    adaptor.set_disk_writer(Box::new(dw));
    let adaptor_rc: Rc<RefCell<DirectDiskAdaptor>> = Rc::new(RefCell::new(adaptor));

    let mut dc = WrDiskCache::new(20);
    assert_eq!(0, dc.get_size());

    let mut e1 = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);
    e1.cache_data(create_data_cell(0, b"who knows?", 0));
    let e1_rc = Rc::new(RefCell::new(e1));
    assert!(dc.add(Rc::clone(&e1_rc)));
    assert_eq!(10, dc.get_size());

    let mut e2 = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);
    e2.cache_data(create_data_cell(21, b"seconddata", 0));
    let e2_rc = Rc::new(RefCell::new(e2));
    assert!(dc.add(Rc::clone(&e2_rc)));
    assert_eq!(20, dc.get_size());

    let mut e3 = WrDiskCacheEntry::new(Rc::clone(&adaptor_rc) as Rc<RefCell<dyn DiskAdaptor>>);
    e3.cache_data(create_data_cell(10, b"hello", 0));
    let e3_rc = Rc::new(RefCell::new(e3));
    assert!(dc.add(Rc::clone(&e3_rc)));
    assert_eq!(15, dc.get_size());

    // e1 is flushed to the disk
    assert_eq!("who knows?", String::from_utf8_lossy(&buf.borrow()).into_owned());
    assert_eq!(0, e1_rc.borrow().get_size());

    // Add more data to e3 and update
    {
        let mut e3_mut = e3_rc.borrow_mut();
        e3_mut.cache_data(create_data_cell(15, b" world", 0));
    }
    assert!(dc.update(&e3_rc, 6));

    // e3 is flushed to the disk
    assert_eq!("who knows?hello world", String::from_utf8_lossy(&buf.borrow()).into_owned());
    assert_eq!(0, e3_rc.borrow().get_size());
    assert_eq!(10, dc.get_size());

    // Add more data to e2 and update
    {
        let mut e2_mut = e2_rc.borrow_mut();
        e2_mut.cache_data(create_data_cell(31, b"01234567890", 0));
    }
    assert!(dc.update(&e2_rc, 11));

    // e2 is flushed to the disk
    assert_eq!(
        "who knows?hello worldseconddata01234567890",
        String::from_utf8_lossy(&buf.borrow()).into_owned()
    );
    assert_eq!(0, e2_rc.borrow().get_size());
    assert_eq!(0, dc.get_size());
}