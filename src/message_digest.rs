// Migrated from aria2 MessageDigest.h / MessageDigest.cc / MessageDigestImpl.h
//
// Provides MD5, SHA-1, SHA-224, SHA-256, SHA-384, SHA-512, and Adler32 digest
// functionality.

use digest::Digest;
use md5::Md5;
use sha1::Sha1;
use sha2::{Sha224, Sha256, Sha384, Sha512};

/// Hash type definitions with strength ratings
struct HashTypeEntry {
    name: &'static str,
    strength: i32,
}

const HASH_TYPES: &[HashTypeEntry] = &[
    HashTypeEntry { name: "sha-1",   strength: 1 },
    HashTypeEntry { name: "sha-224", strength: 2 },
    HashTypeEntry { name: "sha-256", strength: 3 },
    HashTypeEntry { name: "sha-384", strength: 4 },
    HashTypeEntry { name: "sha-512", strength: 5 },
    HashTypeEntry { name: "md5",     strength: 0 },
    HashTypeEntry { name: "adler32", strength: 0 },
];

/// Enum representing different hash algorithms
#[derive(Clone)]
enum HashAlgorithm {
    Md5(Md5),
    Sha1(Sha1),
    Sha224(Sha224),
    Sha256(Sha256),
    Sha384(Sha384),
    Sha512(Sha512),
    Adler32 { a: u32, b: u32 },
}

impl HashAlgorithm {
    fn new_for(hash_type: &str) -> Self {
        match hash_type {
            "md5" => HashAlgorithm::Md5(Md5::new()),
            "sha-1" => HashAlgorithm::Sha1(Sha1::new()),
            "sha-224" => HashAlgorithm::Sha224(Sha224::new()),
            "sha-256" => HashAlgorithm::Sha256(Sha256::new()),
            "sha-384" => HashAlgorithm::Sha384(Sha384::new()),
            "sha-512" => HashAlgorithm::Sha512(Sha512::new()),
            "adler32" => HashAlgorithm::Adler32 { a: 1, b: 0 },
            _ => unreachable!(),
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            HashAlgorithm::Md5(h) => Digest::update(h, data),
            HashAlgorithm::Sha1(h) => Digest::update(h, data),
            HashAlgorithm::Sha224(h) => Digest::update(h, data),
            HashAlgorithm::Sha256(h) => Digest::update(h, data),
            HashAlgorithm::Sha384(h) => Digest::update(h, data),
            HashAlgorithm::Sha512(h) => Digest::update(h, data),
            HashAlgorithm::Adler32 { a, b } => {
                const MOD_ADLER: u32 = 65521;
                for &byte in data {
                    *a = (*a + byte as u32) % MOD_ADLER;
                    *b = (*b + *a) % MOD_ADLER;
                }
            }
        }
    }

    fn finalize(&self) -> Vec<u8> {
        match self {
            HashAlgorithm::Md5(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Sha1(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Sha224(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Sha256(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Sha384(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Sha512(h) => h.clone().finalize().to_vec(),
            HashAlgorithm::Adler32 { a, b } => {
                let result = (*b << 16) | *a;
                result.to_be_bytes().to_vec()
            }
        }
    }

    fn digest_length(&self) -> usize {
        match self {
            HashAlgorithm::Md5(_) => 16,
            HashAlgorithm::Sha1(_) => 20,
            HashAlgorithm::Sha224(_) => 28,
            HashAlgorithm::Sha256(_) => 32,
            HashAlgorithm::Sha384(_) => 48,
            HashAlgorithm::Sha512(_) => 64,
            HashAlgorithm::Adler32 { .. } => 4,
        }
    }
}

/// MessageDigest provides hash digest computation
pub struct MessageDigest {
    algorithm: HashAlgorithm,
    hash_type: String,
}

impl MessageDigest {
    /// Create a new MessageDigest for the specified hash type.
    /// Returns None if the hash type is not supported.
    pub fn create(hash_type: &str) -> Option<Self> {
        if !Self::supports(hash_type) {
            return None;
        }
        Some(MessageDigest {
            algorithm: HashAlgorithm::new_for(hash_type),
            hash_type: hash_type.to_string(),
        })
    }

    /// Create a SHA-1 digest instance
    pub fn sha1() -> Self {
        MessageDigest {
            algorithm: HashAlgorithm::Sha1(Sha1::new()),
            hash_type: "sha-1".to_string(),
        }
    }

    /// Returns true if the given hash type is supported
    pub fn supports(hash_type: &str) -> bool {
        matches!(
            hash_type,
            "md5" | "sha-1" | "sha-224" | "sha-256" | "sha-384" | "sha-512" | "adler32"
        )
    }

    /// Returns a vector of supported hash type names
    pub fn get_supported_hash_types() -> Vec<String> {
        HASH_TYPES
            .iter()
            .filter(|entry| Self::supports(entry.name))
            .map(|entry| entry.name.to_string())
            .collect()
    }

    /// Returns supported hash types joined with ", "
    pub fn get_supported_hash_type_string() -> String {
        let types = Self::get_supported_hash_types();
        types.join(", ")
    }

    /// Returns the digest length in bytes for the given hash type
    pub fn get_digest_length(hash_type: &str) -> usize {
        match hash_type {
            "md5" => 16,
            "sha-1" => 20,
            "sha-224" => 28,
            "sha-256" => 32,
            "sha-384" => 48,
            "sha-512" => 64,
            "adler32" => 4,
            _ => 0,
        }
    }

    /// Returns true if lhs hash type is stronger than rhs
    pub fn is_stronger(lhs: &str, rhs: &str) -> bool {
        let l_strength = HASH_TYPES.iter().find(|e| e.name == lhs).map(|e| e.strength);
        let r_strength = HASH_TYPES.iter().find(|e| e.name == rhs).map(|e| e.strength);

        match (l_strength, r_strength) {
            (Some(_), None) => true,
            (Some(l), Some(r)) => l > r,
            _ => false,
        }
    }

    /// Returns true if hex_digest is a valid hash for the given hash type
    pub fn is_valid_hash(hash_type: &str, hex_digest: &str) -> bool {
        if !Self::supports(hash_type) {
            return false;
        }
        if !is_hex_digit(hex_digest) {
            return false;
        }
        Self::get_digest_length(hash_type) * 2 == hex_digest.len()
    }

    /// Returns the canonical hash type name
    pub fn get_canonical_hash_type(hash_type: &str) -> String {
        match hash_type {
            "sha1" => "sha-1".to_string(),
            "sha256" => "sha-256".to_string(),
            _ => hash_type.to_string(),
        }
    }

    /// Returns the digest length for this instance
    pub fn digest_length(&self) -> usize {
        self.algorithm.digest_length()
    }

    /// Reset the digest state
    pub fn reset(&mut self) {
        self.algorithm = HashAlgorithm::new_for(&self.hash_type);
    }

    /// Update the digest with the given data
    pub fn update(&mut self, data: &[u8]) {
        self.algorithm.update(data);
    }

    /// Compute the digest and return raw bytes
    pub fn digest(&self) -> Vec<u8> {
        self.algorithm.finalize()
    }

    /// Compute the digest and return hex string
    pub fn digest_hex(&self) -> String {
        let d = self.digest();
        hex::encode(d)
    }
}

/// Check if a string contains only hex digits
fn is_hex_digit(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
}
