//! Migrated from aria2 Base32Decoder.cc / Base32Encoder.cc
//!
//! Base32 encoding/decoding (RFC 4648) used for Metalink verification hashes
//! and BitTorrent magnet URI info-hash parsing.

const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Encodes bytes as a base32 string (RFC 4648, with `=` padding).
pub fn encode(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut result = String::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in input {
        buffer = (buffer << 8) | byte as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = ((buffer >> bits) & 0x1f) as usize;
            result.push(ALPHABET[index] as char);
        }
    }
    if bits > 0 {
        let index = ((buffer << (5 - bits)) & 0x1f) as usize;
        result.push(ALPHABET[index] as char);
    }
    // Pad to multiple of 8
    while result.len() % 8 != 0 {
        result.push('=');
    }
    result
}

/// Decodes a base32 string. Returns `None` if the input is invalid.
///
/// Mirrors C++ `base32::decode`: input whose length is not a multiple of 8
/// decodes to an empty vector, and decoding stops at the first `=`.
pub fn decode(input: &str) -> Option<Vec<u8>> {
    if input.len() % 8 != 0 {
        return Some(Vec::new());
    }
    let mut result = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for ch in input.bytes() {
        if ch == b'=' {
            break;
        }
        let ch_upper = ch.to_ascii_uppercase();
        let value = match ch_upper {
            b'A'..=b'Z' => ch_upper - b'A',
            b'2'..=b'7' => ch_upper - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            result.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Some(result)
}