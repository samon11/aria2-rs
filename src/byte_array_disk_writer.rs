//! In-memory [`DiskWriter`] backed by a byte vector.
//!
//! Migrated from aria2 `ByteArrayDiskWriter.h` / `ByteArrayDiskWriter.cc`. The
//! backing buffer is wrapped in an `Rc<RefCell<Vec<u8>>>` so tests (and the
//! owning adaptor) can share and inspect the accumulated data.

use std::cell::RefCell;
use std::rc::Rc;

use crate::disk_writer::DiskWriter;

/// Default maximum number of bytes the writer accepts: 15 MiB.
pub const DEFAULT_MAX_LENGTH: usize = 15 * 1024 * 1024;

/// A [`DiskWriter`] that stores all data in memory.
pub struct ByteArrayDiskWriter {
    buf: Rc<RefCell<Vec<u8>>>,
    max_length: usize,
}

impl ByteArrayDiskWriter {
    /// Creates a writer with a fresh empty buffer.
    pub fn new() -> Self {
        ByteArrayDiskWriter::with_buffer(Rc::new(RefCell::new(Vec::new())))
    }

    /// Creates a writer sharing the given buffer.
    pub fn with_buffer(buf: Rc<RefCell<Vec<u8>>>) -> Self {
        ByteArrayDiskWriter {
            buf,
            max_length: DEFAULT_MAX_LENGTH,
        }
    }

    /// Returns the backing buffer handle.
    pub fn get_buffer(&self) -> Rc<RefCell<Vec<u8>>> {
        Rc::clone(&self.buf)
    }

    /// Returns the current contents as a (lossy) string.
    pub fn get_string(&self) -> String {
        String::from_utf8_lossy(&self.buf.borrow()).into_owned()
    }

    /// Replaces the current contents with `s`.
    pub fn set_string(&self, s: &str) {
        *self.buf.borrow_mut() = s.as_bytes().to_vec();
    }
}

impl Default for ByteArrayDiskWriter {
    fn default() -> Self {
        ByteArrayDiskWriter::new()
    }
}

impl DiskWriter for ByteArrayDiskWriter {
    fn init_and_open_file(&mut self, _total_length: i64) -> std::io::Result<()> {
        self.buf.borrow_mut().clear();
        Ok(())
    }

    fn open_file(&mut self, _total_length: i64) -> std::io::Result<()> {
        Ok(())
    }

    fn close_file(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn open_existing_file(&mut self, total_length: i64) -> std::io::Result<()> {
        self.open_file(total_length)
    }

    fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()> {
        let offset = offset as usize;
        if offset.saturating_add(data.len()) > self.max_length {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Maximum length exceeded.",
            ));
        }
        {
            let mut buf = self.buf.borrow_mut();
            let len = buf.len();
            if len < offset {
                // Fill the hole with zero bytes.
                buf.resize(offset, 0);
            }
            if buf.len() < offset + data.len() {
                buf.resize(offset + data.len(), 0);
            }
            buf[offset..offset + data.len()].copy_from_slice(data);
        }
        Ok(())
    }

    fn read_data(&mut self, out: &mut [u8], offset: i64) -> std::io::Result<usize> {
        let offset = offset as usize;
        let buf = self.buf.borrow();
        let avail = buf.len().saturating_sub(offset);
        let n = std::cmp::min(avail, out.len());
        if n > 0 {
            out[..n].copy_from_slice(&buf[offset..offset + n]);
        }
        Ok(n)
    }

    fn size(&self) -> i64 {
        self.buf.borrow().len() as i64
    }

    fn truncate(&mut self, length: i64) -> std::io::Result<()> {
        let len = length as usize;
        let mut buf = self.buf.borrow_mut();
        if buf.len() > len {
            buf.truncate(len);
        } else {
            buf.resize(len, 0);
        }
        Ok(())
    }

    fn allocate(&mut self, offset: i64, length: i64, _sparse: bool) -> std::io::Result<()> {
        let end = (offset + length) as usize;
        let mut buf = self.buf.borrow_mut();
        if buf.len() < end {
            buf.resize(end, 0);
        }
        Ok(())
    }
}
