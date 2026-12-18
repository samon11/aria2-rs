// Migrated from aria2 test/PieceTest.cc
//
// One #[test] fn per registered CPPUNIT_TEST method (6 total).

use aria2_rs::piece::Piece;
use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::direct_disk_adaptor::DirectDiskAdaptor;
use aria2_rs::disk_adaptor::DiskAdaptor;
use aria2_rs::wr_disk_cache::WrDiskCache;
use std::cell::RefCell;
use std::rc::Rc;

/// Mirrors PieceTest::setUp: a DirectDiskAdaptor backed by a
/// ByteArrayDiskWriter sharing an inspectable buffer.
fn setup_adaptor(buffer: &Rc<RefCell<Vec<u8>>>) -> Rc<RefCell<dyn DiskAdaptor>> {
    let writer = ByteArrayDiskWriter::with_buffer(Rc::clone(buffer));
    let mut adaptor = DirectDiskAdaptor::new();
    adaptor.set_disk_writer(Box::new(writer));
    Rc::new(RefCell::new(adaptor))
}

/// Mirrors PieceTest::testCompleteBlock.
///
/// C++ creates `Piece p(0, 32_k * 10, 32_k)`, calls `p.completeBlock(5)`
/// and asserts `p.hasBlock(5)`.
#[test]
fn test_complete_block() {
    let block_length = 32 * 1024; // 32_k
    let mut piece = Piece::with_block_length(0, (block_length * 10) as i64, block_length as i32);

    piece.complete_block(5);

    assert!(piece.has_block(5));
}

/// Mirrors PieceTest::testGetCompletedLength.
///
/// C++ creates `Piece p(0, 16_k * 10 + 100, 16_k)`, completes blocks 1, 2, 9
/// and 10 (the last one only 100 bytes) and asserts
/// `getCompletedLength() == 16_k * 3 + 100`.
#[test]
fn test_get_completed_length() {
    let block_length = 16 * 1024; // 16_k
    let mut piece =
        Piece::with_block_length(0, (block_length * 10 + 100) as i64, block_length as i32);

    piece.complete_block(1);
    piece.complete_block(2);
    piece.complete_block(9);
    piece.complete_block(10); // This one is only 100 bytes

    assert_eq!(piece.get_completed_length(), (block_length * 3 + 100) as i64);
}

/// C++ `testFlushWrCache`.
///
/// A Piece with a write-through disk cache: writing "foo" at offset 0 and
/// " bar" at offset 3, then `flushWrCache`, results in the underlying writer
/// holding "foo bar". A subsequent update leaves 3 bytes in the cache;
/// `clearWrCache` empties it, and `releaseWrCache` clears the piece's cache
/// entry.
#[test]
fn test_flush_wr_cache() {
    let buffer = Rc::new(RefCell::new(Vec::new()));
    let adaptor = setup_adaptor(&buffer);

    let mut piece = Piece::new(0, 1024);
    let mut dc = WrDiskCache::new(64);
    piece.init_wr_cache(&mut dc, Rc::clone(&adaptor));
    piece.update_wr_cache(&mut dc, b"foo", 0, 3, 0);
    piece.update_wr_cache(&mut dc, b" bar", 0, 4, 3);
    piece.flush_wr_cache(&mut dc);

    assert_eq!(String::from_utf8_lossy(&buffer.borrow()), "foo bar");

    piece.update_wr_cache(&mut dc, b"foo", 0, 3, 0);
    assert_eq!(dc.get_size(), 3);
    piece.clear_wr_cache(&mut dc);
    assert_eq!(dc.get_size(), 0);
    piece.release_wr_cache(&mut dc);
    assert!(piece.get_wr_disk_cache_entry().is_none());
}

/// C++ `testAppendWrCache`.
///
/// After writing "foo" (3 bytes) into the write cache at a 6-byte capacity
/// offset, `appendWrCache` appends "barbaz" and returns the appended length (3,
/// limited by remaining capacity). Flushing the cache yields "foobar" in the
/// writer.
#[test]
fn test_append_wr_cache() {
    let buffer = Rc::new(RefCell::new(Vec::new()));
    let adaptor = setup_adaptor(&buffer);

    let mut piece = Piece::new(0, 1024);
    let mut dc = WrDiskCache::new(1024);
    piece.init_wr_cache(&mut dc, Rc::clone(&adaptor));
    let capacity = 6usize;
    // C++ allocates a 6-byte buffer holding "foo" (zero-padded).
    let data = b"foo\0\0\0";
    piece.update_wr_cache_with_capacity(&mut dc, data, 0, 3, capacity, 0);
    let alen = piece.append_wr_cache(&mut dc, 3, b"barbaz");
    assert_eq!(alen, 3);
    piece.flush_wr_cache(&mut dc);
    assert_eq!(String::from_utf8_lossy(&buffer.borrow()), "foobar");
}

/// C++ `testGetDigestWithWrCache`.
///
/// For a 26-byte piece with SHA-1 pre-filled as "abcde...ijklmnopq...uvwx.z",
/// patching the write cache with "fgh" at 5, "rst" at 17 and "y" at 24, then
/// computing `getDigestWithWrCache` over the full length yields the SHA-1 hex
/// digest "32d10c7b8cf96570ca04ce37f2a19d84240d3a89".
#[test]
fn test_get_digest_with_wr_cache() {
    let buffer = Rc::new(RefCell::new(Vec::new()));
    let adaptor = setup_adaptor(&buffer);
    //                  012345678901234567890123456
    buffer.borrow_mut().extend_from_slice(b"abcde...ijklmnopq...uvwx.z");

    let mut piece = Piece::new(0, 26);
    piece.set_hash_type("sha-1");
    let mut dc = WrDiskCache::new(64);
    piece.init_wr_cache(&mut dc, Rc::clone(&adaptor));
    piece.update_wr_cache(&mut dc, b"fgh", 0, 3, 5);
    piece.update_wr_cache(&mut dc, b"rst", 0, 3, 17);
    piece.update_wr_cache(&mut dc, b"y", 0, 1, 24);

    let digest = piece.get_digest_with_wr_cache(26, &adaptor);
    assert_eq!(
        hex::encode(digest),
        "32d10c7b8cf96570ca04ce37f2a19d84240d3a89"
    );
}

/// Mirrors PieceTest::testUpdateHash.
///
/// C++ creates `Piece p(0, 16, 2_m)` with hash type "sha-1", feeds it
/// "SPAM!" at offset 0 and "SPAM!SPAM!!" at offset 5, asserts the hash is
/// not calculated after the first update but is after the second, and that
/// the digest hex is "d9189aff79e075a2e60271b9556a710dc1bc7de7".
#[test]
fn test_update_hash() {
    let mut piece = Piece::with_block_length(0, 16, (2 * 1024 * 1024) as i32); // 2_m
    piece.set_hash_type("sha-1");

    let spam = b"SPAM!";
    assert!(piece.update_hash(0, spam));
    assert!(!piece.is_hash_calculated());

    let spam_spam = b"SPAM!SPAM!!";
    assert!(piece.update_hash(spam.len() as i64, spam_spam));
    assert!(piece.is_hash_calculated());

    assert_eq!(
        hex::encode(piece.get_digest()),
        "d9189aff79e075a2e60271b9556a710dc1bc7de7"
    );
}
