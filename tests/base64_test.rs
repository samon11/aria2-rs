// Migrated from aria2 Base64Test.cc

use aria2_rs::base64::{encode, decode};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode() {
        assert_eq!(encode(b"Hello World!"), "SGVsbG8gV29ybGQh");
        assert_eq!(encode(b"Hello World"), "SGVsbG8gV29ybGQ=");
        assert_eq!(encode(b"Hello Worl"), "SGVsbG8gV29ybA==");
        assert_eq!(encode(b"Man"), "TWFu");
        assert_eq!(encode(b"M"), "TQ==");
        assert_eq!(encode(b""), "");
        assert_eq!(encode(&[255u8]), "/w==");
        assert_eq!(encode(&[255u8, 255u8]), "//8=");
        assert_eq!(encode(&[255u8, 255u8, 255u8]), "////");
    }

    #[test]
    fn test_decode() {
        assert_eq!(decode("SGVsbG8gV29ybGQh"), Some(b"Hello World!".to_vec()));
        assert_eq!(decode("SGVsbG8gV29ybGQ="), Some(b"Hello World".to_vec()));
        assert_eq!(decode("SGVsbG8gV29ybA=="), Some(b"Hello Worl".to_vec()));
        assert_eq!(decode("TWFu"), Some(b"Man".to_vec()));
        assert_eq!(decode("TWFu\n"), Some(b"Man".to_vec()));
        assert_eq!(decode("TQ=="), Some(b"M".to_vec()));
        assert_eq!(decode(""), Some(vec![]));
        assert_eq!(decode("SGVsbG8\ngV2*9ybGQ="), Some(b"Hello World".to_vec()));
        assert_eq!(decode("/w=="), Some(vec![255u8]));

        // Invalid input without proper padding returns None (C++ returns "").
        assert_eq!(decode("SGVsbG8\ngV2*9ybGQ"), None);

        // Test invalid padding (incomplete groups with padding should be invalid)
        assert_eq!(decode("T="), None);
        assert_eq!(decode("TQ="), None);
    }

    #[test]
    fn test_long_string() {
        // Test with a long base64-encoded string (mirrors C++ testLongString
        // which uses the aria2 GPL license header).
        let long_text = "/* <!-- copyright */\n\
/*\n\
 * aria2 - The high speed download utility\n\
 *\n\
 * Copyright (C) 2006 Tatsuhiro Tsujikawa\n\
 */\n\
/* copyright --> */\n";

        let encoded = encode(long_text.as_bytes());
        let decoded = decode(&encoded).unwrap();
        assert_eq!(String::from_utf8(decoded).unwrap(), long_text);

        // Also verify encode(decode(s)) == s for the encoded string.
        assert_eq!(encode(&decode(&encoded).unwrap()), encoded);

        // Test with a simpler long string for basic round-trip.
        let original = b"The quick brown fox jumps over the lazy dog";
        let encoded = encode(original);
        let decoded = decode(&encoded).unwrap();
        assert_eq!(decoded, original.to_vec());
    }
}