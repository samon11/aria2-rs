// Migrated from aria2 ChunkedDecodingStreamFilterTest.cc

use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::chunked_decoding_stream_filter::ChunkedDecodingStreamFilter;
use aria2_rs::sink_stream_filter::SinkStreamFilter;
use aria2_rs::stream_filter::{MockSegment, StreamFilter};

fn setup() -> (ByteArrayDiskWriter, ChunkedDecodingStreamFilter, MockSegment) {
    let writer = ByteArrayDiskWriter::new();
    let sink = Box::new(SinkStreamFilter::new());
    let mut filter = ChunkedDecodingStreamFilter::new(Some(sink));
    filter.init();
    let segment = MockSegment::new(0);
    (writer, filter, segment)
}

#[test]
fn test_transform() {
    let (mut writer, mut filter, mut segment) = setup();

    // First chunk: "a\r\n1234567890\r\n"
    let msg = b"a\r\n1234567890\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 10);
    assert_eq!(writer.get_string(), "1234567890");
    assert_eq!(filter.get_bytes_processed(), 15);

    writer.set_string("");

    // Feed extension; see it is ignored.
    let msg = b"3;extensionIgnored\r\n123\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 3);
    assert_eq!(writer.get_string(), "123");
    assert_eq!(filter.get_bytes_processed(), 25);

    writer.set_string("");

    // Feed 2 extensions; see it is ignored.
    let msg = b"3;extension1;extension2;\r\n123\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 3);
    assert_eq!(writer.get_string(), "123");

    writer.set_string("");

    // Not all chunk size is available
    let msg = b"1";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);

    writer.set_string("");

    // State carries over: chunkSize_ was 1, now we get "0\r\n..." making it 16
    let msg = b"0\r\n1234567890123456\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 16);
    assert_eq!(writer.get_string(), "1234567890123456");

    writer.set_string("");

    // Not all chunk data is available
    let msg = b"10\r\n1234567890";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 10);
    assert_eq!(writer.get_string(), "1234567890");

    writer.set_string("");

    // Continue the previous chunk (6 bytes remaining)
    let msg = b"123456\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 6);
    assert_eq!(writer.get_string(), "123456");

    writer.set_string("");

    // no trailing CR LF.
    let msg = b"10\r\n1234567890123456";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 16);
    assert_eq!(writer.get_string(), "1234567890123456");

    writer.set_string("");

    // feed only CR
    let msg = b"\r";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);

    // feed next LF
    let msg = b"\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);
    assert_eq!(writer.get_string(), "");

    // feed 0 CR LF.
    let msg = b"0\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);

    // feed trailer
    let msg = b"trailer\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);

    // feed final CRLF
    let msg = b"\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);

    // input is over
    assert!(filter.finished());
}

#[test]
fn test_transform_without_trailer() {
    let (mut writer, mut filter, mut segment) = setup();
    let msg = b"0\r\n\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);
    assert!(filter.finished());
}

#[test]
fn test_transform_with_2_trailers() {
    let (mut writer, mut filter, mut segment) = setup();
    let msg = b"0\r\nt1\r\nt2\r\n\r\n";
    let r = filter
        .transform(&mut writer, &mut segment, msg)
        .expect("transform should succeed");
    assert_eq!(r, 0);
    assert!(filter.finished());
}

#[test]
fn test_transform_large_chunk_size() {
    let (mut writer, mut filter, mut segment) = setup();
    // chunkSize should be under 2^63-1
    let msg = b"7fffffffffffffff\r\n";
    let result = filter.transform(&mut writer, &mut segment, msg);
    assert!(result.is_ok(), "large chunk size should not error");
}

#[test]
fn test_transform_too_large_chunk_size() {
    let (mut writer, mut filter, mut segment) = setup();
    // chunkSize 2^64 causes error
    let msg = b"ffffffffffffffff\r\n";
    let result = filter.transform(&mut writer, &mut segment, msg);
    assert!(result.is_err(), "too large chunk size should error");
}

#[test]
fn test_transform_chunk_size_mismatch() {
    let (mut writer, mut filter, mut segment) = setup();
    let msg = b"3\r\n1234\r\n";
    let result = filter.transform(&mut writer, &mut segment, msg);
    assert!(result.is_err(), "chunk size mismatch should error");
}

#[test]
fn test_get_name() {
    let (_, filter, _) = setup();
    assert_eq!(filter.get_name(), "ChunkedDecodingStreamFilter");
}