//! Piece module - represents a piece of a downloaded file.

use std::cell::RefCell;
use std::rc::Rc;
use crate::bitfield_man::BitfieldMan;
use crate::disk_adaptor::DiskAdaptor;
use crate::message_digest::MessageDigest;
use crate::wr_disk_cache::{DataCell, WrDiskCache, WrDiskCacheEntry};

/// A piece of a download, composed of blocks.
pub struct Piece {
    index: i64,
    length: i64,
    block_length: i64,
    bitfield_man: BitfieldMan,
    used: bool,
    used_by_segment: bool,
    hash_type: Option<String>,
    digest: Vec<u8>,
    next_begin: i64,
    mdctx: Option<MessageDigest>,
    users: Vec<i64>,
    wr_cache: Option<Rc<RefCell<WrDiskCacheEntry>>>,
}

impl std::fmt::Debug for Piece {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Piece")
            .field("index", &self.index)
            .field("length", &self.length)
            .field("block_length", &self.block_length)
            .field("used", &self.used)
            .field("used_by_segment", &self.used_by_segment)
            .finish()
    }
}

impl Piece {
    pub fn new(index: i64, length: i64) -> Self {
        Self::with_block_length(index, length, 16 * 1024)
    }

    pub fn with_block_length(index: i64, length: i64, block_length: i32) -> Self {
        let bitfield_man = BitfieldMan::new(block_length as i64, length);
        Self {
            index,
            length,
            block_length: block_length as i64,
            bitfield_man,
            used: false,
            used_by_segment: false,
            hash_type: None,
            digest: Vec::new(),
            next_begin: 0,
            mdctx: None,
            users: Vec::new(),
            wr_cache: None,
        }
    }

    pub fn get_index(&self) -> i64 {
        self.index
    }

    pub fn get_length(&self) -> i64 {
        self.length
    }

    pub fn count_block(&self) -> i64 {
        self.bitfield_man.count_block() as i64
    }

    /// Returns the number of blocks that are still missing, i.e. not yet
    /// downloaded.
    ///
    /// Mirrors the C++ `Piece::countMissingBlock`.
    pub fn count_missing_block(&self) -> i64 {
        self.bitfield_man.count_missing_block() as i64
    }

    /// Returns the number of blocks that have been downloaded successfully.
    ///
    /// Mirrors the C++ `Piece::countCompleteBlock`.
    pub fn count_complete_block(&self) -> i64 {
        self.bitfield_man.count_seen() as i64
    }

    /// Returns up to `num` missing-and-unused block indices and marks them
    /// used.
    ///
    /// Mirrors the C++ `Piece::getMissingUnusedBlockIndex(std::vector<size_t>&,
    /// size_t)`, which sets the use bit for every index it returns so that a
    /// subsequent call does not hand out the same block again.
    pub fn take_missing_unused_block_indices(&mut self, num: usize) -> Vec<i64> {
        let indices = self.bitfield_man.get_first_n_missing_unused_index(num);
        for &index in &indices {
            self.bitfield_man.set_use_bit(index);
        }
        indices.into_iter().map(|i| i as i64).collect()
    }

    /// Returns the indices of every missing block, regardless of use state.
    ///
    /// Mirrors the C++ `Piece::getAllMissingBlockIndexes` used by the end-game
    /// request path, without marking any block used.
    pub fn get_all_missing_block_indices(&self) -> Vec<i64> {
        (0..self.count_block())
            .filter(|&index| !self.has_block(index))
            .collect()
    }

    pub fn get_block_length(&self) -> i64 {
        self.block_length
    }

    pub fn complete_block(&mut self, index: i64) {
        self.bitfield_man.set_bit(index as usize);
        self.bitfield_man.unset_use_bit(index as usize);
    }

    pub fn has_block(&self, index: i64) -> bool {
        self.bitfield_man.is_bit_set(index as usize)
    }

    pub fn piece_complete(&self) -> bool {
        self.bitfield_man.is_all_bit_set()
    }

    pub fn get_completed_length(&self) -> i64 {
        self.bitfield_man.get_completed_length()
    }

    pub fn get_used(&self) -> bool {
        !self.users.is_empty()
    }

    pub fn used_by(&self, cuid: i64) -> bool {
        self.users.contains(&cuid)
    }

    pub fn add_user(&mut self, cuid: i64) {
        if !self.users.contains(&cuid) {
            self.users.push(cuid);
        }
    }

    pub fn remove_user(&mut self, cuid: i64) {
        self.users.retain(|&u| u != cuid);
    }

    pub fn set_hash_type(&mut self, hash_type: &str) {
        self.hash_type = Some(hash_type.to_string());
    }

