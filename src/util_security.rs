//! Migrated from aria2 `util_security.h` / `util_security.cc`.
//!
//! Constant-time comparison helpers plus the HMAC (RFC 6234) and PBKDF2
//! (RFC 2898) primitives. HMAC is implemented directly on top of the SHA-1 and
//! SHA-2 hash functions from the `sha1`/`sha2` crates.

use digest::Digest;
use sha1::Sha1;
use sha2::{Sha224, Sha256, Sha384, Sha512};

/// The supported HMAC hash algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashKind {
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

impl HashKind {
    /// Maps a (case-insensitive) algorithm name to a [`HashKind`].
    pub fn from_name(name: &str) -> Option<HashKind> {
        match name.to_ascii_lowercase().as_str() {
            "sha-1" | "sha1" => Some(HashKind::Sha1),
            "sha-224" | "sha224" => Some(HashKind::Sha224),
            "sha-256" | "sha256" => Some(HashKind::Sha256),
            "sha-384" | "sha384" => Some(HashKind::Sha384),
            "sha-512" | "sha512" => Some(HashKind::Sha512),
            _ => None,
        }
    }

    /// The HMAC block size in bytes (RFC 6234 / RFC 4868).
    pub fn block_size(self) -> usize {
        match self {
            HashKind::Sha1 | HashKind::Sha224 | HashKind::Sha256 => 64,
            HashKind::Sha384 | HashKind::Sha512 => 128,
        }
    }

    /// The digest output length in bytes.
    pub fn digest_len(self) -> usize {
        match self {
            HashKind::Sha1 => 20,
            HashKind::Sha224 => 28,
            HashKind::Sha256 => 32,
            HashKind::Sha384 => 48,
            HashKind::Sha512 => 64,
        }
    }

    /// Computes the raw hash of `data`.
    pub fn hash(self, data: &[u8]) -> Vec<u8> {
        match self {
            HashKind::Sha1 => {
                let mut h = Sha1::new();
                h.update(data);
                h.finalize().as_slice().to_vec()
            }
            HashKind::Sha224 => {
                let mut h = Sha224::new();
                h.update(data);
                h.finalize().as_slice().to_vec()
            }
            HashKind::Sha256 => {
                let mut h = Sha256::new();
                h.update(data);
                h.finalize().as_slice().to_vec()
            }
            HashKind::Sha384 => {
                let mut h = Sha384::new();
                h.update(data);
                h.finalize().as_slice().to_vec()
            }
            HashKind::Sha512 => {
                let mut h = Sha512::new();
                h.update(data);
                h.finalize().as_slice().to_vec()
            }
        }
    }
}

/// Constant-time comparison of two single bytes.
pub fn compare(a: u8, b: u8) -> bool {
    let mut rv = !(a ^ b);
    rv &= rv >> 4;
    rv &= rv >> 2;
    rv &= rv >> 1;
    rv != 0
}

/// Constant-time comparison of the first `length` bytes of `a` and `b`.
pub fn compare_slice(a: &[u8], b: &[u8], length: usize) -> bool {
    let mut rv: u8 = 0;
    for i in 0..length {
        rv |= a[i] ^ b[i];
    }
    compare(rv, 0)
}

/// The result of an HMAC computation. Comparison is constant-time and errors
/// (returns `false`) when the two results have different lengths.
#[derive(Debug, Clone)]
pub struct HmacResult {
    bytes: Vec<u8>,
}

impl Eq for HmacResult {}

impl HmacResult {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    pub fn get_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the lowercase hex representation (for test convenience).
    pub fn to_hex(&self) -> String {
        crate::util::to_hex(&self.bytes)
    }
}

impl PartialEq<HmacResult> for HmacResult {
    fn eq(&self, other: &HmacResult) -> bool {
        if self.bytes.len() != other.bytes.len() {
            return false;
        }
        compare_slice(&self.bytes, &other.bytes, self.bytes.len())
    }
}

