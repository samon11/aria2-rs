//! Multi-file disk adaptor.
//!
//! Migrated from aria2 `MultiDiskAdaptor.h` / `MultiDiskAdaptor.cc`. A
//! [`MultiDiskAdaptor`] spans multiple [`FileEntry`]s (possibly sharing byte
//! ranges) and delegates reads/writes to per-file [`DiskWriter`]s. It also
//! powers [`MultiFileAllocationIterator`] via [`MultiDiskAdaptor::file_allocation_iterator`].

use std::io;

use crate::disk_adaptor::DiskAdaptor;
use crate::disk_writer::{DiskWriter, DefaultDiskWriter};
use crate::file::File;
use crate::file_allocation_iterator::{
    FileAllocationIterator, SingleFileAllocationIterator,
};
use crate::file_entry::FileEntry;

/// Per-file bookkeeping used by [`MultiDiskAdaptor`]: the file entry, the
/// optional disk writer, and the allocation/write flags computed during
/// [`MultiDiskAdaptor::reset_disk_writer_entries`].
pub struct DiskWriterEntry {
    file_entry: FileEntry,
    disk_writer: Option<Box<dyn DiskWriter>>,
    open: bool,
    needs_file_allocation: bool,
    needs_disk_writer: bool,
}

impl DiskWriterEntry {
    fn new(file_entry: FileEntry) -> Self {
        let needs_file_allocation = file_entry.is_requested();
        DiskWriterEntry {
            file_entry,
            disk_writer: None,
            open: false,
            needs_file_allocation,
            needs_disk_writer: false,
        }
    }

    /// Returns the path of the underlying file.
    pub fn get_file_path(&self) -> &str {
        self.file_entry.get_path()
    }

    /// Returns the underlying file entry.
    pub fn get_file_entry(&self) -> &FileEntry {
        &self.file_entry
    }

    /// Returns the target file length in bytes.
    pub fn get_file_length(&self) -> i64 {
        self.file_entry.get_length() as i64
    }

    /// Returns `true` if a [`DiskWriter`] has been attached.
    pub fn has_disk_writer(&self) -> bool {
        self.disk_writer.is_some()
    }

    /// Returns whether this entry requires file allocation.
    pub fn needs_file_allocation(&self) -> bool {
        self.needs_file_allocation
    }

    /// Returns whether this entry only requires a [`DiskWriter`].
    pub fn needs_disk_writer(&self) -> bool {
        self.needs_disk_writer
    }

    /// Sets the needs_disk_writer flag.
    pub fn set_needs_disk_writer(&mut self, v: bool) {
        self.needs_disk_writer = v;
    }

    /// Sets the needs_file_allocation flag.
    pub fn set_needs_file_allocation(&mut self, v: bool) {
        self.needs_file_allocation = v;
    }

    /// Attaches a [`DiskWriter`].
    pub fn set_disk_writer(&mut self, disk_writer: Box<dyn DiskWriter>) {
        self.disk_writer = Some(disk_writer);
    }

    /// Returns the current on-disk size of the file.
    pub fn size(&self) -> i64 {
        File::new(self.get_file_path()).size()
    }

    /// Returns `true` if the file exists on disk.
    pub fn file_exists(&self) -> bool {
        File::new(self.get_file_path()).exists()
    }

    fn init_and_open_file(&mut self) -> io::Result<()> {
        let length = self.get_file_length();
        if let Some(w) = self.disk_writer.as_mut() {
            w.init_and_open_file(length)?;
            self.open = true;
        }
        Ok(())
    }

    fn open_file(&mut self) -> io::Result<()> {
        let length = self.get_file_length();
        if let Some(w) = self.disk_writer.as_mut() {
            w.open_file(length)?;
            self.open = true;
        }
        Ok(())
    }

    fn open_existing_file(&mut self) -> io::Result<()> {
        let length = self.get_file_length();
        if let Some(w) = self.disk_writer.as_mut() {
            w.open_existing_file(length)?;
            self.open = true;
        }
        Ok(())
    }

    fn close_file(&mut self) -> io::Result<()> {
        if self.open {
            if let Some(w) = self.disk_writer.as_mut() {
                w.close_file()?;
            }
            self.open = false;
        }
        Ok(())
    }
}

/// The last global offset of a file entry (`offset + length`).
fn last_offset(entry: &FileEntry) -> i64 {
    entry.get_offset() + entry.get_length() as i64
}

