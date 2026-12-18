// Migrated from aria2 Base32Test.cc

use aria2_rs::base32::{encode, decode};
use aria2_rs::util::from_hex;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"1"), "GE======");
        assert_eq!(encode(b"12"), "GEZA====");
        assert_eq!(encode(b"123"), "GEZDG===");
        assert_eq!(encode(b"1234"), "GEZDGNA=");
        assert_eq!(encode(b"12345"), "GEZDGNBV");

        let s = "248d0a1cd08284";
        let bytes = from_hex(s).unwrap();
        assert_eq!(encode(&bytes), "ESGQUHGQQKCA====");
    }

    #[test]
    fn test_decode() {
        assert_eq!(decode(""), Some(Vec::new()));
        assert_eq!(decode("GE======"), Some(b"1".to_vec()));
        assert_eq!(decode("GEZA===="), Some(b"12".to_vec()));
        assert_eq!(decode("GEZDG==="), Some(b"123".to_vec()));
        assert_eq!(decode("GEZDGNA="), Some(b"1234".to_vec()));
        assert_eq!(decode("GEZDGNBV"), Some(b"12345".to_vec()));
        assert_eq!(decode("gezdgnbv"), Some(b"12345".to_vec()));
    }
}