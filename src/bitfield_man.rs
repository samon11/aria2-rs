//! Bitfield manager for tracking piece availability.
//!
//! Migrates aria2's BitfieldMan (aria2-src/src/BitfieldMan.{h,cc}).
//! Uses MSB-first bit ordering: bit 0 of a byte is the most significant bit (0x80).

use crate::bitfield::bitfield as bf;

/// Range struct for sparse/geom missing unused index algorithms.
#[derive(Debug, Clone, Copy)]
struct Range {
    start_index: usize,
    end_index: usize,
}

impl Range {
    fn new(start_index: usize, end_index: usize) -> Self {
        Self { start_index, end_index }
    }

    fn size(&self) -> usize {
        self.end_index - self.start_index
    }

    fn mid_index(&self) -> usize {
        (self.end_index - self.start_index) / 2 + self.start_index
    }
}

impl PartialEq for Range {
    fn eq(&self, other: &Self) -> bool {
        self.size() == other.size()
    }
}

impl Eq for Range {}

impl PartialOrd for Range {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Range {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.size().cmp(&other.size())
    }
}

/// Set (or clear) bit `index` in `bitfield`. MSB-first ordering within each
/// byte. Returns false if `index` is out of range.
fn set_bit_internal(bitfield: &mut Vec<u8>, num_piece: usize, index: usize, on: bool) -> bool {
    if num_piece <= index {
        return false;
    }
    let mask = 128u8 >> (index % 8);
    if on {
        bitfield[index / 8] |= mask;
    } else {
        bitfield[index / 8] &= !mask;
    }
    true
}

#[derive(Debug)]
pub struct BitfieldMan {
    block_length: i64,
    total_length: i64,
    num_piece: usize,
    bitfield_length: usize,
    bitfield: Vec<u8>,
    use_bitfield: Vec<u8>,
    filter_bitfield: Option<Vec<u8>>,
    filter_enabled: bool,
    cached_num_missing_block: usize,
    cached_num_filtered_block: usize,
    cached_filtered_total_length: i64,
    cached_completed_length: i64,
    cached_filtered_completed_length: i64,
}

impl BitfieldMan {
    pub fn new(block_length: i64, total_length: i64) -> Self {
        let num_piece = if block_length > 0 && total_length > 0 {
            ((total_length + block_length - 1) / block_length) as usize
        } else {
            0
        };
        let bitfield_length = if num_piece > 0 {
            num_piece / 8 + if num_piece % 8 != 0 { 1 } else { 0 }
        } else {
            0
        };
        let mut me = Self {
            block_length,
            total_length,
            num_piece,
            bitfield_length,
            bitfield: vec![0u8; bitfield_length],
            use_bitfield: vec![0u8; bitfield_length],
            filter_bitfield: None,
            filter_enabled: false,
            cached_num_missing_block: 0,
            cached_num_filtered_block: 0,
            cached_filtered_total_length: 0,
            cached_completed_length: 0,
            cached_filtered_completed_length: 0,
        };
        if block_length > 0 && total_length > 0 {
            me.update_cache();
        }
        me
    }

    fn get_last_block_length(&self) -> i64 {
        if self.num_piece == 0 {
            0
        } else {
            self.total_length - self.block_length * (self.num_piece as i64 - 1)
        }
    }

    pub fn get_block_length(&self) -> i64 {
        self.block_length
    }

    pub fn get_block_length_at(&self, index: usize) -> i64 {
        if self.num_piece == 0 {
            return 0;
        }
        if index == self.num_piece - 1 {
            self.get_last_block_length()
        } else if (index as i64) < self.num_piece as i64 - 1 {
            self.block_length
        } else {
            0
        }
    }

    pub fn num_piece(&self) -> usize {
        self.num_piece
    }

    pub fn count_block(&self) -> usize {
        self.num_piece
    }

    pub fn set_bit(&mut self, index: usize) -> bool {
        let result = set_bit_internal(&mut self.bitfield, self.num_piece, index, true);
        self.update_cache();
        result
    }