/// An HMAC instance bound to a hash algorithm and a secret key.
#[derive(Debug, Clone)]
pub struct Hmac {
    kind: HashKind,
    ipad: Vec<u8>,
    opad: Vec<u8>,
}

impl Hmac {
    fn new(kind: HashKind, secret: &[u8]) -> Self {
        let block_size = kind.block_size();
        // If the key is longer than the block size, hash it down first.
        let key: Vec<u8> = if secret.len() > block_size {
            kind.hash(secret)
        } else {
            secret.to_vec()
        };
        let mut ipad = vec![0x36u8; block_size];
        let mut opad = vec![0x5cu8; block_size];
        for (i, &b) in key.iter().enumerate() {
            ipad[i] = b ^ 0x36;
            opad[i] = b ^ 0x5c;
        }
        Hmac {
            kind,
            ipad,
            opad,
        }
    }

    /// Creates an HMAC using the named algorithm and secret. Returns `None` if
    /// the algorithm is unsupported.
    pub fn create(algorithm: &str, secret: &[u8]) -> Option<Hmac> {
        let kind = HashKind::from_name(algorithm)?;
        Some(Hmac::new(kind, secret))
    }

    /// Creates an HMAC using sha-1 and the given secret.
    pub fn create_sha1(secret: &[u8]) -> Option<Hmac> {
        Hmac::create("sha-1", secret)
    }

    /// Creates an HMAC using the named algorithm and a random secret.
    pub fn create_random(algorithm: &str) -> Option<Hmac> {
        let kind = HashKind::from_name(algorithm)?;
        let len = kind.digest_len();
        let mut buf = vec![0u8; len];
        crate::util::generate_random_data(&mut buf);
        Some(Hmac::new(kind, &buf))
    }

    /// Returns true if the given algorithm is supported by this HMAC impl.
    pub fn supports(algorithm: &str) -> bool {
        HashKind::from_name(algorithm).is_some()
    }

    /// The length in bytes of the resulting HMAC.
    pub fn length(&self) -> usize {
        self.kind.digest_len()
    }

    /// Computes the HMAC of `data` in one shot.
    pub fn get_result(&self, data: &[u8]) -> HmacResult {
        let mut inner = Vec::with_capacity(self.ipad.len() + data.len());
        inner.extend_from_slice(&self.ipad);
        inner.extend_from_slice(data);
        let inner_hash = self.kind.hash(&inner);

        let mut outer = Vec::with_capacity(self.opad.len() + inner_hash.len());
        outer.extend_from_slice(&self.opad);
        outer.extend_from_slice(&inner_hash);
        let result = self.kind.hash(&outer);
        HmacResult::new(result)
    }
}

/// PBKDF2 (RFC 2898) using the given HMAC. `key_length == 0` means "use the
/// full HMAC output length" (one block).
pub fn pbkdf2(hmac: &Hmac, salt: &[u8], iterations: usize, key_length: usize) -> HmacResult {
    let hmac_length = hmac.length();
    let mut remaining = key_length;
    if remaining == 0 {
        remaining = hmac_length;
    }
    let mut rv: Vec<u8> = Vec::new();
    let mut counter: u32 = 1;
    while remaining > 0 {
        // U1 = PRF(P, salt || INT(counter))
        let mut block_input = Vec::with_capacity(salt.len() + 4);
        block_input.extend_from_slice(salt);
        block_input.extend_from_slice(&counter.to_be_bytes());
        let mut u = hmac.get_result(&block_input);
        let mut t = u.get_bytes().to_vec();

        for _ in 1..iterations {
            u = hmac.get_result(u.get_bytes());
            let ub = u.get_bytes();
            for j in 0..hmac_length {
                t[j] ^= ub[j];
            }
        }

        let use_len = std::cmp::min(remaining, hmac_length);
        rv.extend_from_slice(&t[..use_len]);
        remaining -= use_len;
        counter += 1;
    }
    HmacResult::new(rv)
}