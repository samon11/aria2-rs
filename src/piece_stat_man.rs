//! PieceStatMan module - manages piece statistics.

use crate::bitfield::bitfield as bf;

/// Manages statistics about piece download progress.
pub struct PieceStatMan {
    num_pieces: usize,
    counts: Vec<i32>,
    order: Vec<usize>,
}

impl PieceStatMan {
    pub fn new(num_pieces: usize, _allow_same_count: bool) -> Self {
        Self {
            num_pieces,
            counts: vec![0; num_pieces],
            order: (0..num_pieces).collect(),
        }
    }

    pub fn add_piece_stats_index(&mut self, index: usize) {
        if index < self.counts.len() {
            inc(&mut self.counts[index]);
        }
    }

    pub fn add_piece_stats_bitfield(&mut self, bitfield: &[u8], bitfield_length: usize) {
        let nbits = self.counts.len();
        for i in 0..nbits {
            if bf::test(bitfield, nbits, i) {
                inc(&mut self.counts[i]);
            }
        }
    }

    pub fn update_piece_stats(&mut self, new_bitfield: &[u8], new_bitfield_length: usize, old_bitfield: &[u8]) {
        let nbits = self.counts.len();
        for i in 0..nbits {
            let in_new = bf::test(new_bitfield, nbits, i);
            let in_old = bf::test(old_bitfield, nbits, i);
            if in_new {
                if !in_old {
                    inc(&mut self.counts[i]);
                }
            } else if in_old {
                sub(&mut self.counts[i]);
            }
        }
    }

    pub fn subtract_piece_stats(&mut self, new_bitfield: &[u8], new_bitfield_length: usize) {
        let nbits = self.counts.len();
        for i in 0..nbits {
            if bf::test(new_bitfield, nbits, i) {
                sub(&mut self.counts[i]);
            }
        }
    }

    pub fn get_order(&self) -> &[usize] {
        &self.order
    }

    pub fn get_counts(&self) -> &[i32] {
        &self.counts
    }
}

fn inc(x: &mut i32) {
    if *x < i32::MAX {
        *x += 1;
    }
}

fn sub(x: &mut i32) {
    if *x > 0 {
        *x -= 1;
    }
}