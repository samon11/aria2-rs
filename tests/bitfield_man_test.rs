// Migrated from aria2 test/BitfieldManTest.cc
//
// One #[test] fn per registered CPPUNIT_TEST method (28 total).

use aria2_rs::bitfield_man::BitfieldMan;

#[test]
fn test_get_block_size() {
    let bt1 = BitfieldMan::new(1024, 10240);
    assert_eq!(bt1.get_block_length_at(9), 1024);

    let bt2 = BitfieldMan::new(1024, 10241);
    assert_eq!(bt2.get_block_length_at(9), 1024);
    assert_eq!(bt2.get_block_length_at(10), 1);
    assert_eq!(bt2.get_block_length_at(11), 0); // Out of bounds
}

#[test]
fn test_get_first_missing_unused_index() {
    let mut bt = BitfieldMan::new(1024, 10240);

    // First missing unused should be 0
    assert_eq!(bt.get_first_missing_unused_index(), Some(0));

    // Set use bit for 0
    bt.set_use_bit(0);
    assert_eq!(bt.get_first_missing_unused_index(), Some(1));

    // Set actual bit for 1
    bt.set_bit(1);
    assert_eq!(bt.get_first_missing_unused_index(), Some(2));
}

#[test]
fn test_get_first_missing_index() {
    let mut bt = BitfieldMan::new(1024, 10240);

    // First missing should be 0
    assert_eq!(bt.get_first_missing_index(), Some(0));

    // Set bit for 0
    bt.set_bit(0);
    assert_eq!(bt.get_first_missing_index(), Some(1));

    // Set use bit for 1 (should still be considered missing)
    bt.set_use_bit(1);
    assert_eq!(bt.get_first_missing_index(), Some(1));

    // Set actual bit for 1
    bt.set_bit(1);
    assert_eq!(bt.get_first_missing_index(), Some(2));
}

#[test]
fn test_filter() {
    let mut bt = BitfieldMan::new(2, 32);

    // Test filter with range offset=4, length=12
    bt.add_filter(4, 12);
    bt.enable_filter();

    // Should get indices 2, 3, 4, 5, 6, 7 (6 indices total)
    let result = bt.get_first_n_missing_unused_index(32);
    assert_eq!(result.len(), 6);
    assert_eq!(result, vec![2, 3, 4, 5, 6, 7]);

    // Test filtered total length
    assert_eq!(bt.get_filtered_total_length(), 12);

    // Clear and test with offset=5, length=2
    bt.clear_all_bit();
    bt.clear_all_use_bit();
    bt.clear_filter();

    bt.add_filter(5, 2);
    bt.enable_filter();

    let result = bt.get_first_n_missing_unused_index(32);
    assert_eq!(result.len(), 2);
    assert_eq!(result, vec![2, 3]);

    // Set bits 2 and 3
    bt.set_bit(2);
    bt.set_bit(3);

    // Filtered total length should now be 4
    assert_eq!(bt.get_filtered_total_length(), 4);
    assert!(bt.is_filtered_all_bit_set());
}

#[test]
fn test_set_bit_range() {
    let mut bt = BitfieldMan::new(1024, 10240);

    // Test setting bit range
    bt.set_bit_range(0, 4);

    for i in 0..=4 {
        assert!(bt.is_bit_set(i));
    }

    for i in 5..10 {
        assert!(!bt.is_bit_set(i));
    }

    // Test completed length after setting range
    assert_eq!(bt.get_completed_length(), 5120); // 5 * 1024

    // Test unsetting bit range
    bt.unset_bit_range(2, 3);

    assert!(bt.is_bit_set(0));
    assert!(bt.is_bit_set(1));
    assert!(!bt.is_bit_set(2));
    assert!(!bt.is_bit_set(3));
    assert!(bt.is_bit_set(4));
}

#[test]
fn test_get_offset_completed_length() {
    let bt = BitfieldMan::new(1024, 20480);

    // Test offset completed length with no bits set
    assert_eq!(bt.get_offset_completed_length(0, 1024), 0);
    assert_eq!(bt.get_offset_completed_length(0, 0), 0);

    // Create a new bitfield manager with some bits set
    let mut bt_with_bits = BitfieldMan::new(1024, 20480);
    bt_with_bits.set_bit(2);
    bt_with_bits.set_bit(3);
    bt_with_bits.set_bit(4);

    // Test offset completed length
    assert_eq!(bt_with_bits.get_offset_completed_length(2048, 3072), 3072);
    assert_eq!(bt_with_bits.get_offset_completed_length(2047, 3072), 3071);
    assert_eq!(bt_with_bits.get_offset_completed_length(2049, 3072), 3071);
}

