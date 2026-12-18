/// Bitfield operations for BitTorrent
pub struct Bitfield {
    bitset: Vec<u8>,
}

impl Bitfield {
    pub fn new(size: usize) -> Self {
        let byte_size = (size + 7) / 8;
        Self { bitset: vec![0; byte_size] }
    }

    pub fn set(&mut self, index: usize) {
        let byte_index = index / 8;
        let bit_index = 7 - (index % 8);
        if byte_index < self.bitset.len() {
            self.bitset[byte_index] |= 1 << bit_index;
        }
    }

    pub fn get(&self, index: usize) -> bool {
        let byte_index = index / 8;
        let bit_index = 7 - (index % 8);
        if byte_index < self.bitset.len() {
            (self.bitset[byte_index] & (1 << bit_index)) != 0
        } else {
            false
        }
    }

    pub fn count(&self) -> usize {
        self.bitset.iter().map(|&b| b.count_ones() as usize).sum()
    }
}

/// Free functions mirroring the C++ `aria2::bitfield` namespace
/// (aria2-src/src/bitfield.h). Bit order is MSB-first: bit 0 of a byte
/// is the most significant bit (mask 0x80).
pub mod bitfield {
    /// Returns the bit mask for the last byte. For example, nbits = 9,
    /// then 0x80u is returned. nbits = 12, then 0xf0u is returned.
    pub fn last_byte_mask(nbits: usize) -> u8 {
        if nbits == 0 {
            return 0;
        }
        let s = nbits % 8;
        if s == 0 {
            0xff
        } else {
            // C++: -256 >> s
            0xffu8 << (8 - s)
        }
    }

    /// Returns true if index-th bit is set. Otherwise returns false.
    pub fn test(bitfield: &[u8], nbits: usize, index: usize) -> bool {
        debug_assert!(index < nbits);
        let mask = 128u8 >> (index % 8);
        (bitfield[index / 8] & mask) != 0
    }

    /// Counts set bits in a 32-bit integer.
    pub fn count_bit32(n: u32) -> usize {
        n.count_ones() as usize
    }

    /// Counts set bits in bitfield. bitfield contains nbits bits.
    pub fn count_set_bit(bitfield: &[u8], nbits: usize) -> usize {
        if nbits == 0 {
            return 0;
        }
        let len = (nbits + 7) / 8;
        let mut count = 0;
        for i in 0..len {
            let mask = if i == len - 1 { last_byte_mask(nbits) } else { 0xff };
            count += (bitfield[i] & mask).count_ones() as usize;
        }
        count
    }

    /// Counts set bits in bitfield. This is a bit slower than
    /// count_set_bit but accepts a closure that provides each byte.
    pub fn count_set_bit_slow<F>(get_byte: F, nbits: usize) -> usize
    where
        F: Fn(usize) -> u8,
    {
        if nbits == 0 {
            return 0;
        }
        let len = (nbits + 7) / 8;
        let mut count = 0;
        for i in 0..len {
            let mask = if i == len - 1 { last_byte_mask(nbits) } else { 0xff };
            count += (get_byte(i) & mask).count_ones() as usize;
        }
        count
    }

    /// Flips the bit at bitIndex.
    pub fn flip_bit(data: &mut [u8], length: usize, bit_index: usize) {
        let byte_index = bit_index / 8;
        debug_assert!(byte_index < length);
        let mask = 128u8 >> (bit_index % 8);
        data[byte_index] ^= mask;
    }

    /// Sets the bit at index. Returns true if the state of the bit
    /// changed (i.e. the bit was not already set).
    pub fn set_bit(data: &mut [u8], index: usize) -> bool {
        let byte_index = index / 8;
        let mask = 128u8 >> (index % 8);
        let old = data[byte_index];
        data[byte_index] |= mask;
        old != data[byte_index]
    }

    /// Clears the bit at index. Returns true if the state of the bit
    /// changed (i.e. the bit was set).
    pub fn clear_bit(data: &mut [u8], index: usize) -> bool {
        let byte_index = index / 8;
        let mask = 128u8 >> (index % 8);
        let old = data[byte_index];
        data[byte_index] &= !mask;
        old != data[byte_index]
    }

    /// Stores the first set bit index of bitfield. bitfield contains
    /// nbits bits. Returns Some(index) if a set bit is found. Otherwise
    /// returns None.
    pub fn get_first_set_bit_index<F>(get_bit: F, nbits: usize) -> Option<usize>
    where
        F: Fn(usize) -> bool,
    {
        for i in 0..nbits {
            if get_bit(i) {
                return Some(i);
            }
        }
        None
    }

    /// Appends at most n set bit indices of bitfield to out. bitfield
    /// contains nbits bits. Returns the appended indices and the number
    /// of appended bit indexes.
    pub fn get_first_n_set_bit_indices<F>(
        mut out: Vec<usize>,
        n: usize,
        get_bit: F,
        nbits: usize,
    ) -> (Vec<usize>, usize)
    where
        F: Fn(usize) -> bool,
    {
        if n == 0 {
            return (out, 0);
        }
        let mut count = 0;
        for i in 0..nbits {
            if get_bit(i) {
                out.push(i);
                count += 1;
                if count == n {
                    break;
                }
            }
        }
        (out, count)
    }

    /// Copies src into dst. bitfield contains nbits bits. The last byte
    /// is masked with last_byteMask(nbits). Returns true if any bit was
    /// set in the copied result.
    pub fn copy_bitfield(dst: &mut [u8], src: &[u8], nbits: usize) -> bool {
        let mut bits = 0u8;
        let len = (nbits + 7) / 8;
        for i in 0..len - 1 {
            dst[i] = src[i];
            bits |= dst[i];
        }
        dst[len - 1] = src[len - 1] & last_byte_mask(nbits);
        bits |= dst[len - 1];
        bits != 0
    }
}

