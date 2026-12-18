// Migrated from aria2 GZipDecodingStreamFilterTest.cc

use std::fs::File;
use std::io::Read;

use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::gzip_decoding_stream_filter::GZipDecodingStreamFilter;
use aria2_rs::message_digest::MessageDigest;
use aria2_rs::sink_stream_filter::SinkStreamFilter;
use aria2_rs::stream_filter::{MockSegment, StreamFilter};

#[test]
fn test_transform() {
    let mut writer = ByteArrayDiskWriter::new();
    let sink = Box::new(SinkStreamFilter::new());
    let mut filter = GZipDecodingStreamFilter::new(Some(sink));
    filter.init();
    // Use position-tracking mock so sequential writes land at correct offsets.
    let mut segment = MockSegment::with_position_tracking(0);

    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gzip_decode_test.gz");
    let mut input = File::open(path).expect("test fixture gzip_decode_test.gz not found");
    let mut buf = [0u8; 4096];

    loop {
        let n = input.read(&mut buf).expect("read error");
        if n == 0 {
            break;
        }
        filter
            .transform(&mut writer, &mut segment, &buf[..n])
            .expect("transform should succeed");
    }

    assert!(filter.finished(), "filter should be finished");

    let data = writer.get_string();
    let mut sha1 = MessageDigest::sha1();
    sha1.update(data.as_bytes());
    let hex = sha1.digest_hex();
    assert_eq!(hex, "8b577b33c0411b2be9d4fa74c7402d54a8d21f96");
}