#[test]
fn test_get_missing_unused_length() {
    let block_length = 1024;
    let total_length = 10240 + 10;

    let mut bf = BitfieldMan::new(block_length, total_length);

    // From index 0 and all blocks are unused and not acquired
    assert_eq!(bf.get_missing_unused_length(0), total_length);

    // From index 10 and all blocks are unused and not acquired
    assert_eq!(bf.get_missing_unused_length(10), 10);

    // From index 11
    assert_eq!(bf.get_missing_unused_length(11), 0);

    // From index 12
    assert_eq!(bf.get_missing_unused_length(12), 0);

    // From index 0 and 5th block is used
    bf.set_use_bit(5);
    assert_eq!(bf.get_missing_unused_length(0), 5 * block_length);

    // From index 0 and 4th block is acquired
    bf.set_bit(4);
    assert_eq!(bf.get_missing_unused_length(0), 4 * block_length);

    // From index 1
    assert_eq!(bf.get_missing_unused_length(1), 3 * block_length);
}

#[test]
fn test_is_all_bit_set() {
    let mut bt = BitfieldMan::new(1024, 10240);

    // Test set all bit
    bt.set_all_bit();
    assert!(bt.is_all_bit_set());
    assert_eq!(bt.count_missing_block(), 0);

    // Test clear all bit
    bt.clear_all_bit();
    assert!(!bt.is_all_bit_set());
    assert_eq!(bt.count_missing_block(), 10);

    // Test use bits
    bt.set_all_use_bit();
    for i in 0..bt.count_block() {
        assert!(bt.is_use_bit_set(i));
    }

    bt.clear_all_use_bit();
    for i in 0..bt.count_block() {
        assert!(!bt.is_use_bit_set(i));
    }
}

// ---------------------------------------------------------------------------
// The tests below are direct migrations of the remaining test methods from
// aria2-src/test/BitfieldManTest.cc
// ---------------------------------------------------------------------------

const ONE_K: usize = 1024;
const ONE_M: usize = 1024 * 1024;
const ONE_G: i64 = 1024 * 1024 * 1024;

fn bitfield_test(bitfield: &[u8], nbits: usize, index: usize) -> bool {
    let byte = index / 8;
    let bit = 7 - (index % 8);
    byte < bitfield.len() && (bitfield[byte] & (1 << bit)) != 0
}

fn count_set_bits(bitfield: &[u8], nbits: usize) -> usize {
    (0..nbits).filter(|&i| bitfield_test(bitfield, nbits, i)).count()
}

fn flip_bit(bitfield: &mut [u8], nbits: usize, index: usize) {
    let byte = index / 8;
    let bit = 7 - (index % 8);
    if byte < bitfield.len() {
        bitfield[byte] ^= 1 << bit;
    }
    let _ = nbits;
}

#[test]
fn test_is_filter_bit_set() {
    let mut btman = BitfieldMan::new(2, 32);
    assert!(!btman.is_filter_bit_set(0));
    btman.add_filter(0, 2);
    assert!(btman.is_filter_bit_set(0));
    assert!(!btman.is_filter_bit_set(1));
    btman.add_filter(2, 4);
    assert!(btman.is_filter_bit_set(1));
}

#[test]
fn test_add_filter_zero_length() {
    let mut bits = BitfieldMan::new(ONE_K as i64, ONE_M as i64);
    bits.add_filter(ONE_K, 0);
    bits.enable_filter();
    assert_eq!(bits.count_missing_block(), 0);
    assert!(bits.is_filtered_all_bit_set());
}

#[test]
fn test_add_not_filter() {
    let mut btman = BitfieldMan::new(2, 32);

    btman.add_not_filter(3, 6);
    let filter = btman.get_filter_bitfield();
    assert!(bitfield_test(filter, 16, 0));
    for i in 1..5 {
        assert!(!bitfield_test(filter, 16, i));
    }
    for i in 5..16 {
        assert!(bitfield_test(filter, 16, i));
    }
}

