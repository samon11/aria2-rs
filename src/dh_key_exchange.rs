//! Migrated from aria2 DHKeyExchange.cc
//!
//! Diffie-Hellman key exchange, used by the BitTorrent Meshed Handshake
//! (extension protocol) for message payload obfuscation.
//!
//! The C++ original has several bignum backends (`InternalDHKeyExchange`,
//! `LibgmpDHKeyExchange`, `LibgcryptDHKeyExchange`, `LibsslDHKeyExchange`);
//! this port follows `InternalDHKeyExchange.cc` semantics using the
//! `num-bigint` crate.

use num_bigint::{BigInt, Sign};

/// Errors that can occur during a Diffie-Hellman key exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DhError {
    /// The prime or generator is invalid.
    InvalidParameter(String),
    /// An internal arithmetic error occurred.
    InternalError(String),
}

impl std::fmt::Display for DhError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DhError::InvalidParameter(msg) => write!(f, "invalid DH parameter: {}", msg),
            DhError::InternalError(msg) => write!(f, "DH internal error: {}", msg),
        }
    }
}

impl std::error::Error for DhError {}

/// Encodes `value` as a big-endian byte vector of exactly `size` bytes,
/// left-padded with zeros.
///
/// Mirrors the C++ bignum `binary(out, length)` output convention: the
/// fixed-width big-endian representation of the integer.
fn bigint_to_fixed_be(value: &BigInt, size: usize) -> Result<Vec<u8>, DhError> {
    // num-bigint 0.4 returns (sign, magnitude bytes); every value encoded
    // here (public keys, shared secrets) is non-negative.
    let (_sign, bytes) = value.to_bytes_be();
    if bytes.len() > size {
        return Err(DhError::InternalError(format!(
            "value requires {} bytes but the buffer holds {} bytes",
            bytes.len(),
            size
        )));
    }
    let mut out = vec![0u8; size - bytes.len()];
    out.extend_from_slice(&bytes);
    Ok(out)
}

/// Modular exponentiation `base^exp mod modulus` by square-and-multiply.
///
/// num-bigint 0.4 does not provide a pow_mod, so the standard binary
/// method is implemented on top of [`BigInt::mul_mod`]; this mirrors the
/// modular exponentiation the C++ bignum backends perform in
/// generatePublicKey / computeSecret.
fn pow_mod(base: &BigInt, exp: &BigInt, modulus: &BigInt) -> Option<BigInt> {
    let zero = BigInt::from(0);
    let one = BigInt::from(1);
    let two = BigInt::from(2);
    if *modulus <= zero {
        return None;
    }
    if *modulus == one {
        return Some(zero);
    }
    let mut result = one;
    // base and every intermediate value stay non-negative (all inputs come
    // from from_bytes_be(Sign::Plus, ..) with a positive modulus), so the
    // plain operator impls suffice.
    let mut b = base % modulus;
    let mut e = exp.clone();
    while e > zero {
        if &e % &two != zero {
            result = (&result * &b) % modulus;
        }
        b = (&b * &b) % modulus;
        e = &e / &two;
    }
    Some(result)
}

/// Diffie-Hellman key exchange.
///
/// Mirrors the C++ `DHKeyExchange` class (InternalDHKeyExchange.h).
pub struct DhKeyExchange {
    prime: BigInt,
    generator: BigInt,
    private_key: BigInt,
    public_key: Option<BigInt>,
    /// `(prime_bits + 7) / 8` - the C++ `keyLength_`.
    key_length: usize,
}

impl DhKeyExchange {
    /// Creates a new uninitialized key exchange.
    pub fn new() -> Self {
        DhKeyExchange {
            prime: BigInt::from(0),
            generator: BigInt::from(0),
            private_key: BigInt::from(0),
            public_key: None,
            key_length: 0,
        }
    }

    /// Parses a C++-style hex parameter string: an odd-length string is
    /// padded with a leading `'0'` (C++ `init`), then decoded as
    /// big-endian bytes.
    fn parse_hex_param(input: &str) -> Result<Vec<u8>, DhError> {
        let normalized = if input.len() % 2 == 1 {
            format!("0{}", input)
        } else {
            input.to_string()
        };
        hex::decode(&normalized)
            .map_err(|e| DhError::InvalidParameter(format!("invalid hex input: {}", e)))
    }

