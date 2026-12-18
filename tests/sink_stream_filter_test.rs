// Migrated from aria2 test/SinkStreamFilterTest.cc

use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::sink_stream_filter::SinkStreamFilter;
use aria2_rs::stream_filter::{MockSegment, StreamFilter};

/// C++ testTransform_with_length: Tests that SinkStreamFilter::transform()
/// writes at most segment_length - written_length bytes when the segment
/// has a known length (16 bytes). Sending 17 bytes should only write 16.
#[test]
fn test_transform_with_length() {
    let mut writer = ByteArrayDiskWriter::new();
    let mut filter = SinkStreamFilter::new();
    filter.init();
    let mut segment = MockSegment::new(16);

    // Send 17 bytes to a 16-byte segment; only 16 should be written.
    let msg = b"01234567890123456"; // 17 bytes
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 16, "should write at most segment length (16) bytes");
}

/// C++ testTransform_without_length: Tests that SinkStreamFilter::transform()
/// writes all incoming bytes when the segment length is 0 (unknown),
/// meaning no length restriction is applied.
#[test]
fn test_transform_without_length() {
    let mut writer = ByteArrayDiskWriter::new();
    let mut filter = SinkStreamFilter::new();
    filter.init();
    let mut segment = MockSegment::new(0); // length 0 = unlimited

    // Send 17 bytes to a 0-length (unlimited) segment; all 17 should be written.
    let msg = b"01234567890123456"; // 17 bytes
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 17, "should write all incoming bytes (17)");
}