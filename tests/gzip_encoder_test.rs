// Migrated from aria2 GZipEncoderTest.cc

use aria2_rs::gzip_decoder::GZipDecoder;
use aria2_rs::gzip_encoder::GZipEncoder;

#[test]
fn test_encode() {
    let mut encoder = GZipEncoder::new();
    encoder.init();

    let inputs: Vec<&str> = vec!["Hello World", "9223372036854775807", "Fox"];

    encoder.write_str(inputs[0]).expect("write should succeed");
    encoder.write_i64(9223372036854775807i64).expect("write_i64 should succeed");
    encoder.write_str(inputs[2]).expect("write should succeed");

    let gzipped_data = encoder.str().expect("str should succeed");

    let mut decoder = GZipDecoder::new();
    decoder.init();
    let gunzipped_data = decoder
        .decode(&gzipped_data)
        .expect("decode should succeed");
    assert!(decoder.finished(), "decoder should be finished");

    let expected: String = inputs.concat();
    assert_eq!(
        expected,
        String::from_utf8_lossy(&gunzipped_data),
        "round-trip should match"
    );
}