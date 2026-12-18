// Integration tests for MessageDigest (migrated from aria2 MessageDigestTest.cc)

use aria2_rs::message_digest::MessageDigest;

#[test]
fn test_digest() {
    let mut md5 = MessageDigest::create("md5").unwrap();
    md5.update(b"aria2");
    assert_eq!(md5.digest_hex(), "2c90cadbef42945f0dcff2b959977ff8");
    md5.reset();
    md5.update(b"abc");
    assert_eq!(md5.digest_hex(), "900150983cd24fb0d6963f7d28e17f72");

    let mut sha1 = MessageDigest::sha1();
    sha1.update(b"aria2");
    assert_eq!(sha1.digest_hex(), "f36003f22b462ffa184390533c500d8989e9f681");
    sha1.reset();
    sha1.update(b"abc");
    assert_eq!(sha1.digest_hex(), "a9993e364706816aba3e25717850c26c9cd0d89d");

    let mut adler32 = MessageDigest::create("adler32").unwrap();
    adler32.update(b"aria2");
    assert_eq!(adler32.digest_hex(), "05e101d0");
    adler32.reset();
    adler32.update(b"abc");
    assert_eq!(adler32.digest_hex(), "024d0127");
}

#[test]
fn test_supports() {
    assert!(MessageDigest::supports("md5"));
    assert!(MessageDigest::supports("sha-1"));
    // Fails because sha1 is not valid name
    assert!(!MessageDigest::supports("sha1"));
}

#[test]
fn test_get_digest_length() {
    assert_eq!(MessageDigest::get_digest_length("md5"), 16);
    assert_eq!(MessageDigest::get_digest_length("sha-1"), 20);
    let sha1 = MessageDigest::sha1();
    assert_eq!(sha1.digest_length(), 20);
}

#[test]
fn test_is_stronger() {
    assert!(MessageDigest::is_stronger("sha-1", "md5"));
    assert!(!MessageDigest::is_stronger("md5", "sha-1"));
    assert!(!MessageDigest::is_stronger("unknown", "sha-1"));
    assert!(MessageDigest::is_stronger("sha-1", "unknown"));
}

#[test]
fn test_is_valid_hash() {
    assert!(MessageDigest::is_valid_hash(
        "sha-1",
        "f36003f22b462ffa184390533c500d8989e9f681"
    ));
    assert!(!MessageDigest::is_valid_hash(
        "sha-1",
        "f36003f22b462ffa184390533c500d89"
    ));
}

#[test]
fn test_get_canonical_hash_type() {
    assert_eq!(MessageDigest::get_canonical_hash_type("sha1"), "sha-1");
    assert_eq!(MessageDigest::get_canonical_hash_type("sha256"), "sha-256");
    assert_eq!(MessageDigest::get_canonical_hash_type("unknown"), "unknown");
}