#[test]
fn test_add_not_filter_zero_length() {
    let mut btman = BitfieldMan::new(2, 6);
    btman.add_not_filter(2, 0);
    let filter = btman.get_filter_bitfield();
    assert!(!bitfield_test(filter, 3, 0));
    assert!(!bitfield_test(filter, 3, 1));
    assert!(!bitfield_test(filter, 3, 2));
}

#[test]
fn test_add_not_filter_overflow() {
    let mut btman = BitfieldMan::new(2, 6);
    btman.add_not_filter(6, 100);
    let filter = btman.get_filter_bitfield();
    assert!(bitfield_test(filter, 3, 0));
    assert!(bitfield_test(filter, 3, 1));
    assert!(bitfield_test(filter, 3, 2));
}

#[test]
fn test_get_sparse_missing_unused_index() {
    let mut bitfield = BitfieldMan::new(ONE_M as i64, (10 * ONE_M) as i64);
    let ignore_bitfield = [0u8; 2];
    let min_split_size = ONE_M;

    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(0)
    );
    bitfield.set_use_bit(0);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(5)
    );
    bitfield.set_use_bit(5);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(3)
    );
    bitfield.set_use_bit(3);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(8)
    );
    bitfield.set_use_bit(8);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(2)
    );
    bitfield.set_use_bit(2);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(1)
    );
    bitfield.set_use_bit(1);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(4)
    );
    bitfield.set_use_bit(4);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(7)
    );
    bitfield.set_use_bit(7);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(6)
    );
    bitfield.set_use_bit(6);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(9)
    );
    bitfield.set_use_bit(9);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        None
    );
}

#[test]
fn test_get_sparse_missing_unused_index_set_bit() {
    let mut bitfield = BitfieldMan::new(ONE_M as i64, (10 * ONE_M) as i64);
    let ignore_bitfield = [0u8; 2];
    let min_split_size = ONE_M;

    for expected in 0..10 {
        assert_eq!(
            bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
            Some(expected)
        );
        bitfield.set_bit(expected);
    }
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        None
    );
}

#[test]
fn test_get_sparse_missing_unused_index_with_min_split_size() {
    let mut bitfield = BitfieldMan::new(ONE_M as i64, (10 * ONE_M) as i64);
    let ignore_bitfield = [0u8; 2];
    let min_split_size = 2 * ONE_M;

    bitfield.set_use_bit(1);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(6)
    );
    bitfield.set_bit(6);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(7)
    );
    bitfield.set_use_bit(7);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(4)
    );
    bitfield.set_bit(4);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(0)
    );
    bitfield.set_bit(0);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(5)
    );
    bitfield.set_bit(5);
    assert_eq!(
        bitfield.get_sparse_missing_unused_index(min_split_size, &ignore_bitfield),
        None
    );
}

#[test]
fn test_is_bit_set_offset_range() {
    let total_length: i64 = 4 * ONE_G;
    let piece_length: i32 = ONE_M as i32;
    let mut bitfield = BitfieldMan::new(piece_length as i64, total_length);
    bitfield.set_all_bit();

    assert!(!bitfield.is_bit_set_offset_range(0, 0));
    assert!(!bitfield.is_bit_set_offset_range(total_length, 100));
    assert!(!bitfield.is_bit_set_offset_range(total_length + 1, 100));

    assert!(bitfield.is_bit_set_offset_range(0, total_length));
    assert!(bitfield.is_bit_set_offset_range(0, total_length + 1));

    bitfield.clear_all_bit();

    bitfield.set_bit(100);
    bitfield.set_bit(101);

    assert!(bitfield.is_bit_set_offset_range(
        piece_length as i64 * 100,
        piece_length as i64 * 2
    ));
    assert!(!bitfield.is_bit_set_offset_range(
        piece_length as i64 * 100 - 10,
        piece_length as i64 * 2
    ));
    assert!(!bitfield.is_bit_set_offset_range(
        piece_length as i64 * 100,
        piece_length as i64 * 2 + 1
    ));

    bitfield.clear_all_bit();

    bitfield.set_bit(100);
    bitfield.set_bit(102);

    assert!(!bitfield.is_bit_set_offset_range(
        piece_length as i64 * 100,
        piece_length as i64 * 3
    ));
}

