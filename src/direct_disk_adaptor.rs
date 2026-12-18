//! Single-file disk adaptor.
//!
//! Migrated from aria2 `AbstractSingleDiskAdaptor` / `DirectDiskAdaptor`. It
//! wraps a single [`DiskWriter`] and exposes file-level operations such as
//! truncating trailing garbage and flushing the write cache.

use crate::disk_adaptor::DiskAdaptor;
use crate::disk_writer::DiskWriter;
use crate::file::File;
use crate::file_entry::FileEntry;

/// A [`DiskAdaptor`] backed by exactly one [`DiskWriter`].
pub struct DirectDiskAdaptor {
    disk_writer: Option<Box<dyn DiskWriter>>,
    total_length: i64,
    read_only: bool,
    file_entries: Vec<FileEntry>,
}

impl DirectDiskAdaptor {
    /// Creates an empty adaptor; a [`DiskWriter`] must be set before use.
    pub fn new() -> Self {
        DirectDiskAdaptor {
            disk_writer: None,
            total_length: 0,
            read_only: false,
            file_entries: Vec::new(),
        }
    }

    /// Sets the underlying disk writer.
    pub fn set_disk_writer(&mut self, disk_writer: Box<dyn DiskWriter>) {
        self.disk_writer = Some(disk_writer);
    }

    /// Returns a mutable reference to the underlying disk writer, if any.
    pub fn get_disk_writer_mut(&mut self) -> Option<&mut Box<dyn DiskWriter>> {
        self.disk_writer.as_mut()
    }

    /// Sets the total length of the file.
    pub fn set_total_length(&mut self, total_length: i64) {
        self.total_length = total_length;
    }

    /// Returns the total length.
    pub fn get_total_length(&self) -> i64 {
        self.total_length
    }

    /// Sets the file entries; the first entry's path identifies the file.
    pub fn set_file_entries(&mut self, file_entries: Vec<FileEntry>) {
        self.file_entries = file_entries;
    }

    /// Returns the file entries.
    pub fn get_file_entries(&self) -> &[FileEntry] {
        &self.file_entries
    }

    /// Returns the path of the single file this adaptor manages.
    pub fn get_file_path(&self) -> &str {
        self.file_entries
            .first()
            .map(|e| e.get_path())
            .unwrap_or("")
    }

    /// Opens the file, creating it if necessary.
    pub fn open_file(&mut self) -> std::io::Result<()> {
        match self.disk_writer.as_mut() {
            Some(w) => w.open_file(self.total_length),
            None => Ok(()),
        }
    }

    /// Opens the file, truncating it to zero length first.
    pub fn init_and_open_file(&mut self) -> std::io::Result<()> {
        match self.disk_writer.as_mut() {
            Some(w) => w.init_and_open_file(self.total_length),
            None => Ok(()),
        }
    }

    /// Opens an already-existing file.
    pub fn open_existing_file(&mut self) -> std::io::Result<()> {
        match self.disk_writer.as_mut() {
            Some(w) => w.open_existing_file(self.total_length),
            None => Ok(()),
        }
    }

    /// Closes the file.
    pub fn close_file(&mut self) -> std::io::Result<()> {
        match self.disk_writer.as_mut() {
            Some(w) => w.close_file(),
            None => Ok(()),
        }
    }

    /// Truncates the file to the total length if it is longer.
    pub fn cut_trailing_garbage(&mut self) -> std::io::Result<()> {
        if File::new(self.get_file_path()).size() > self.total_length {
            if let Some(w) = self.disk_writer.as_mut() {
                w.truncate(self.total_length)?;
            }
        }
        Ok(())
    }

    /// Returns the size of the file in bytes.
    pub fn size(&self) -> i64 {
        File::new(self.get_file_path()).size()
    }

    /// Returns `true` if the file exists.
    pub fn file_exists(&self) -> bool {
        File::new(self.get_file_path()).exists()
    }

    /// Sets the access/modification times of the file. Returns the number of
    /// files successfully updated (0 or 1).
    pub fn utime(&self, actime: i64, modtime: i64) -> usize {
        let f = File::new(self.get_file_path());
        if f.is_file() && f.utime(actime, modtime) {
            1
        } else {
            0
        }
    }

    /// Enables read-only mode on the underlying writer.
    pub fn enable_read_only(&mut self) {
        if let Some(w) = self.disk_writer.as_mut() {
            w.enable_read_only();
        }
        self.read_only = true;
    }

    /// Disables read-only mode on the underlying writer.
    pub fn disable_read_only(&mut self) {
        if let Some(w) = self.disk_writer.as_mut() {
            w.disable_read_only();
        }
        self.read_only = false;
    }

    /// Returns whether read-only mode is enabled.
    pub fn is_read_only_enabled(&self) -> bool {
        self.read_only
    }
}

impl Default for DirectDiskAdaptor {
    fn default() -> Self {
        DirectDiskAdaptor::new()
    }
}

impl DiskAdaptor for DirectDiskAdaptor {
    fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()> {
        match self.disk_writer.as_mut() {
            Some(w) => w.write_data(data, offset),
            None => Ok(()),
        }
    }

    fn read_data(&mut self, buf: &mut [u8], offset: i64) -> std::io::Result<usize> {
        match self.disk_writer.as_mut() {
            Some(w) => w.read_data(buf, offset),
            None => Ok(0),
        }
    }
}
