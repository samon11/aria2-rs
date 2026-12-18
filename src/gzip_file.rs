//! [`GZipFile`] – a file that transparently compresses/decompresses using
//! gzip.
//!
//! Migrated from aria2 `GZipFile.h` / `GZipFile.cc`.
//! Uses `flate2` as the sanctioned mapping for C++ zlib's `gzFile`.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;

/// Open mode for [`GZipFile`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GZipMode {
    /// Open for reading (decompress).
    Read,
    /// Open for writing (compress).
    Write,
}

/// A file handle that transparently applies gzip compression/decompression.
///
/// Mirrors the C++ `GZipFile` class which wraps zlib's `gzFile`.
/// In read mode, the entire decompressed content is loaded into memory
/// (matching typical aria2 usage where gzip files are small).
/// In write mode, data is compressed and written to disk.
pub struct GZipFile {
    mode: GZipMode,
    /// For read mode: all decompressed data.
    data: Vec<u8>,
    /// For read mode: current read position.
    read_pos: usize,
    /// For write mode: the compressing encoder.
    writer: Option<GzEncoder<File>>,
    path: String,
}

impl GZipFile {
    /// Opens a gzip file at the given path with the given mode.
    ///
    /// - `GZipMode::Read`: opens an existing gzip file and loads all
    ///   decompressed content into memory.
    /// - `GZipMode::Write`: creates/truncates a new gzip file for
    ///   compressed writing.
    pub fn open(path: &str, mode: GZipMode) -> io::Result<Self> {
        let mut gf = GZipFile {
            mode,
            data: Vec::new(),
            read_pos: 0,
            writer: None,
            path: path.to_string(),
        };

        match mode {
            GZipMode::Read => {
                let file = File::open(path)?;
                let mut decoder = MultiGzDecoder::new(file);
                decoder.read_to_end(&mut gf.data)?;
                Ok(gf)
            }
            GZipMode::Write => {
                // Create parent directories if needed.
                if let Some(parent) = Path::new(path).parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let file = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(path)?;
                let encoder = GzEncoder::new(file, Compression::default());
                gf.writer = Some(encoder);
                Ok(gf)
            }
        }
    }

    /// Returns true if the file is open and usable.
    pub fn is_open(&self) -> bool {
        match self.mode {
            GZipMode::Read => true,
            GZipMode::Write => self.writer.is_some(),
        }
    }

    /// Reads up to `buf.len()` bytes of decompressed data.
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.mode != GZipMode::Read {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "File not open for reading",
            ));
        }
        let avail = self.data.len() - self.read_pos;
        let n = std::cmp::min(avail, buf.len());
        if n > 0 {
            buf[..n].copy_from_slice(&self.data[self.read_pos..self.read_pos + n]);
            self.read_pos += n;
        }
        Ok(n)
    }

    /// Writes data to the gzip-compressed file.
    pub fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        match self.writer.as_mut() {
            Some(writer) => writer.write(data),
            None => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "File not open for writing",
            )),
        }
    }

    /// Reads a line (including the newline character) into `buf`.
    ///
    /// Returns the number of bytes read, or 0 if EOF.
    /// Mirrors C++ `IOFile::gets`: reads until '\n' or `buf.len()-1` chars,
    /// null-terminates the result.
    pub fn gets(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut total = 0;
        while self.read_pos < self.data.len() && total < buf.len() - 1 {
            let c = self.data[self.read_pos];
            self.read_pos += 1;
            total += 1;
            buf[total - 1] = c;
            if c == b'\n' {
                break;
            }
        }
        buf[total] = 0; // Null-terminate like C++ gets()
        Ok(total)
    }

    /// Reads a line (excluding the newline character) into `buf`.
    ///
    /// Returns the number of bytes read (not counting the newline), or 0
    /// if EOF. Mirrors C++ `IOFile::gets_n` / `readNoEol`.
    pub fn gets_n(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut total = 0;
        while self.read_pos < self.data.len() && total < buf.len() - 1 {
            let c = self.data[self.read_pos];
            self.read_pos += 1;
            if c == b'\n' {
                // Consume the newline but don't include it.
                break;
            }
            total += 1;
            buf[total - 1] = c;
        }
        buf[total] = 0; // Null-terminate
        Ok(total)
    }

    /// Returns true if the end of the decompressed stream has been reached.
    pub fn eof(&self) -> bool {
        self.read_pos >= self.data.len()
    }

    /// Closes the file, flushing any buffered data.
    pub fn close(&mut self) -> io::Result<()> {
        match self.mode {
            GZipMode::Read => Ok(()),
            GZipMode::Write => {
                if let Some(mut encoder) = self.writer.take() {
                    encoder.finish()?;
                }
                Ok(())
            }
        }
    }

    /// Returns the path of the underlying file.
    pub fn get_path(&self) -> &str {
        &self.path
    }
}

impl Drop for GZipFile {
    fn drop(&mut self) {
        let _ = self.close();
    }
}