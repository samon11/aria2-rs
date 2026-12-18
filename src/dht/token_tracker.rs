// DHT token tracker - migrated from aria2 DHTTokenTracker.h/DHTTokenTracker.cc

use rand::RngCore;

use crate::dht::constants::{DHT_ID_LENGTH, COMPACT_LEN_IPV6};
use crate::dht::routing_table_serializer::pack_compact;

/// Size of the token secret in bytes.
pub const SECRET_SIZE: usize = 4;

/// Generates and validates the compact tokens used in DHT scrape/announce
/// responses. Tokens are derived from a shared secret that is rotated
/// periodically.
///
/// Mirrors aria2's `DHTTokenTracker`. A token is the raw SHA-1 digest of
/// `info_hash || compact_peer || secret`. Two secrets are kept so that a
/// token generated under the previous secret remains valid briefly after a
/// rotation.
pub struct DHTTokenTracker {
    secret: [[u8; SECRET_SIZE]; 2],
}

impl DHTTokenTracker {
    /// Creates a tracker with randomly generated secrets.
    pub fn new() -> Self {
        let mut secret = [0u8; SECRET_SIZE];
        rand::thread_rng().fill_bytes(&mut secret);
        DHTTokenTracker {
            secret: [secret, secret],
        }
    }

    /// Creates a tracker initialized with the given secret.
    pub fn with_initial_secret(initial_secret: &[u8; SECRET_SIZE]) -> Self {
        DHTTokenTracker {
            secret: [*initial_secret, *initial_secret],
        }
    }

    /// Generates a token for the given info hash, IP address and port using
    /// the currently active secret (`secret[0]`).
    pub fn generate_token(
        &self,
        info_hash: &[u8; DHT_ID_LENGTH],
        ipaddr: &str,
        port: u16,
    ) -> Vec<u8> {
        self.generate_token_with_secret(info_hash, ipaddr, port, &self.secret[0])
    }

    /// Generates a token using an explicit secret.
    ///
    /// Mirrors the C++ private `generateToken(infoHash, ipaddr, port, secret)`.
    fn generate_token_with_secret(
        &self,
        info_hash: &[u8; DHT_ID_LENGTH],
        ipaddr: &str,
        port: u16,
        secret: &[u8; SECRET_SIZE],
    ) -> Vec<u8> {
        // src = info_hash (20) || compact_peer (18) || secret (4)
        let mut src = vec![0u8; DHT_ID_LENGTH + COMPACT_LEN_IPV6 + SECRET_SIZE];
        let mut compact = [0u8; COMPACT_LEN_IPV6];
        let compactlen = pack_compact(&mut compact, ipaddr, port);
        if compactlen == 0 {
            // Mirrors the C++ DL_ABORT_EX on packcompact failure. Return an
            // empty token; validate_token will simply never match.
            return Vec::new();
        }
        src[..DHT_ID_LENGTH].copy_from_slice(info_hash);
        src[DHT_ID_LENGTH..DHT_ID_LENGTH + compactlen]
            .copy_from_slice(&compact[..compactlen]);
        src[DHT_ID_LENGTH + COMPACT_LEN_IPV6..].copy_from_slice(secret);

        use digest::Digest;
        let out = sha1::Sha1::digest(&src);
        out.to_vec()
    }

    /// Returns true if the token is valid for the given info hash, IP
    /// address and port under either of the two known secrets.
    pub fn validate_token(
        &self,
        token: &[u8],
        info_hash: &[u8; DHT_ID_LENGTH],
        ipaddr: &str,
        port: u16,
    ) -> bool {
        for secret in self.secret.iter() {
            if self.generate_token_with_secret(info_hash, ipaddr, port, secret) == token {
                return true;
            }
        }
        false
    }

    /// Rotates the secrets: the previously active secret becomes the
    /// backup so that tokens generated with it remain valid for a while.
    pub fn update_token_secret(&mut self) {
        self.secret[1] = self.secret[0];
        rand::thread_rng().fill_bytes(&mut self.secret[0]);
    }
}

impl Default for DHTTokenTracker {
    fn default() -> Self {
        DHTTokenTracker::new()
    }
}