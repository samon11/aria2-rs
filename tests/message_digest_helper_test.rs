// Integration tests for MessageDigestHelper (migrated from aria2 MessageDigestHelperTest.cc)

use aria2_rs::message_digest::MessageDigest;
use aria2_rs::message_digest_helper::digest_file_path;

/// Mirrors MessageDigestHelperTest::testDigestDiskWriter.
///
/// C++ opens the test fixture `A2_TEST_DIR "/4096chunk.txt"` through a
/// read-only `DefaultDiskWriter` (`openExistingFile`) and computes SHA-1
/// digests of two byte ranges:
///
///   digest(sha1, diskio, 0, 4_k) == "608cabc0f2fa18c260cafd974516865c772363d5"
///   digest(sha1, diskio, 5, 100) == "7a4a9ae537ebbbb826b1060e704490ad0f365ead"
///
/// The Rust library exposes the equivalent path-based helper
/// `message_digest_helper::digest_file_path`; the C++ fixture file is used so
/// the expected digests match the C++ suite exactly.
#[test]
fn test_digest_disk_writer() {
    let test_file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../aria2-src/test/4096chunk.txt"
    );

    // Digest the whole 4096-byte file.
    let mut sha1 = MessageDigest::sha1();
    let result = digest_file_path(&mut sha1, test_file, 0, 4096).unwrap();
    assert_eq!(
        hex::encode(&result),
        "608cabc0f2fa18c260cafd974516865c772363d5"
    );

    // Digest bytes [5, 105).
    let mut sha1 = MessageDigest::sha1();
    let result = digest_file_path(&mut sha1, test_file, 5, 100).unwrap();
    assert_eq!(
        hex::encode(&result),
        "7a4a9ae537ebbbb826b1060e704490ad0f365ead"
    );
}