/// Returns `true` if `offset` falls within `[entry.offset, entry.last_offset)`.
fn is_in_range(entry: &DiskWriterEntry, offset: i64) -> bool {
    entry.file_entry.get_offset() <= offset && offset < last_offset(&entry.file_entry)
}

/// Computes how many bytes of a write/read starting at `file_offset` belong to
/// `entry`, given `rem` remaining bytes.
fn calculate_length(entry: &DiskWriterEntry, file_offset: i64, rem: i64) -> i64 {
    let length = entry.get_file_length();
    if length < file_offset + rem {
        length - file_offset
    } else {
        rem
    }
}

/// A disk adaptor spanning multiple files.
pub struct MultiDiskAdaptor {
    piece_length: i64,
    file_entries: Vec<FileEntry>,
    disk_writer_entries: Vec<DiskWriterEntry>,
    read_only: bool,
}

impl MultiDiskAdaptor {
    /// Creates an empty adaptor with piece length 0.
    pub fn new() -> Self {
        MultiDiskAdaptor {
            piece_length: 0,
            file_entries: Vec::new(),
            disk_writer_entries: Vec::new(),
            read_only: false,
        }
    }

    /// Sets the piece length. A value of 0 disables the shared-piece analysis
    /// (used by unit tests).
    pub fn set_piece_length(&mut self, piece_length: i64) {
        self.piece_length = piece_length;
    }

    /// Returns the piece length.
    pub fn get_piece_length(&self) -> i64 {
        self.piece_length
    }

    /// Sets the file entries this adaptor manages.
    pub fn set_file_entries(&mut self, file_entries: Vec<FileEntry>) {
        self.file_entries = file_entries;
    }

    /// Returns the file entries.
    pub fn get_file_entries(&self) -> &[FileEntry] {
        &self.file_entries
    }

    /// Returns the per-file disk writer entries.
    pub fn get_disk_writer_entries(&self) -> &[DiskWriterEntry] {
        &self.disk_writer_entries
    }

    /// Returns `true` if read-only mode is enabled.
    pub fn is_read_only_enabled(&self) -> bool {
        self.read_only
    }

    /// Enables read-only mode.
    pub fn enable_read_only(&mut self) {
        self.read_only = true;
    }

    /// Disables read-only mode.
    pub fn disable_read_only(&mut self) {
        self.read_only = false;
    }

    /// Rebuilds [`MultiDiskAdaptor::disk_writer_entries`] from the file
    /// entries, assigning [`DiskWriter`]s based on overlap and request status.
    fn reset_disk_writer_entries(&mut self) {
        self.disk_writer_entries.clear();
        if self.file_entries.is_empty() {
            return;
        }
        for fe in &self.file_entries {
            self.disk_writer_entries.push(DiskWriterEntry::new(fe.clone()));
        }

        if self.piece_length > 0 {
            // Forward pass: find entries that share the last piece.
            let mut end_offset = 0i64;
            for dwent in self.disk_writer_entries.iter_mut() {
                if dwent.file_entry.is_requested() {
                    if dwent.file_entry.get_length() > 0 {
                        end_offset = (last_offset(&dwent.file_entry) - 1) / self.piece_length
                            * self.piece_length
                            + self.piece_length;
                    }
                } else if dwent.file_entry.get_offset() < end_offset {
                    dwent.set_needs_disk_writer(true);
                }
            }
            // Backward pass: find entries that need the last part of the file.
            let mut bwd_offset = i64::MAX;
            for i in (0..self.disk_writer_entries.len()).rev() {
                let dwent = &self.disk_writer_entries[i];
                if dwent.file_entry.is_requested() {
                    bwd_offset = dwent.file_entry.get_offset() / self.piece_length * self.piece_length;
                } else if bwd_offset <= dwent.file_entry.get_offset()
                    || bwd_offset < last_offset(&dwent.file_entry)
                {
                    self.disk_writer_entries[i].set_needs_file_allocation(true);
                }
            }
        }

        for dwent in self.disk_writer_entries.iter_mut() {
            if dwent.needs_file_allocation || dwent.needs_disk_writer || dwent.file_exists() {
                let mut writer = Box::new(DefaultDiskWriter::new(dwent.get_file_path()))
                    as Box<dyn DiskWriter>;
                if self.read_only {
                    writer.enable_read_only();
                }
                dwent.set_disk_writer(writer);
            }
        }
    }