#[test]
fn test_get_offset_completed_length_large_file() {
    // Test for overflow on 32-bit systems.

    // Total 4TiB, 4MiB block
    let mut bt = BitfieldMan::new(1i64 << 22, 1i64 << 40);
    bt.set_bit(1 << 11);
    bt.set_bit((1 << 11) + 1);
    bt.set_bit((1 << 11) + 2);

    let block_length = bt.get_block_length();

    // The last piece is missing:
    assert_eq!(
        bt.get_offset_completed_length(1i64 << 33, 1 << 24),
        block_length * 3
    );

    // The first piece is missing:
    assert_eq!(
        bt.get_offset_completed_length((1i64 << 33) - block_length, 1 << 24),
        block_length * 3
    );
}

#[test]
fn test_get_all_missing_indexes_noarg() {
    let block_length = 16 * ONE_K;
    let total_length: i64 = ONE_M as i64;
    let nbits = ((total_length + block_length as i64 - 1) / block_length as i64) as usize;
    let mut bf = BitfieldMan::new(block_length as i64, total_length);

    let misbitfield = bf.get_all_missing_indexes(None);
    assert_eq!(count_set_bits(&misbitfield, nbits), 64);

    for i in 0..63 {
        bf.set_bit(i);
    }
    let misbitfield = bf.get_all_missing_indexes(None);
    assert_eq!(count_set_bits(&misbitfield, nbits), 1);
    assert!(bitfield_test(&misbitfield, nbits, 63));
}

#[test]
fn test_get_all_missing_indexes_check_last_byte() {
    // See garbage bits of last byte are 0
    let block_length = 16 * ONE_K;
    let total_length: i64 = (block_length * 2) as i64;
    let nbits = ((total_length + block_length as i64 - 1) / block_length as i64) as usize;
    let mut bf = BitfieldMan::new(block_length as i64, total_length);

    let misbitfield = bf.get_all_missing_indexes(None);
    assert_eq!(count_set_bits(&misbitfield, nbits), 2);
    assert!(bitfield_test(&misbitfield, nbits, 0));
    assert!(bitfield_test(&misbitfield, nbits, 1));
}

#[test]
fn test_get_all_missing_indexes() {
    let block_length = 16 * ONE_K;
    let total_length: i64 = ONE_M as i64;
    let nbits = ((total_length + block_length as i64 - 1) / block_length as i64) as usize;
    let mut bf = BitfieldMan::new(block_length as i64, total_length);
    let mut peer_bf = BitfieldMan::new(block_length as i64, total_length);
    peer_bf.set_all_bit();

    let misbitfield = bf.get_all_missing_indexes(Some(&peer_bf));
    assert_eq!(count_set_bits(&misbitfield, nbits), 64);
    for i in 0..62 {
        bf.set_bit(i);
    }
    peer_bf.unset_bit(62);

    let misbitfield = bf.get_all_missing_indexes(Some(&peer_bf));
    assert_eq!(count_set_bits(&misbitfield, nbits), 1);
    assert!(bitfield_test(&misbitfield, nbits, 63));
}

#[test]
fn test_get_all_missing_unused_indexes() {
    let block_length = 16 * ONE_K;
    let total_length: i64 = ONE_M as i64;
    let nbits = ((total_length + block_length as i64 - 1) / block_length as i64) as usize;
    let mut bf = BitfieldMan::new(block_length as i64, total_length);
    let mut peer_bf = BitfieldMan::new(block_length as i64, total_length);
    peer_bf.set_all_bit();

    let misbitfield = bf.get_all_missing_unused_indexes(Some(&peer_bf));
    assert_eq!(count_set_bits(&misbitfield, nbits), 64);

    for i in 0..61 {
        bf.set_bit(i);
    }
    bf.set_use_bit(61);
    peer_bf.unset_bit(62);
    let misbitfield = bf.get_all_missing_unused_indexes(Some(&peer_bf));
    assert_eq!(count_set_bits(&misbitfield, nbits), 1);
    assert!(bitfield_test(&misbitfield, nbits, 63));
}

