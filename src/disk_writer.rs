//! Interface for writing to (and reading from) a binary stream of bytes.
//!
//! Migrated from aria2 `DiskWriter.h` / `AbstractDiskWriter.cc` /
//! `DefaultDiskWriter.cc`.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::file::File;

/// Trait abstracting a writer that persists data at arbitrary offsets.
pub trait DiskWriter {
    /// Opens the file. If the file exists, it is truncated to 0 length.
    fn init_and_open_file(&mut self, total_length: i64) -> std::io::Result<()>;

    /// Opens the file. If it does not exist, it is created.
    fn open_file(&mut self, total_length: i64) -> std::io::Result<()>;

    /// Closes this output stream.
    fn close_file(&mut self) -> std::io::Result<()>;

    /// Opens an existing file. If the file does not exist, an error is
    /// returned.
    fn open_existing_file(&mut self, total_length: i64) -> std::io::Result<()>;

    /// Writes `data` starting at `offset`.
    fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()>;

    /// Reads up to `buf.len()` bytes starting at `offset`, returning the number
    /// of bytes read.
    fn read_data(&mut self, buf: &mut [u8], offset: i64) -> std::io::Result<usize>;

    /// Truncates the file to `length` bytes.
    fn truncate(&mut self, length: i64) -> std::io::Result<()>;

    /// Allocates `length` bytes starting at `offset`.
    fn allocate(&mut self, offset: i64, length: i64, sparse: bool) -> std::io::Result<()>;

    /// Returns the file length.
    fn size(&self) -> i64;

    /// Enables read-only mode. Default implementation does nothing.
    fn enable_read_only(&mut self) {
        let _ = self;
    }

    /// Disables read-only mode. Default implementation does nothing.
    fn disable_read_only(&mut self) {
        let _ = self;
    }

    /// Enables memory-mapped I/O. Default implementation does nothing.
    fn enable_mmap(&mut self) {
        let _ = self;
    }

    /// Drops cache in range `[offset, offset + len)`. Default does nothing.
    fn drop_cache(&mut self, len: i64, offset: i64) {
        let _ = (len, offset);
    }

    /// Forces a physical write of data from the OS buffer cache.
    fn flush_os_buffers(&mut self) {
        // Default: flush the underlying file if possible.
    }
}

/// A [`DiskWriter`] backed by a real file on disk.
///
/// Mirrors the C++ `AbstractDiskWriter` / `DefaultDiskWriter` pair: it opens an
/// existing file (read-only or read/write), creates+truncates a new file,
/// writes/reads at arbitrary offsets, truncates and allocates space.
pub struct DefaultDiskWriter {
    filename: String,
    file: Option<std::fs::File>,
    read_only: bool,
}

impl DefaultDiskWriter {
    /// Creates a new writer for `filename`. The file is not opened yet.
    pub fn new(filename: &str) -> Self {
        DefaultDiskWriter {
            filename: filename.to_string(),
            file: None,
            read_only: false,
        }
    }

    /// Returns the path of the underlying file.
    pub fn get_filename(&self) -> &str {
        &self.filename
    }

    fn create_file(&mut self) -> std::io::Result<()> {
        if let Some(parent) = Path::new(&self.filename).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let mut opts = OpenOptions::new();
        opts.read(true).write(true).create(true).truncate(true);
        self.file = Some(opts.open(&self.filename)?);
        Ok(())
    }

    fn require_file(&self) -> std::io::Result<&std::fs::File> {
        self.file
            .as_ref()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "File not yet opened."))
    }

    fn require_file_mut(&mut self) -> std::io::Result<&mut std::fs::File> {
        self.file
            .as_mut()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "File not yet opened."))
    }
}

impl DiskWriter for DefaultDiskWriter {
    fn init_and_open_file(&mut self, _total_length: i64) -> std::io::Result<()> {
        self.create_file()
    }

    fn open_file(&mut self, total_length: i64) -> std::io::Result<()> {
        match self.open_existing_file(total_length) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.init_and_open_file(total_length)
            }
            Err(e) => Err(e),
        }
    }

    fn close_file(&mut self) -> std::io::Result<()> {
        self.file = None;
        Ok(())
    }

    fn open_existing_file(&mut self, _total_length: i64) -> std::io::Result<()> {
        let mut opts = OpenOptions::new();
        if self.read_only {
            opts.read(true);
        } else {
            opts.read(true).write(true);
        }
        self.file = Some(opts.open(&self.filename)?);
        Ok(())
    }

    fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()> {
        let f = self.require_file_mut()?;
        f.seek(SeekFrom::Start(offset as u64))?;
        f.write_all(data)?;
        Ok(())
    }

    fn read_data(&mut self, buf: &mut [u8], offset: i64) -> std::io::Result<usize> {
        let f = self.require_file_mut()?;
        f.seek(SeekFrom::Start(offset as u64))?;
        f.read(buf)
    }

    fn truncate(&mut self, length: i64) -> std::io::Result<()> {
        let f = self.require_file_mut()?;
        f.set_len(length as u64)?;
        Ok(())
    }

    fn allocate(&mut self, offset: i64, length: i64, _sparse: bool) -> std::io::Result<()> {
        // On Windows there is no portable fallocate; growing the file to
        // offset+length reproduces the C++ behavior (truncate + fill).
        let f = self.require_file_mut()?;
        f.set_len((offset + length) as u64)?;
        Ok(())
    }

    fn size(&self) -> i64 {
        File::new(&self.filename).size()
    }

    fn enable_read_only(&mut self) {
        self.read_only = true;
    }

    fn disable_read_only(&mut self) {
        self.read_only = false;
    }

    fn flush_os_buffers(&mut self) {
        if let Some(f) = self.file.as_mut() {
            let _ = f.flush();
            let _ = f.sync_all();
        }
    }
}