    pub fn unset_bit(&mut self, index: usize) -> bool {
        let result = set_bit_internal(&mut self.bitfield, self.num_piece, index, false);
        self.update_cache();
        result
    }

    pub fn is_bit_set(&self, index: usize) -> bool {
        if index >= self.num_piece {
            return false;
        }
        bf::test(&self.bitfield, self.num_piece, index)
    }

    pub fn set_use_bit(&mut self, index: usize) -> bool {
        set_bit_internal(&mut self.use_bitfield, self.num_piece, index, true)
    }

    pub fn unset_use_bit(&mut self, index: usize) -> bool {
        set_bit_internal(&mut self.use_bitfield, self.num_piece, index, false)
    }

    pub fn is_use_bit_set(&self, index: usize) -> bool {
        if index >= self.num_piece {
            return false;
        }
        bf::test(&self.use_bitfield, self.num_piece, index)
    }

    pub fn is_all_bit_set(&self) -> bool {
        test_all_bit_set(&self.bitfield, self.bitfield_length, self.num_piece)
    }

    pub fn is_all_seen(&self) -> bool {
        self.is_all_bit_set()
    }

    pub fn is_done(&self) -> bool {
        self.is_all_bit_set()
    }

    pub fn count_seen(&self) -> usize {
        bf::count_set_bit(&self.bitfield, self.num_piece)
    }

    pub fn exist(&self, index: usize) -> bool {
        self.is_bit_set(index)
    }

    pub fn count_missing_block(&self) -> usize {
        self.cached_num_missing_block
    }

