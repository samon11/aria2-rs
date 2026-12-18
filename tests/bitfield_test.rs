// Migrated from aria2 test/bitfieldTest.cc
//
// One #[test] fn per registered CPPUNIT_TEST method (4 total):
// testTest, testCountBit32, testCountSetBit, testLastByteMask.

use aria2_rs::bitfield::bitfield;

#[test]
fn test_test() {
    // C++ bitfieldTest::testTest: bitfield::test on {0xaa}
    let bitfield_data = [0xaa]; // 10101010
    assert!(bitfield::test(&bitfield_data, 8, 0)); // Bit 0 is set
    assert!(!bitfield::test(&bitfield_data, 8, 1)); // Bit 1 is not set
}

#[test]
fn test_count_bit32() {
    // C++ bitfieldTest::testCountBit32
    assert_eq!(bitfield::count_bit32(u32::MAX), 32);
    assert_eq!(bitfield::count_bit32(255), 8);
}

#[test]
fn test_count_set_bit() {
    // C++ bitfieldTest::testCountSetBit
    let bitfield_data = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xf9];

    // (nbits+7)/8 == 0 && nbits%32 == 0
    assert_eq!(bitfield::count_set_bit(&bitfield_data, 64), 62);
    assert_eq!(bitfield::count_set_bit_slow(|i| bitfield_data[i], 64), 62);
    // (nbits+7)/8 != 0 && nbits%32 != 0 && len%4 == 0
    assert_eq!(bitfield::count_set_bit(&bitfield_data, 56), 56);
    assert_eq!(bitfield::count_set_bit_slow(|i| bitfield_data[i], 56), 56);
    // (nbits+7)/8 != 0 && nbits%32 != 0 && len%4 != 0
    assert_eq!(bitfield::count_set_bit(&bitfield_data, 40), 40);
    assert_eq!(bitfield::count_set_bit_slow(|i| bitfield_data[i], 40), 40);
    // (nbits+7)/8 == 0 && nbits%32 != 0
    assert_eq!(bitfield::count_set_bit(&bitfield_data, 63), 61);
    assert_eq!(bitfield::count_set_bit_slow(|i| bitfield_data[i], 63), 61);
    // nbits == 0
    assert_eq!(bitfield::count_set_bit(&bitfield_data, 0), 0);
    assert_eq!(bitfield::count_set_bit_slow(|_| 0, 0), 0);
}

#[test]
fn test_last_byte_mask() {
    // C++ bitfieldTest::testLastByteMask
    assert_eq!(bitfield::last_byte_mask(0), 0);
    assert_eq!(bitfield::last_byte_mask(9), 128);
    assert_eq!(bitfield::last_byte_mask(12), 240);
    assert_eq!(bitfield::last_byte_mask(16), 255);
}