    fn open_if_not_open_file(&mut self, i: usize) -> io::Result<()> {
        if !self.disk_writer_entries[i].open {
            self.disk_writer_entries[i].open_file()?;
        }
        Ok(())
    }

    /// Opens all files, creating them if they do not exist.
    pub fn open_file(&mut self) -> io::Result<()> {
        self.reset_disk_writer_entries();
        for i in 0..self.disk_writer_entries.len() {
            self.open_if_not_open_file(i)?;
        }
        Ok(())
    }

    /// Opens all files, truncating them to zero length first.
    pub fn init_and_open_file(&mut self) -> io::Result<()> {
        self.reset_disk_writer_entries();
        for i in 0..self.disk_writer_entries.len() {
            if !self.disk_writer_entries[i].open {
                self.disk_writer_entries[i].init_and_open_file()?;
            }
        }
        Ok(())
    }

    /// Opens the already-existing files without opening them eagerly.
    pub fn open_existing_file(&mut self) -> io::Result<()> {
        self.reset_disk_writer_entries();
        Ok(())
    }

    /// Closes all opened files.
    pub fn close_file(&mut self) -> io::Result<()> {
        for i in 0..self.disk_writer_entries.len() {
            self.disk_writer_entries[i].close_file()?;
        }
        Ok(())
    }

    /// Finds the index of the entry containing `offset`.
    fn find_first_disk_writer_entry(&self, offset: i64) -> io::Result<usize> {
        let idx = self
            .disk_writer_entries
            .partition_point(|e| e.file_entry.get_offset() <= offset);
        if idx == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file offset out of range",
            ));
        }
        let first = idx - 1;
        if !is_in_range(&self.disk_writer_entries[first], offset) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "file offset out of range",
            ));
        }
        Ok(first)
    }

    /// Returns `true` if any of the managed files exists.
    pub fn file_exists(&self) -> bool {
        self.file_entries.iter().any(|e| File::new(e.get_path()).exists())
    }

    /// Returns the sum of the sizes of all managed files.
    pub fn size(&self) -> i64 {
        let mut size = 0i64;
        for fe in &self.file_entries {
            size += File::new(fe.get_path()).size();
        }
        size
    }

    /// Truncates each file whose on-disk size exceeds its declared length.
    pub fn cut_trailing_garbage(&mut self) -> io::Result<()> {
        for i in 0..self.disk_writer_entries.len() {
            let length = self.disk_writer_entries[i].get_file_length();
            if File::new(self.disk_writer_entries[i].get_file_path()).size() > length {
                self.open_if_not_open_file(i)?;
                if let Some(w) = self.disk_writer_entries[i].disk_writer.as_mut() {
                    w.truncate(length)?;
                }
            }
        }
        Ok(())
    }

    /// Sets the access/modification times of all requested, existing files.
    /// Returns the number of files successfully updated.
    pub fn utime(&self, actime: i64, modtime: i64) -> usize {
        let mut num_ok = 0;
        for fe in &self.file_entries {
            if fe.is_requested() {
                let f = File::new(fe.get_path());
                if f.is_file() && f.utime(actime, modtime) {
                    num_ok += 1;
                }
            }
        }
        num_ok
    }

    /// Creates a [`MultiFileAllocationIterator`] over the current entries.
    pub fn file_allocation_iterator(&self) -> MultiFileAllocationIterator<'_> {
        MultiFileAllocationIterator::new(&self.disk_writer_entries)
    }
}

impl Default for MultiDiskAdaptor {
    fn default() -> Self {
        MultiDiskAdaptor::new()
    }
}

