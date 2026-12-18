// Migrated from aria2 GZipDecoderTest.cc

use std::fs::File;
use std::io::Read;

use aria2_rs::gzip_decoder::GZipDecoder;
use aria2_rs::message_digest::MessageDigest;

#[test]
fn test_decode() {
    let mut decoder = GZipDecoder::new();
    decoder.init();

    // Read the gzip test fixture in 4 KiB chunks, mirroring the C++ test.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gzip_decode_test.gz");
    let mut input = File::open(path).expect("test fixture gzip_decode_test.gz not found");
    let mut decoded = Vec::new();
    let mut buf = [0u8; 4096];

    loop {
        let n = input.read(&mut buf).expect("read error");
        if n == 0 {
            break;
        }
        let r = decoder
            .decode(&buf[..n])
            .expect("decode should succeed");
        decoded.extend_from_slice(&r);
    }

    assert!(decoder.finished(), "decoder should be finished");
    decoder.release();

    // Verify SHA-1 of the decoded content.
    let mut sha1 = MessageDigest::sha1();
    sha1.update(&decoded);
    let hex = sha1.digest_hex();
    assert_eq!(hex, "8b577b33c0411b2be9d4fa74c7402d54a8d21f96");
}