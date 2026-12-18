//! Write-through disk cache.
//!
//! Migrated from aria2 `WrDiskCache.h` / `WrDiskCacheEntry.h` (and their `.cc`
//! files). A [`WrDiskCacheEntry`] accumulates [`DataCell`]s; a [`WrDiskCache`]
//! keeps entries under a size limit and force-flushes the oldest/largest entry
//! to disk when the limit is exceeded.

use std::cell::RefCell;
use std::rc::Rc;

use crate::disk_adaptor::DiskAdaptor;

/// A contiguous region of data cached for writing at global offset `goff`.
///
/// The cached payload is `data[offset .. offset + len]`. The buffer `data` is
/// required to be at least `offset + capacity` bytes long.
#[derive(Debug, Clone)]
pub struct DataCell {
    /// Where the data is going to be put in the DiskAdaptor.
    pub goff: i64,
    /// Buffer holding the data; the cached region is `[offset, offset + len)`.
    pub data: Vec<u8>,
    /// Start of the cached region within `data`.
    pub offset: usize,
    /// Number of cached bytes currently held.
    pub len: usize,
    /// Maximum number of bytes the cached region can hold.
    pub capacity: usize,
}

/// Builds a [`DataCell`] from `data`, mirroring the C++ test helper
/// `createDataCell(goff, data, offset)`.
pub fn create_data_cell(goff: i64, data: &[u8], offset: usize) -> Rc<RefCell<DataCell>> {
    let len = data.len() - offset;
    Rc::new(RefCell::new(DataCell {
        goff,
        data: data.to_vec(),
        offset,
        len,
        capacity: len,
    }))
}

/// A single cache entry: an ordered set of [`DataCell`]s plus bookkeeping used
/// by [`WrDiskCache`].
pub struct WrDiskCacheEntry {
    adaptor: Rc<RefCell<dyn DiskAdaptor>>,
    size_key: usize,
    last_update: i64,
    size: usize,
    cells: Vec<Rc<RefCell<DataCell>>>,
    error: i32,
}

impl WrDiskCacheEntry {
    /// Creates an empty entry bound to `adaptor`.
    pub fn new(adaptor: Rc<RefCell<dyn DiskAdaptor>>) -> Self {
        WrDiskCacheEntry {
            adaptor,
            size_key: 0,
            last_update: 0,
            size: 0,
            cells: Vec::new(),
            error: 0,
        }
    }

    /// Returns the cached data cells, ordered by global offset.
    pub fn get_data_set(&self) -> &[Rc<RefCell<DataCell>>] {
        &self.cells
    }

    /// Returns the total number of cached bytes.
    pub fn get_size(&self) -> usize {
        self.size
    }

    pub fn set_size_key(&mut self, size_key: usize) {
        self.size_key = size_key;
    }

    pub fn get_size_key(&self) -> usize {
        self.size_key
    }

    pub fn set_last_update(&mut self, clock: i64) {
        self.last_update = clock;
    }

    pub fn get_last_update(&self) -> i64 {
        self.last_update
    }

    /// Returns the cache error code (0 == success).
    pub fn get_error(&self) -> i32 {
        self.error
    }

    /// Flushes the cached data to the disk and deletes the cached data.
    pub fn write_to_disk(&mut self) {
        {
            let mut adaptor = self.adaptor.borrow_mut();
            adaptor.write_cache(self);
        }
        self.delete_data_cells();
    }

    /// Deletes cached data without flushing to the disk.
    pub fn clear(&mut self) {
        self.delete_data_cells();
    }

    /// Caches `data_cell`. Returns `true` if the cell was inserted, or `false`
    /// if a cell with the same global offset already exists.
    pub fn cache_data(&mut self, data_cell: Rc<RefCell<DataCell>>) -> bool {
        let goff = data_cell.borrow().goff;
        if self.cells.iter().any(|c| c.borrow().goff == goff) {
            return false;
        }
        let len = data_cell.borrow().len;
        self.size += len;
        let pos = self.cells.partition_point(|c| c.borrow().goff < goff);
        self.cells.insert(pos, data_cell);
        true
    }