impl DiskAdaptor for MultiDiskAdaptor {
    fn write_data(&mut self, data: &[u8], offset: i64) -> io::Result<()> {
        let first = self.find_first_disk_writer_entry(offset)?;
        let mut rem = data.len() as i64;
        let mut file_offset = offset - self.disk_writer_entries[first].file_entry.get_offset();
        let mut data_pos = 0usize;
        let mut i = first;
        while i < self.disk_writer_entries.len() {
            let write_length = calculate_length(&self.disk_writer_entries[i], file_offset, rem);
            self.open_if_not_open_file(i)?;
            if !self.disk_writer_entries[i].open {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "DiskWriter is not opened.",
                ));
            }
            let n = write_length as usize;
            if let Some(w) = self.disk_writer_entries[i].disk_writer.as_mut() {
                w.write_data(&data[data_pos..data_pos + n], file_offset)?;
            }
            rem -= write_length;
            data_pos += n;
            file_offset = 0;
            i += 1;
            if rem == 0 {
                break;
            }
        }
        Ok(())
    }

    fn read_data(&mut self, buf: &mut [u8], offset: i64) -> io::Result<usize> {
        let first = self.find_first_disk_writer_entry(offset)?;
        let mut rem = buf.len() as i64;
        let mut total_read = 0usize;
        let mut file_offset = offset - self.disk_writer_entries[first].file_entry.get_offset();
        let mut data_pos = 0usize;
        let mut i = first;
        while i < self.disk_writer_entries.len() {
            let read_length = calculate_length(&self.disk_writer_entries[i], file_offset, rem);
            self.open_if_not_open_file(i)?;
            if !self.disk_writer_entries[i].open {
                return Err(io::Error::new(
                    io::ErrorKind::Other,
                    "DiskWriter is not opened.",
                ));
            }
            let mut read_length = read_length;
            while read_length > 0 {
                let want = read_length as usize;
                let nread = {
                    let w = self.disk_writer_entries[i].disk_writer.as_mut().unwrap();
                    w.read_data(&mut buf[data_pos..data_pos + want], file_offset)?
                };
                if nread == 0 {
                    return Ok(total_read);
                }
                total_read += nread;
                read_length -= nread as i64;
                rem -= nread as i64;
                file_offset += nread as i64;
                data_pos += nread;
            }
            file_offset = 0;
            i += 1;
            if rem == 0 {
                break;
            }
        }
        Ok(total_read)
    }
}

/// An iterator that allocates file space for each entry of a
/// [`MultiDiskAdaptor`] that requires it.
///
/// Migrated from aria2 `MultiFileAllocationIterator`. On platforms without
/// `fallocate` (notably Windows) the allocation is performed with
/// [`SingleFileAllocationIterator`], mirroring the C++ adaptive fallback.
pub struct MultiFileAllocationIterator<'a> {
    entries: &'a [DiskWriterEntry],
    entry_index: usize,
    file_alloc_iter: Option<Box<dyn FileAllocationIterator>>,
}

impl<'a> MultiFileAllocationIterator<'a> {
    /// Creates an iterator over `entries`.
    pub fn new(entries: &'a [DiskWriterEntry]) -> Self {
        MultiFileAllocationIterator {
            entries,
            entry_index: 0,
            file_alloc_iter: None,
        }
    }

    /// Returns the disk writer entries this iterator operates on.
    pub fn get_disk_writer_entries(&self) -> &[DiskWriterEntry] {
        self.entries
    }
}

impl<'a> FileAllocationIterator for MultiFileAllocationIterator<'a> {
    fn allocate_chunk(&mut self) -> io::Result<()> {
        if let Some(fai) = self.file_alloc_iter.as_mut() {
            if !fai.finished() {
                return fai.allocate_chunk();
            }
            // Sub-iterator finished: drop it and advance to the next entry.
            self.file_alloc_iter = None;
            self.entry_index += 1;
        }

        while self.entry_index < self.entries.len() {
            let entry = &self.entries[self.entry_index];
            if !entry.has_disk_writer() {
                self.entry_index += 1;
                continue;
            }

            let path = entry.get_file_path().to_string();
            let length = entry.get_file_length();
            let mut dw = Box::new(DefaultDiskWriter::new(&path)) as Box<dyn DiskWriter>;
            dw.open_file(length)?;
            let current_size = dw.size();

            if entry.needs_file_allocation() && current_size < length {
                let mut sub_iter = SingleFileAllocationIterator::new(dw, current_size, length);
                sub_iter.init();
                let mut sub: Box<dyn FileAllocationIterator> = Box::new(sub_iter);
                sub.allocate_chunk()?;
                self.file_alloc_iter = Some(sub);
                return Ok(());
            }

            // No allocation required for this entry.
            dw.close_file()?;
            self.entry_index += 1;
        }
        Ok(())
    }

    fn finished(&self) -> bool {
        self.entry_index >= self.entries.len()
            && self
                .file_alloc_iter
                .as_ref()
                .map_or(true, |f| f.finished())
    }

    fn get_current_length(&self) -> i64 {
        self.file_alloc_iter
            .as_ref()
            .map_or(0, |f| f.get_current_length())
    }

    fn get_total_length(&self) -> i64 {
        self.file_alloc_iter
            .as_ref()
            .map_or(0, |f| f.get_total_length())
    }
}