#[test]
fn test_count_filtered_block() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (256 * ONE_K) as i64);
    assert_eq!(bt.count_block(), 256);
    assert_eq!(bt.count_filtered_block(), 0);
    bt.add_filter(ONE_K, 256 * ONE_K);
    bt.enable_filter();
    assert_eq!(bt.count_block(), 256);
    assert_eq!(bt.count_filtered_block(), 255);
    bt.disable_filter();
    assert_eq!(bt.count_block(), 256);
    assert_eq!(bt.count_filtered_block(), 0);
}

#[test]
fn test_count_missing_block() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (10 * ONE_K) as i64);
    assert_eq!(bt.count_missing_block(), 10);
    bt.set_bit(1);
    assert_eq!(bt.count_missing_block(), 9);
    bt.set_all_bit();
    assert_eq!(bt.count_missing_block(), 0);
}

#[test]
fn test_zero_length_filter() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (10 * ONE_K) as i64);
    bt.enable_filter();
    assert_eq!(bt.count_missing_block(), 0);
}

#[test]
fn test_get_first_n_missing_unused_index() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (10 * ONE_K) as i64);
    bt.set_use_bit(1);
    bt.set_bit(5);

    let out = bt.get_first_n_missing_unused_index(256);
    assert_eq!(out.len(), 8);
    let ans = [0usize, 2, 3, 4, 6, 7, 8, 9];
    for i in 0..out.len() {
        assert_eq!(out[i], ans[i]);
    }

    let out = bt.get_first_n_missing_unused_index(3);
    assert_eq!(out.len(), 3);
    for i in 0..out.len() {
        assert_eq!(out[i], ans[i]);
    }

    assert_eq!(bt.get_first_n_missing_unused_index(0).len(), 0);
    bt.set_all_bit();
    assert_eq!(bt.get_first_n_missing_unused_index(10).len(), 0);
    bt.clear_all_bit();

    bt.add_filter(9 * ONE_K, ONE_K);
    bt.enable_filter();
    let out = bt.get_first_n_missing_unused_index(256);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0], 9);
}

#[test]
fn test_get_inorder_missing_unused_index() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (20 * ONE_K) as i64);
    let mut ignore_bitfield = [0u8; 3];
    let mut min_split_size = ONE_K;

    // 00000|00000|00000|00000
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(0)
    );
    bt.set_use_bit(0);
    // 10000|00000|00000|00000
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(1)
    );
    min_split_size = 2 * ONE_K;
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(2)
    );
    bt.unset_use_bit(0);
    bt.set_bit(0);
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(1)
    );
    bt.set_all_bit();
    bt.unset_bit(10);
    // 11111|11111|01111|11111
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(10)
    );
    bt.set_use_bit(10);
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        None
    );
    bt.unset_use_bit(10);
    bt.set_all_bit();
    // 11111|11111|11111|11111
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        None
    );
    bt.clear_all_bit();
    // 00000|00000|00000|00000
    for i in 0..2 {
        flip_bit(&mut ignore_bitfield, 3, i);
    }
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(2)
    );
    bt.add_filter(3 * ONE_K, 3 * ONE_K);
    bt.enable_filter();
    assert_eq!(
        bt.get_inorder_missing_unused_index(min_split_size, &ignore_bitfield),
        Some(3)
    );
}

#[test]
fn test_get_geom_missing_unused_index() {
    let mut bt = BitfieldMan::new(ONE_K as i64, (20 * ONE_K) as i64);
    let ignore_bitfield = [0u8; 3];
    let min_split_size = ONE_K;

    // 00000|00000|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(0)
    );
    bt.set_use_bit(0);
    // 10000|00000|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(1)
    );
    bt.set_use_bit(1);
    // 11000|00000|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(2)
    );
    bt.set_use_bit(2);
    // 11100|00000|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(4)
    );
    bt.set_use_bit(4);
    // 11110|00000|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(8)
    );
    bt.set_use_bit(8);
    // 11110|00010|00000|00000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(16)
    );
    bt.set_use_bit(16);
    // 11110|00010|00000|01000
    assert_eq!(
        bt.get_geom_missing_unused_index(min_split_size, &ignore_bitfield, 2, 0),
        Some(12)
    );
    bt.set_use_bit(12);
}