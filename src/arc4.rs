//! Migrated from aria2 ARC4Encryptor.cc
//!
//! ARC4 (RC4) stream cipher, used for BitTorrent message obfuscation.

/// ARC4 stream cipher encryptor.
///
/// Encryption and decryption are the same operation: applying the keystream
/// to the input.
pub struct Arc4Encryptor {
    state: [u8; 256],
    /// PRGA index `i` (C++ member).
    i: u8,
    /// PRGA index `j` (C++ member).
    j: u8,
    initialized: bool,
}

impl Arc4Encryptor {
    /// Creates a new uninitialized encryptor.
    pub fn new() -> Self {
        Arc4Encryptor {
            state: [0u8; 256],
            i: 0,
            j: 0,
            initialized: false,
        }
    }

    /// Initializes the cipher with the given key.
    ///
    /// Mirrors the C++ `ARC4Encryptor::init` from
    /// `InternalARC4Encryptor.cc`: the state starts as the identity
    /// permutation, then the key scheduling algorithm (KSA) shuffles it
    /// with the key bytes; finally the PRGA positions reset to zero.
    pub fn init(&mut self, key: &[u8]) {
        assert!(!key.is_empty(), "ARC4 key must not be empty");
        // Identity permutation: state[i] = i.
        for (idx, slot) in self.state.iter_mut().enumerate() {
            *slot = idx as u8;
        }
        // Key scheduling algorithm.
        let mut j: u8 = 0;
        for i in 0..256usize {
            j = ((j as u16 + self.state[i] as u16 + key[i % key.len()] as u16) & 0xff) as u8;
            self.state.swap(i, j as usize);
        }
        self.i = 0;
        self.j = 0;
        self.initialized = true;
    }

    /// Applies the keystream to `input`, writing `len` bytes to `output`.
    ///
    /// Mirrors the C++ `ARC4Encryptor::encrypt`: the pseudorandom
    /// generation algorithm advances `i`/`j`, swaps `state[i]`/`state[j]`
    /// and XORs the input byte with the selected state byte. Encryption
    /// and decryption are the same operation.
    pub fn encrypt(&mut self, len: usize, output: &mut [u8], input: &[u8]) {
        assert!(
            self.initialized,
            "Arc4Encryptor::init must be called before encrypt"
        );
        assert!(
            output.len() >= len && input.len() >= len,
            "buffer shorter than len={}",
            len
        );
        for c in 0..len {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.state[self.i as usize]);
            // C++: sj = state_[i]; si = state_[i] = state_[j]; state_[j] = sj;
            let sj = self.state[self.i as usize];
            let si = {
                let tmp = self.state[self.j as usize];
                self.state[self.i as usize] = tmp;
                self.state[self.j as usize] = sj;
                tmp
            };
            output[c] = input[c] ^ self.state[((si as u16 + sj as u16) & 0xff) as usize];
        }
    }

    /// Applies the keystream to `data` in place.
    pub fn encrypt_in_place(&mut self, data: &mut [u8]) {
        // The C++ original has no in-place variant; copying through a
        // temporary keeps input/output aliasing well-defined.
        let tmp = data.to_vec();
        self.encrypt(data.len(), data, &tmp);
    }
}

impl Default for Arc4Encryptor {
    fn default() -> Self {
        Self::new()
    }
}