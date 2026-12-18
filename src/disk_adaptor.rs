//! Disk adaptor interface.
//!
//! Migrated from aria2 `DiskAdaptor.h`. A disk adaptor abstracts writing/reading
//! data at arbitrary (global) offsets, possibly spanning multiple files.

use crate::wr_disk_cache::WrDiskCacheEntry;

/// Trait abstracting a destination for downloaded data.
pub trait DiskAdaptor {
    /// Writes `data` starting at global offset `offset`.
    fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()>;

    /// Reads up to `buf.len()` bytes starting at global offset `offset`,
    /// returning the number of bytes read.
    fn read_data(&mut self, buf: &mut [u8], offset: i64) -> std::io::Result<usize>;

    /// Flushes the cached data held by `entry` to the underlying disk.
    ///
    /// The default implementation writes each cached data cell, in global
    /// offset order, via [`DiskAdaptor::write_data`].
    fn write_cache(&mut self, entry: &WrDiskCacheEntry) {
        for cell in entry.get_data_set() {
            let (data, start, end, goff) = {
                let c = cell.borrow();
                (c.data.clone(), c.offset, c.offset + c.len, c.goff)
            };
            let _ = self.write_data(&data[start..end], goff);
        }
    }
}

/// File allocation strategies, mirroring `DiskAdaptor::FileAllocationMethod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAllocationMethod {
    Adaptive,
    Falloc,
    Trunc,
}

impl Default for FileAllocationMethod {
    fn default() -> Self {
        FileAllocationMethod::Adaptive
    }
}