    /// Initializes the key exchange with the given prime, prime bit length,
    /// generator, and private key bit length.
    ///
    /// Mirrors the C++ `DHKeyExchange::init`: the prime and generator are
    /// hex strings, the private key is `(private_key_bits + 7) / 8` random
    /// bytes, and `key_length = (prime_bits + 7) / 8`.
    pub fn init(
        &mut self,
        prime: &str,
        prime_bits: usize,
        generator: &str,
        private_key_bits: usize,
    ) -> Result<(), DhError> {
        let prime_bytes = Self::parse_hex_param(prime)?;
        if prime_bytes.is_empty() {
            return Err(DhError::InvalidParameter(
                "No valid prime supplied".to_string(),
            ));
        }
        let generator_bytes = Self::parse_hex_param(generator)?;
        if generator_bytes.is_empty() {
            return Err(DhError::InvalidParameter(
                "No valid generator supplied".to_string(),
            ));
        }
        let pbytes = (private_key_bits + 7) / 8;
        if pbytes == 0 {
            return Err(DhError::InvalidParameter(
                "private key must be at least one byte".to_string(),
            ));
        }
        let mut buf = vec![0u8; pbytes];
        {
            use rand::RngCore;
            rand::thread_rng().fill_bytes(&mut buf);
        }

        self.prime = BigInt::from_bytes_be(Sign::Plus, &prime_bytes);
        self.generator = BigInt::from_bytes_be(Sign::Plus, &generator_bytes);
        self.private_key = BigInt::from_bytes_be(Sign::Plus, &buf);
        self.public_key = None;
        self.key_length = (prime_bits + 7) / 8;
        Ok(())
    }

    /// Generates the public key from a random private key.
    ///
    /// Mirrors the C++ `DHKeyExchange::generatePublicKey`:
    /// `publicKey = generator^privateKey mod prime`.
    pub fn generate_public_key(&mut self) {
        let public = pow_mod(&self.generator, &self.private_key, &self.prime).expect(
            "DhKeyExchange::init must be called with valid parameters before generate_public_key",
        );
        self.public_key = Some(public);
    }

    /// Returns the public key as a big-endian byte vector of `size` bytes.
    ///
    /// Mirrors the C++ `DHKeyExchange::getPublicKey`, which throws when the
    /// output buffer is smaller than the key length.
    pub fn get_public_key(&self, size: usize) -> Result<Vec<u8>, DhError> {
        let public = self.public_key.as_ref().ok_or_else(|| {
            DhError::InternalError(
                "generate_public_key must be called before get_public_key".to_string(),
            )
        })?;
        if size < self.key_length {
            return Err(DhError::InvalidParameter(format!(
                "Insufficient buffer for public key. expect:{}, actual:{}",
                self.key_length, size
            )));
        }
        bigint_to_fixed_be(public, size)
    }

    /// Computes the shared secret from the peer's public key.
    ///
    /// Mirrors the C++ `DHKeyExchange::computeSecret`:
    /// `secret = peerPublicKey^privateKey mod prime`, returned as a
    /// big-endian byte vector of `size` bytes.
    pub fn compute_secret(
        &self,
        size: usize,
        public_key: &[u8],
    ) -> Result<Vec<u8>, DhError> {
        if size < self.key_length {
            return Err(DhError::InvalidParameter(format!(
                "Insufficient buffer for secret. expect:{}, actual:{}",
                self.key_length, size
            )));
        }
        let prime_len = self.prime.to_bytes_be().1.len();
        if prime_len < public_key.len() {
            return Err(DhError::InvalidParameter(format!(
                "peer public key overflows bignum. max:{}, actual:{}",
                prime_len,
                public_key.len()
            )));
        }
        let peer_key = BigInt::from_bytes_be(Sign::Plus, public_key);
        let secret = pow_mod(&peer_key, &self.private_key, &self.prime).ok_or_else(|| {
            DhError::InternalError("modular exponentiation failed".to_string())
        })?;
        bigint_to_fixed_be(&secret, size)
    }
}

impl Default for DhKeyExchange {
    fn default() -> Self {
        Self::new()
    }
}