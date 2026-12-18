//! File allocation iterators.
//!
//! Migrated from aria2 `FileAllocationIterator.h`,
//! `SingleFileAllocationIterator`, `FallocFileAllocationIterator` and
//! `TruncFileAllocationIterator`. These progressively grow a file to a target
//! length. On Windows (where `fallocate(2)` is unavailable) the falloc/trunc
//! iterators grow the file via `set_len`, reproducing the C++ behavior.

use crate::disk_writer::DiskWriter;

/// Chunk size used when zero-filling during allocation: 256 KiB.
const BUFSIZE: usize = 256 * 1024;

/// Trait for iterators that allocate file space in chunks.
pub trait FileAllocationIterator {
    /// Allocates the next chunk of file space.
    fn allocate_chunk(&mut self) -> std::io::Result<()>;

    /// Returns `true` once the whole target length has been allocated.
    fn finished(&self) -> bool;

    /// Returns the number of bytes allocated so far.
    fn get_current_length(&self) -> i64;

    /// Returns the total target length.
    fn get_total_length(&self) -> i64;
}

/// Allocates disk space by writing zero-filled chunks and truncating.
///
/// Migrated from `SingleFileAllocationIterator`.
pub struct SingleFileAllocationIterator {
    writer: Box<dyn DiskWriter>,
    offset: i64,
    total_length: i64,
    buffer: Vec<u8>,
}

impl SingleFileAllocationIterator {
    /// Creates an iterator over `writer`, starting at `offset` and growing to
    /// `total_length`. [`SingleFileAllocationIterator::init`] must be called
    /// before [`SingleFileAllocationIterator::allocate_chunk`].
    pub fn new(writer: Box<dyn DiskWriter>, offset: i64, total_length: i64) -> Self {
        SingleFileAllocationIterator {
            writer,
            offset,
            total_length,
            buffer: Vec::new(),
        }
    }

    /// Allocates the zero-fill buffer. Call once before allocating chunks.
    pub fn init(&mut self) {
        self.buffer = vec![0u8; BUFSIZE];
    }
}

impl FileAllocationIterator for SingleFileAllocationIterator {
    fn allocate_chunk(&mut self) -> std::io::Result<()> {
        let buf_len = self.buffer.len() as i64;
        self.writer.write_data(&self.buffer, self.offset)?;
        self.offset += buf_len;
        if self.total_length < self.offset {
            self.writer.truncate(self.total_length)?;
            self.offset = self.total_length;
        }
        Ok(())
    }

    fn finished(&self) -> bool {
        self.offset == self.total_length
    }

    fn get_current_length(&self) -> i64 {
        self.offset
    }

    fn get_total_length(&self) -> i64 {
        self.total_length
    }
}

/// Allocates disk space using the platform's preallocation primitive.
///
/// Migrated from `FallocFileAllocationIterator`. On Windows this grows the file
/// to the target size via [`DiskWriter::allocate`].
pub struct FallocFileAllocationIterator {
    writer: Box<dyn DiskWriter>,
    offset: i64,
    total_length: i64,
}

impl FallocFileAllocationIterator {
    /// Creates an iterator over `writer`, starting at `offset` and growing to
    /// `total_length`.
    pub fn new(writer: Box<dyn DiskWriter>, offset: i64, total_length: i64) -> Self {
        FallocFileAllocationIterator {
            writer,
            offset,
            total_length,
        }
    }
}

impl FileAllocationIterator for FallocFileAllocationIterator {
    fn allocate_chunk(&mut self) -> std::io::Result<()> {
        if self.offset < self.total_length {
            self.writer
                .allocate(self.offset, self.total_length - self.offset, false)?;
            self.offset = self.total_length;
        } else {
            self.writer.truncate(self.total_length)?;
            self.offset = self.total_length;
        }
        Ok(())
    }

    fn finished(&self) -> bool {
        self.offset == self.total_length
    }

    fn get_current_length(&self) -> i64 {
        self.offset
    }

    fn get_total_length(&self) -> i64 {
        self.total_length
    }
}

/// Allocates disk space by truncating the file to the target length (sparse).
///
/// Migrated from `TruncFileAllocationIterator`.
pub struct TruncFileAllocationIterator {
    writer: Box<dyn DiskWriter>,
    offset: i64,
    total_length: i64,
}

impl TruncFileAllocationIterator {
    /// Creates an iterator over `writer`, starting at `offset` and growing to
    /// `total_length`.
    pub fn new(writer: Box<dyn DiskWriter>, offset: i64, total_length: i64) -> Self {
        TruncFileAllocationIterator {
            writer,
            offset,
            total_length,
        }
    }
}

impl FileAllocationIterator for TruncFileAllocationIterator {
    fn allocate_chunk(&mut self) -> std::io::Result<()> {
        self.writer.allocate(0, self.total_length, true)?;
        self.offset = self.total_length;
        Ok(())
    }

    fn finished(&self) -> bool {
        self.offset == self.total_length
    }

    fn get_current_length(&self) -> i64 {
        self.offset
    }

    fn get_total_length(&self) -> i64 {
        self.total_length
    }
}