    /// Appends `data` into the last cached cell if the region is contiguous
    /// with `goff`. Returns the number of copied bytes.
    pub fn append(&mut self, goff: i64, data: &[u8]) -> usize {
        if self.cells.is_empty() {
            return 0;
        }
        let last = self.cells.last().unwrap().clone();
        {
            let l = last.borrow();
            if l.goff + l.len as i64 != goff {
                return 0;
            }
        }
        let wlen = {
            let mut l = last.borrow_mut();
            let wlen = std::cmp::min(l.capacity - l.len, data.len());
            let start = l.offset + l.len;
            if l.data.len() < start + wlen {
                l.data.resize(start + wlen, 0);
            }
            l.data[start..start + wlen].copy_from_slice(&data[..wlen]);
            l.len += wlen;
            wlen
        };
        self.size += wlen;
        wlen
    }

    fn delete_data_cells(&mut self) {
        self.cells.clear();
        self.size = 0;
    }
}

/// A size-limited collection of [`WrDiskCacheEntry`]s that force-flushes
/// entries when the accumulated size exceeds the limit.
pub struct WrDiskCache {
    limit: usize,
    total: usize,
    entries: Vec<Rc<RefCell<WrDiskCacheEntry>>>,
    clock: i64,
}

impl WrDiskCache {
    /// Creates an empty cache that may hold up to `limit` cached bytes.
    pub fn new(limit: usize) -> Self {
        WrDiskCache {
            limit,
            total: 0,
            entries: Vec::new(),
            clock: 0,
        }
    }

    /// Returns the total number of cached bytes currently tracked.
    pub fn get_size(&self) -> usize {
        self.total
    }

    /// Adds `ent` to the storage. Returns `false` if it is already present.
    pub fn add(&mut self, ent: Rc<RefCell<WrDiskCacheEntry>>) -> bool {
        if self.entries.iter().any(|e| Rc::ptr_eq(e, &ent)) {
            return false;
        }
        {
            let mut e = ent.borrow_mut();
            let size = e.get_size();
            e.set_size_key(size);
            self.clock += 1;
            e.set_last_update(self.clock);
        }
        let size = ent.borrow().get_size();
        self.total += size;
        self.entries.push(ent);
        self.ensure_limit();
        true
    }

    /// Removes `ent` from the storage. Returns `false` if it was not present.
    pub fn remove(&mut self, ent: &Rc<RefCell<WrDiskCacheEntry>>) -> bool {
        match self.entries.iter().position(|e| Rc::ptr_eq(e, ent)) {
            Some(pos) => {
                let e = self.entries.remove(pos);
                let size = e.borrow().get_size();
                self.total -= size;
                true
            }
            None => false,
        }
    }

    /// Updates the already-added entry `ent`; `delta` is the number of bytes by
    /// which the cached size changed (negative when it shrank).
    pub fn update(&mut self, ent: &Rc<RefCell<WrDiskCacheEntry>>, delta: isize) -> bool {
        let existing = match self.entries.iter().position(|e| Rc::ptr_eq(e, ent)) {
            Some(pos) => self.entries.remove(pos),
            None => return false,
        };
        {
            let mut e = existing.borrow_mut();
            let size = e.get_size();
            e.set_size_key(size);
            self.clock += 1;
            e.set_last_update(self.clock);
        }
        let new_total = self.total as isize + delta;
        self.total = if new_total < 0 { 0 } else { new_total as usize };
        self.entries.push(existing);
        self.ensure_limit();
        true
    }

    /// Evicts entries until the total cached size is within the limit.
    fn ensure_limit(&mut self) {
        while self.total > self.limit && !self.entries.is_empty() {
            // Victim: the entry with the largest size_key; ties broken by the
            // smallest last_update (mirrors the C++ set ordering).
            let victim_pos = {
                let mut best: Option<usize> = None;
                for (i, e) in self.entries.iter().enumerate() {
                    let replace = match best {
                        None => true,
                        Some(bi) => {
                            let cur = e.borrow();
                            let prev = self.entries[bi].borrow();
                            if cur.get_size_key() != prev.get_size_key() {
                                cur.get_size_key() > prev.get_size_key()
                            } else {
                                cur.get_last_update() < prev.get_last_update()
                            }
                        }
                    };
                    if replace {
                        best = Some(i);
                    }
                }
                best.expect("entries is non-empty")
            };
            let ent = self.entries.remove(victim_pos);
            let size = ent.borrow().get_size();
            self.total -= size;
            ent.borrow_mut().write_to_disk();
            let new_key = ent.borrow().get_size();
            ent.borrow_mut().set_size_key(new_key);
            self.clock += 1;
            ent.borrow_mut().set_last_update(self.clock);
            self.entries.push(ent);
        }
    }
}