    fn count_missing_block_now(&self) -> usize {
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                let filtered_count = bf::count_set_bit(filter, self.num_piece);
                let mut and_result = vec![0u8; self.bitfield_length];
                for i in 0..self.bitfield_length {
                    and_result[i] = self.bitfield[i] & filter[i];
                }
                let completed_in_filter = bf::count_set_bit_slow(|i| and_result[i], self.num_piece);
                filtered_count - completed_in_filter
            } else {
                0
            }
        } else {
            self.num_piece - bf::count_set_bit(&self.bitfield, self.num_piece)
        }
    }

    pub fn count_filtered_block(&self) -> usize {
        self.cached_num_filtered_block
    }

    fn count_filtered_block_now(&self) -> usize {
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                bf::count_set_bit(filter, self.num_piece)
            } else {
                0
            }
        } else {
            0
        }
    }

    pub fn get_completed_length(&self) -> i64 {
        self.cached_completed_length
    }

    /// Port of C++ `BitfieldMan::getTotalLength`.
    pub fn get_total_length(&self) -> i64 {
        self.total_length
    }

    /// Port of C++ `BitfieldMan::getFilteredCompletedLength`.
    pub fn get_filtered_completed_length(&self) -> i64 {
        self.cached_filtered_completed_length
    }

    /// Port of C++ `BitfieldMan::isFilterEnabled`.
    pub fn is_filter_enabled(&self) -> bool {
        self.filter_enabled
    }

    /// Port of C++ `BitfieldMan::hasMissingPiece`.
    ///
    /// `peer_bitfield` is the peer's bitfield as raw bytes (MSB-first) and
    /// must have the same length as this bitfield. The C++ original throws
    /// `DlRetryEx` on a length mismatch; this port returns false instead.
    pub fn has_missing_piece(&self, peer_bitfield: &[u8]) -> bool {
        if self.is_all_bit_set() {
            return false;
        }
        if peer_bitfield.len() != self.bitfield_length {
            return false;
        }
        (0..self.bitfield_length)
            .any(|i| peer_bitfield[i] & !self.bitfield[i] != 0)
    }

    fn compute_completed_length(&self, bitfield: &[u8]) -> i64 {
        let nbits = self.num_piece;
        if nbits == 0 {
            return 0;
        }
        let completed_blocks = bf::count_set_bit(bitfield, nbits);
        if completed_blocks == 0 {
            0
        } else if bf::test(bitfield, nbits, nbits - 1) {
            ((completed_blocks as i64) - 1) * self.block_length + self.get_last_block_length()
        } else {
            (completed_blocks as i64) * self.block_length
        }
    }

    fn get_completed_length_internal(&self, use_filter: bool) -> i64 {
        if use_filter && self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                let mut and_result = vec![0u8; self.bitfield_length];
                for i in 0..self.bitfield_length {
                    and_result[i] = self.bitfield[i] & filter[i];
                }
                return self.compute_completed_length(&and_result);
            }
            0
        } else {
            self.compute_completed_length(&self.bitfield)
        }
    }

    pub fn get_first_missing_unused_index(&self) -> Option<usize> {
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                // ~bitfield & ~useBitfield & filterBitfield
                let combined: Vec<u8> = (0..self.bitfield_length)
                    .map(|i| !self.bitfield[i] & !self.use_bitfield[i] & filter[i])
                    .collect();
                return bf::get_first_set_bit_index(
                    |i| bf::test(&combined, self.num_piece, i),
                    self.num_piece,
                );
            }
            None
        } else {
            // ~bitfield & ~useBitfield
            bf::get_first_set_bit_index(
                |i| {
                    let byte = i / 8;
                    let mask = 128u8 >> (i % 8);
                    byte < self.bitfield_length
                        && (self.bitfield[byte] & mask) == 0
                        && (self.use_bitfield[byte] & mask) == 0
                },
                self.num_piece,
            )
        }
    }

    pub fn get_first_missing_index(&self) -> Option<usize> {
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                // ~bitfield & filterBitfield
                let combined: Vec<u8> = (0..self.bitfield_length)
                    .map(|i| !self.bitfield[i] & filter[i])
                    .collect();
                return bf::get_first_set_bit_index(
                    |i| bf::test(&combined, self.num_piece, i),
                    self.num_piece,
                );
            }
            None
        } else {
            // ~bitfield
            bf::get_first_set_bit_index(
                |i| {
                    let byte = i / 8;
                    let mask = 128u8 >> (i % 8);
                    byte < self.bitfield_length && (self.bitfield[byte] & mask) == 0
                },
                self.num_piece,
            )
        }
    }

    pub fn get_first_n_missing_unused_index(&self, n: usize) -> Vec<usize> {
        let mut out = Vec::new();
        if n == 0 || self.num_piece == 0 {
            return out;
        }
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                let combined: Vec<u8> = (0..self.bitfield_length)
                    .map(|i| !self.bitfield[i] & !self.use_bitfield[i] & filter[i])
                    .collect();
                let (result, _) = bf::get_first_n_set_bit_indices(
                    out,
                    n,
                    |i| bf::test(&combined, self.num_piece, i),
                    self.num_piece,
                );
                return result;
            }
            return out;
        }
        let (result, _) = bf::get_first_n_set_bit_indices(
            out,
            n,
            |i| {
                let byte = i / 8;
                let mask = 128u8 >> (i % 8);
                byte < self.bitfield_length
                    && (self.bitfield[byte] & mask) == 0
                    && (self.use_bitfield[byte] & mask) == 0
            },
            self.num_piece,
        );
        result
    }

    pub fn add_filter(&mut self, offset: usize, length: usize) {
        self.ensure_filter_bitfield();
        if length > 0 {
            let start_block = (offset / self.block_length as usize) as i64;
            let end_block = ((offset as i64 + length as i64 - 1) / self.block_length) as i64;
            let mut i = start_block;
            while i <= end_block && (i as usize) < self.num_piece {
                self.set_filter_bit(i as usize);
                i += 1;
            }
        }
        self.update_cache();
    }

    pub fn add_not_filter(&mut self, offset: usize, length: usize) {
        self.ensure_filter_bitfield();
        if length > 0 && self.num_piece > 0 {
            let start_block = if self.block_length > 0 {
                (offset / self.block_length as usize) as i64
            } else {
                0
            };
            let start_block = if start_block >= self.num_piece as i64 {
                self.num_piece as i64
            } else {
                start_block
            };
            let end_block = if self.block_length > 0 {
                ((offset as i64 + length as i64 - 1) / self.block_length) as i64
            } else {
                0
            };
            for i in 0..start_block {
                self.set_filter_bit(i as usize);
            }
            let mut i = end_block + 1;
            while i < self.num_piece as i64 {
                self.set_filter_bit(i as usize);
                i += 1;
            }
        }
        self.update_cache();
    }

    fn set_filter_bit(&mut self, index: usize) -> bool {
        if let Some(ref mut filter) = self.filter_bitfield {
            return set_bit_internal(filter, self.num_piece, index, true);
        }
        false
    }

    fn ensure_filter_bitfield(&mut self) {
        if self.filter_bitfield.is_none() {
            self.filter_bitfield = Some(vec![0u8; self.bitfield_length]);
        }
    }

    pub fn enable_filter(&mut self) {
        self.ensure_filter_bitfield();
        self.filter_enabled = true;
        self.update_cache();
    }

    pub fn disable_filter(&mut self) {
        self.filter_enabled = false;
        self.update_cache();
    }

    pub fn clear_filter(&mut self) {
        self.filter_bitfield = None;
        self.filter_enabled = false;
        self.update_cache();
    }

    pub fn is_filtered_all_bit_set(&self) -> bool {
        if self.filter_enabled {
            if let Some(ref filter) = self.filter_bitfield {
                for i in 0..self.bitfield_length {
                    if (self.bitfield[i] & filter[i]) != filter[i] {
                        return false;
                    }
                }
                return true;
            }
            false
        } else {
            self.is_all_bit_set()
        }
    }

    pub fn is_all_filter_bit_set(&self) -> bool {
        if let Some(ref filter) = self.filter_bitfield {
            test_all_bit_set(filter, self.bitfield_length, self.num_piece)
        } else {
            false
        }
    }

    pub fn is_filter_bit_set(&self, index: usize) -> bool {
        if let Some(ref filter) = self.filter_bitfield {
            bf::test(filter, self.num_piece, index)
        } else {
            false
        }
    }

    pub fn get_filtered_total_length(&self) -> i64 {
        self.cached_filtered_total_length
    }

    fn get_filtered_total_length_now(&self) -> i64 {
        if let Some(ref filter) = self.filter_bitfield {
            let filtered_blocks = bf::count_set_bit(filter, self.num_piece);
            if filtered_blocks == 0 {
                return 0;
            }
            if self.num_piece > 0 && bf::test(filter, self.num_piece, self.num_piece - 1) {
                ((filtered_blocks as i64) - 1) * self.block_length + self.get_last_block_length()
            } else {
                (filtered_blocks as i64) * self.block_length
            }
        } else {
            0
        }
    }

    pub fn clear_all_bit(&mut self) {
        for b in self.bitfield.iter_mut() {
            *b = 0;
        }
        self.update_cache();
    }

    pub fn set_all_bit(&mut self) {
        for i in 0..self.num_piece {
            set_bit_internal(&mut self.bitfield, self.num_piece, i, true);
        }
        self.update_cache();
    }

    pub fn clear_all_use_bit(&mut self) {
        for b in self.use_bitfield.iter_mut() {
            *b = 0;
        }
        self.update_cache();
    }

    pub fn set_all_use_bit(&mut self) {
        for i in 0..self.num_piece {
            set_bit_internal(&mut self.use_bitfield, self.num_piece, i, true);
        }
    }

    pub fn set_bit_range(&mut self, start_index: usize, end_index: usize) {
        for i in start_index..=end_index {
            self.set_bit(i);
        }
        self.update_cache();
    }

    pub fn unset_bit_range(&mut self, start_index: usize, end_index: usize) {
        for i in start_index..=end_index {
            self.unset_bit(i);
        }
        self.update_cache();
    }

    pub fn is_bit_set_offset_range(&self, offset: i64, length: i64) -> bool {
        if length <= 0 {
            return false;
        }
        if self.total_length <= offset {
            return false;
        }
        let mut length = length;
        if self.total_length < offset + length {
            length = self.total_length - offset;
        }
        let start_block = (offset / self.block_length) as usize;
        let end_block = ((offset + length - 1) / self.block_length) as usize;
        for i in start_block..=end_block {
            if !self.is_bit_set(i) {
                return false;
            }
        }
        true
    }

    pub fn get_offset_completed_length(&self, offset: i64, length: i64) -> i64 {
        let mut res: i64 = 0;
        if length == 0 || self.total_length <= offset {
            return 0;
        }
        let mut length = length;
        if self.total_length < offset + length {
            length = self.total_length - offset;
        }
        let start = (offset / self.block_length) as usize;
        let end = ((offset + length - 1) / self.block_length) as usize;
        if start == end {
            if self.is_bit_set(start) {
                res = length;
            }
        } else {
            if self.is_bit_set(start) {
                res += (start as i64 + 1) * self.block_length - offset;
            }
            for i in (start + 1)..end {
                if self.is_bit_set(i) {
                    res += self.block_length;
                }
            }
            if self.is_bit_set(end) {
                res += offset + length - (end as i64) * self.block_length;
            }
        }
        res
    }

    pub fn get_missing_unused_length(&self, starting_index: usize) -> i64 {
        if self.num_piece <= starting_index {
            return 0;
        }
        let mut length: i64 = 0;
        for i in starting_index..self.num_piece {
            if self.is_bit_set(i) || self.is_use_bit_set(i) {
                break;
            }
            length += self.get_block_length_at(i);
        }
        length
    }

    pub fn get_filter_bitfield(&self) -> &[u8] {
        if let Some(ref filter) = self.filter_bitfield {
            filter
        } else {
            &[]
        }
    }

    pub fn get_all_missing_indexes(&self, peer_bf: Option<&BitfieldMan>) -> Vec<u8> {
        let mut misbitfield = vec![0u8; self.bitfield_length];
        if self.num_piece == 0 {
            return misbitfield;
        }
        if let Some(peer) = peer_bf {
            if self.bitfield_length != peer.bitfield_length {
                return misbitfield;
            }
            if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    for i in 0..self.bitfield_length {
                        misbitfield[i] = !self.bitfield[i] & peer.bitfield[i] & filter[i];
                    }
                }
            } else {
                for i in 0..self.bitfield_length {
                    misbitfield[i] = !self.bitfield[i] & peer.bitfield[i];
                }
            }
        } else {
            if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    for i in 0..self.bitfield_length {
                        misbitfield[i] = !self.bitfield[i] & filter[i];
                    }
                }
            } else {
                for i in 0..self.bitfield_length {
                    misbitfield[i] = !self.bitfield[i];
                }
            }
        }
        // Mask the last byte
        if self.bitfield_length > 0 {
            let last = self.bitfield_length - 1;
            misbitfield[last] &= bf::last_byte_mask(self.num_piece);
        }
        misbitfield
    }

    pub fn get_all_missing_unused_indexes(&self, peer_bf: Option<&BitfieldMan>) -> Vec<u8> {
        let mut misbitfield = vec![0u8; self.bitfield_length];
        if self.num_piece == 0 {
            return misbitfield;
        }
        if let Some(peer) = peer_bf {
            if self.bitfield_length != peer.bitfield_length {
                return misbitfield;
            }
            if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    for i in 0..self.bitfield_length {
                        misbitfield[i] = !self.bitfield[i] & !self.use_bitfield[i] & peer.bitfield[i] & filter[i];
                    }
                }
            } else {
                for i in 0..self.bitfield_length {
                    misbitfield[i] = !self.bitfield[i] & !self.use_bitfield[i] & peer.bitfield[i];
                }
            }
        } else {
            if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    for i in 0..self.bitfield_length {
                        misbitfield[i] = !self.bitfield[i] & !self.use_bitfield[i] & filter[i];
                    }
                }
            } else {
                for i in 0..self.bitfield_length {
                    misbitfield[i] = !self.bitfield[i] & !self.use_bitfield[i];
                }
            }
        }
        if self.bitfield_length > 0 {
            let last = self.bitfield_length - 1;
            misbitfield[last] &= bf::last_byte_mask(self.num_piece);
        }
        misbitfield
    }

    fn get_sparse_missing_unused_index_internal(
        &self,
        min_split_size: i64,
        bitfield: &[u8],
        use_bitfield: &[u8],
        block_length: i64,
        blocks: usize,
    ) -> Option<usize> {
        if blocks == 0 {
            return None;
        }
        let mut max_range = Range::new(0, 0);
        let mut next_index = 0usize;
        while next_index < blocks {
            let start_index = get_start_index(next_index, bitfield, blocks);
            if start_index == blocks {
                break;
            }
            let end_index = get_end_index(start_index, bitfield, blocks);
            let mut current_range = Range::new(start_index, end_index);

            if current_range.start_index > 0 {
                if bf::test(use_bitfield, blocks, current_range.start_index - 1) {
                    current_range.start_index = current_range.mid_index();
                }
            }
            // If range is equal, choose a range where its startIndex-1 is set.
            if max_range < current_range
                || (max_range == current_range
                    && max_range.start_index > 0
                    && current_range.start_index > 0
                    && (!bf::test(bitfield, blocks, max_range.start_index - 1)
                        || bf::test(use_bitfield, blocks, max_range.start_index - 1))
                    && bf::test(bitfield, blocks, current_range.start_index - 1)
                    && !bf::test(use_bitfield, blocks, current_range.start_index - 1))
            {
                max_range = current_range;
            }
            next_index = current_range.end_index;
        }
        if max_range.size() > 0 {
            if max_range.start_index == 0 {
                Some(0)
            } else {
                if (!bf::test(use_bitfield, blocks, max_range.start_index - 1)
                    && bf::test(bitfield, blocks, max_range.start_index - 1))
                    || ((max_range.end_index - max_range.start_index) as i64 * block_length
                        >= min_split_size)
                {
                    Some(max_range.start_index)
                } else {
                    None
                }
            }
        } else {
            None
        }
    }

    pub fn get_sparse_missing_unused_index(
        &self,
        min_split_size: usize,
        ignore_bitfield: &[u8],
    ) -> Option<usize> {
        if self.num_piece == 0 {
            return None;
        }
        // Combine ignore_bitfield | bitfield | use_bitfield (and ~filter if enabled)
        let len = self.bitfield_length;
        let mut combined = vec![0u8; len];
        for i in 0..len {
            let ignore = if i < ignore_bitfield.len() { ignore_bitfield[i] } else { 0 };
            let base = ignore | self.bitfield[i] | self.use_bitfield[i];
            combined[i] = if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    base | !filter[i]
                } else {
                    base
                }
            } else {
                base
            };
        }
        self.get_sparse_missing_unused_index_internal(
            min_split_size as i64,
            &combined,
            &self.use_bitfield,
            self.block_length,
            self.num_piece,
        )
    }

    fn get_inorder_missing_unused_index_internal(
        &self,
        start_index: usize,
        last_index: usize,
        min_split_size: i64,
        bitfield: &[u8],
        use_bitfield: &[u8],
        block_length: i64,
        blocks: usize,
    ) -> Option<usize> {
        if blocks == 0 {
            return None;
        }
        // We always return first piece if it is available.
        if !bf::test(bitfield, blocks, start_index)
            && !bf::test(use_bitfield, blocks, start_index)
        {
            return Some(start_index);
        }
        let mut i = start_index + 1;
        while i < last_index {
            if !bf::test(bitfield, blocks, i) && !bf::test(use_bitfield, blocks, i) {
                // If previous piece has already been retrieved, we can download from this index.
                if !bf::test(use_bitfield, blocks, i - 1)
                    && bf::test(bitfield, blocks, i - 1)
                {
                    return Some(i);
                }
                // Check free space of minSplitSize.
                let mut j = i;
                while j < blocks {
                    if bf::test(bitfield, blocks, j) || bf::test(use_bitfield, blocks, j) {
                        break;
                    }
                    if (j - i + 1) as i64 * block_length >= min_split_size {
                        return Some(j);
                    }
                    j += 1;
                }
                i = j + 1;
            } else {
                i += 1;
            }
        }
        None
    }

    pub fn get_inorder_missing_unused_index(
        &self,
        min_split_size: usize,
        ignore_bitfield: &[u8],
    ) -> Option<usize> {
        if self.num_piece == 0 {
            return None;
        }
        let len = self.bitfield_length;
        let mut combined = vec![0u8; len];
        for i in 0..len {
            let ignore = if i < ignore_bitfield.len() { ignore_bitfield[i] } else { 0 };
            let base = ignore | self.bitfield[i] | self.use_bitfield[i];
            combined[i] = if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    base | !filter[i]
                } else {
                    base
                }
            } else {
                base
            };
        }
        self.get_inorder_missing_unused_index_internal(
            0,
            self.num_piece,
            min_split_size as i64,
            &combined,
            &self.use_bitfield,
            self.block_length,
            self.num_piece,
        )
    }

    fn get_geom_missing_unused_index_internal(
        &self,
        min_split_size: i64,
        bitfield: &[u8],
        use_bitfield: &[u8],
        block_length: i64,
        blocks: usize,
        base: f64,
        offset_index: usize,
    ) -> Option<usize> {
        if blocks == 0 {
            return None;
        }
        let mut start: f64 = 0.0;
        let mut end: f64 = 1.0;
        while (start + offset_index as f64) < blocks as f64 {
            let mut index = blocks;
            let eoi = std::cmp::min(blocks, (end + offset_index as f64) as usize);
            let mut i = (start + offset_index as f64) as usize;
            while i < eoi {
                if bf::test(use_bitfield, blocks, i) {
                    break;
                } else if !bf::test(bitfield, blocks, i) {
                    index = i;
                    break;
                }
                i += 1;
            }
            if index < blocks {
                return Some(index);
            } else {
                start = end;
                end *= base;
            }
        }
        self.get_sparse_missing_unused_index_internal(
            min_split_size,
            bitfield,
            use_bitfield,
            block_length,
            blocks,
        )
    }

    pub fn get_geom_missing_unused_index(
        &self,
        min_split_size: usize,
        ignore_bitfield: &[u8],
        base: i32,
        offset_index: usize,
    ) -> Option<usize> {
        if self.num_piece == 0 {
            return None;
        }
        let len = self.bitfield_length;
        let mut combined = vec![0u8; len];
        for i in 0..len {
            let ignore = if i < ignore_bitfield.len() { ignore_bitfield[i] } else { 0 };
            let base_byte = ignore | self.bitfield[i] | self.use_bitfield[i];
            combined[i] = if self.filter_enabled {
                if let Some(ref filter) = self.filter_bitfield {
                    base_byte | !filter[i]
                } else {
                    base_byte
                }
            } else {
                base_byte
            };
        }
        self.get_geom_missing_unused_index_internal(
            min_split_size as i64,
            &combined,
            &self.use_bitfield,
            self.block_length,
            self.num_piece,
            base as f64,
            offset_index,
        )
    }

    fn update_cache(&mut self) {
        self.cached_num_missing_block = self.count_missing_block_now();
        self.cached_num_filtered_block = self.count_filtered_block_now();
        self.cached_filtered_total_length = self.get_filtered_total_length_now();
        self.cached_completed_length = self.get_completed_length_internal(false);
        self.cached_filtered_completed_length = self.get_completed_length_internal(true);
    }
}

fn test_all_bit_set(bitfield: &[u8], length: usize, blocks: usize) -> bool {
    if length == 0 {
        return true;
    }
    for i in 0..length - 1 {
        if bitfield[i] != 0xff {
            return false;
        }
    }
    bitfield[length - 1] == bf::last_byte_mask(blocks)
}

fn get_start_index(index: usize, bitfield: &[u8], blocks: usize) -> usize {
    let mut index = index;
    while index < blocks && bf::test(bitfield, blocks, index) {
        index += 1;
    }
    if blocks <= index {
        blocks
    } else {
        index
    }
}

fn get_end_index(index: usize, bitfield: &[u8], blocks: usize) -> usize {
    let mut index = index;
    while index < blocks && !bf::test(bitfield, blocks, index) {
        index += 1;
    }
    index
}