    pub fn update_hash(&mut self, offset: i64, data: &[u8]) -> bool {
        let hash_type = match &self.hash_type {
            Some(ht) if !ht.is_empty() => ht.clone(),
            _ => return false,
        };
        if offset == self.next_begin
            && self.next_begin + data.len() as i64 <= self.length
        {
            if self.mdctx.is_none() {
                self.mdctx = MessageDigest::create(&hash_type);
            }
            if let Some(ref mut mdctx) = self.mdctx {
                mdctx.update(data);
            }
            self.next_begin += data.len() as i64;
            true
        } else {
            false
        }
    }

    pub fn is_hash_calculated(&self) -> bool {
        self.mdctx.is_some() && self.next_begin == self.length
    }

    pub fn get_digest(&mut self) -> Vec<u8> {
        if let Some(mdctx) = self.mdctx.take() {
            let digest = mdctx.digest();
            self.next_begin = 0;
            digest
        } else {
            Vec::new()
        }
    }

    /// Discards the hash context and resets the hash progress counter.
    ///
    /// Mirrors the C++ `Piece::destroyHashContext`. Called from
    /// `Segment::clear_piece` / `PiecedSegment::clear_piece` so that a
    /// cleared piece can be re-hashed from offset zero on a subsequent
    /// download attempt.
    pub fn destroy_hash_context(&mut self) {
        self.mdctx = None;
        self.next_begin = 0;
    }

    pub fn get_missing_unused_block_index(&self) -> Option<i64> {
        self.bitfield_man.get_first_missing_unused_index().map(|i| i as i64)
    }

    pub fn is_block_used(&self, index: i64) -> bool {
        self.bitfield_man.is_use_bit_set(index as usize)
    }

    /// Mirrors the C++ `Piece::cancelBlock`: clears the "used" bit so the
    /// block can be requested again.
    pub fn cancel_block(&mut self, index: i64) {
        self.bitfield_man.unset_use_bit(index as usize);
    }

    /// Marks the block at `index` as used (i.e. in flight).
    ///
    /// The C++ `Piece::getMissingUnusedBlockIndex(size_t&)` marks the block it
    /// returns as used via `setUseBit`; this migration keeps
    /// [`Piece::get_missing_unused_block_index`] as a pure query (the
    /// [`BitfieldMan`] has no interior mutability), so callers that need the
    /// marking side effect use this method explicitly.
    pub fn set_block_used(&mut self, index: i64) {
        self.bitfield_man.set_use_bit(index as usize);
    }

    pub fn get_missing_unused_block_indices(&self, num: usize) -> Vec<i64> {
        self.bitfield_man
            .get_first_n_missing_unused_index(num)
            .into_iter()
            .map(|i| i as i64)
            .collect()
    }

    pub fn reconfigure(&mut self, length: i64) {
        self.length = length;
        let max_block_length = i32::MAX as i64;
        self.bitfield_man = BitfieldMan::new(max_block_length, length);
    }

    pub fn set_all_block(&mut self) {
        self.bitfield_man.set_all_bit();
    }

    pub fn clear_all_block(&mut self) {
        self.bitfield_man.clear_all_bit();
        self.bitfield_man.clear_all_use_bit();
    }

    pub fn to_string_repr(&self) -> String {
        format!("piece: index={}, length={}", self.index, self.length)
    }

    pub fn get_used_by_segment(&self) -> bool {
        self.used_by_segment
    }

    pub fn set_used_by_segment(&mut self, used: bool) {
        self.used_by_segment = used;
    }

    /// Creates a write cache entry for this piece and registers it in
    /// `disk_cache`. Port of C++ `Piece::initWrCache`.
    pub fn init_wr_cache(
        &mut self,
        disk_cache: &mut WrDiskCache,
        disk_adaptor: Rc<RefCell<dyn DiskAdaptor>>,
    ) {
        let entry = Rc::new(RefCell::new(WrDiskCacheEntry::new(disk_adaptor)));
        disk_cache.add(Rc::clone(&entry));
        self.wr_cache = Some(entry);
    }

    /// Port of C++ `Piece::updateWrCache` (5-arg overload: capacity == len).
    pub fn update_wr_cache(
        &mut self,
        disk_cache: &mut WrDiskCache,
        data: &[u8],
        offset: usize,
        len: usize,
        goff: i64,
    ) {
        self.update_wr_cache_with_capacity(disk_cache, data, offset, len, len, goff);
    }

    /// Port of C++ `Piece::updateWrCache` (6-arg overload).
    pub fn update_wr_cache_with_capacity(
        &mut self,
        disk_cache: &mut WrDiskCache,
        data: &[u8],
        offset: usize,
        len: usize,
        capacity: usize,
        goff: i64,
    ) {
        let entry = match self.wr_cache.as_ref() {
            Some(e) => Rc::clone(e),
            None => return,
        };
        let cell = Rc::new(RefCell::new(DataCell {
            goff,
            data: data.to_vec(),
            offset,
            len,
            capacity,
        }));
        entry.borrow_mut().cache_data(Rc::clone(&cell));
        disk_cache.update(&entry, len as isize);
    }

    /// Port of C++ `Piece::appendWrCache`. Returns the number of bytes
    /// appended to the write cache.
    pub fn append_wr_cache(
        &mut self,
        disk_cache: &mut WrDiskCache,
        goff: i64,
        data: &[u8],
    ) -> usize {
        let entry = match self.wr_cache.as_ref() {
            Some(e) => Rc::clone(e),
            None => return 0,
        };
        let delta = entry.borrow_mut().append(goff, data);
        if delta > 0 {
            disk_cache.update(&entry, delta as isize);
        }
        delta
    }

    /// Port of C++ `Piece::flushWrCache`.
    pub fn flush_wr_cache(&mut self, disk_cache: &mut WrDiskCache) {
        let entry = match self.wr_cache.as_ref() {
            Some(e) => Rc::clone(e),
            None => return,
        };
        let size = entry.borrow().get_size() as isize;
        disk_cache.update(&entry, -size);
        entry.borrow_mut().write_to_disk();
    }

    /// Port of C++ `Piece::clearWrCache`.
    pub fn clear_wr_cache(&mut self, disk_cache: &mut WrDiskCache) {
        let entry = match self.wr_cache.as_ref() {
            Some(e) => Rc::clone(e),
            None => return,
        };
        let size = entry.borrow().get_size() as isize;
        disk_cache.update(&entry, -size);
        entry.borrow_mut().clear();
    }

    /// Port of C++ `Piece::releaseWrCache`.
    pub fn release_wr_cache(&mut self, disk_cache: &mut WrDiskCache) {
        if let Some(entry) = self.wr_cache.as_ref() {
            disk_cache.remove(entry);
            self.wr_cache = None;
        }
    }

    /// Returns the write cache entry, if any.
    pub fn get_wr_disk_cache_entry(&self) -> Option<Rc<RefCell<WrDiskCacheEntry>>> {
        self.wr_cache.as_ref().map(Rc::clone)
    }

    /// Port of C++ `Piece::getDigestWithWrCache`: computes the digest over
    /// the full piece length, substituting cached cells for on-disk data.
    pub fn get_digest_with_wr_cache(
        &self,
        piece_length: i64,
        adaptor: &Rc<RefCell<dyn DiskAdaptor>>,
    ) -> Vec<u8> {
        let hash_type = self.hash_type.clone().unwrap_or_default();
        let mut mdctx = MessageDigest::create(&hash_type).expect("unsupported hash type");
        let start = self.index * piece_length;
        let mut goff = start;
        if let Some(ref wr_cache) = self.wr_cache {
            let cells: Vec<Rc<RefCell<DataCell>>> = wr_cache.borrow().get_data_set().to_vec();
            for d in cells {
                let (d_goff, d_offset, d_len, d_data) = {
                    let c = d.borrow();
                    (c.goff, c.offset, c.len, c.data.clone())
                };
                if goff < d_goff {
                    update_hash_with_read(&mut mdctx, adaptor, goff, (d_goff - goff) as usize);
                }
                mdctx.update(&d_data[d_offset..d_offset + d_len]);
                goff = d_goff + d_len as i64;
            }
            update_hash_with_read(&mut mdctx, adaptor, goff, (start + self.length - goff) as usize);
        } else {
            update_hash_with_read(&mut mdctx, adaptor, goff, self.length as usize);
        }
        mdctx.digest()
    }
}

/// Port of the anonymous-namespace helper in C++ `Piece.cc`: feeds
/// `adaptor->readData` chunks of up to 4 KiB into `mdctx`.
fn update_hash_with_read(
    mdctx: &mut MessageDigest,
    adaptor: &Rc<RefCell<dyn DiskAdaptor>>,
    offset: i64,
    len: usize,
) {
    const BUF_SIZE: usize = 4 * 1024;
    let mut offset = offset;
    let mut remaining = len;
    while remaining > 0 {
        let chunk = std::cmp::min(remaining, BUF_SIZE);
        let mut buf = vec![0u8; chunk];
        let nread = adaptor.borrow_mut().read_data(&mut buf, offset).unwrap_or(0);
        if nread == 0 {
            // C++ throws on a short read here; stop at EOF instead.
            break;
        }
        mdctx.update(&buf[..nread]);
        offset += nread as i64;
        remaining -= nread;
    }
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl Eq for Piece {}

impl PartialOrd for Piece {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.index.cmp(&other.index))
    }
}

impl Ord for Piece {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.index.cmp(&other.index)
    }
}