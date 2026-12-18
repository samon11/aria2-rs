//! [`GZipEncoder`] – compresses data using gzip format.
//!
//! Migrated from aria2 `GZipEncoder.h` / `GZipEncoder.cc`.
//! Uses `flate2` as the sanctioned mapping for C++ zlib.

use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;

/// The canonical name of this encoder.
pub const NAME: &str = "GZipEncoder";

/// Compresses data using gzip format.
///
/// Mirrors the C++ `GZipEncoder` class. Call [`init`](GZipEncoder::init)
/// before use, then feed data via [`write`](GZipEncoder::write) or
/// [`write_str`](GZipEncoder::write_str), and finally call
/// [`str`](GZipEncoder::str) to get the compressed output.
pub struct GZipEncoder {
    encoder: Option<GzEncoder<Vec<u8>>>,
    internal_buf: Vec<u8>,
}

impl GZipEncoder {
    /// Creates a new, uninitialized encoder.
    pub fn new() -> Self {
        GZipEncoder {
            encoder: None,
            internal_buf: Vec::new(),
        }
    }

    /// Initializes the encoder for a new compression session.
    pub fn init(&mut self) {
        self.release();
        self.encoder = Some(GzEncoder::new(Vec::new(), Compression::default()));
        self.internal_buf.clear();
    }

    /// Feeds binary data to the compressor.
    ///
    /// Mirrors the C++ `write(const char* s, size_t length)` and
    /// `operator<<(const std::string& s)`.
    pub fn write(&mut self, data: &[u8]) -> Result<(), String> {
        match self.encoder.as_mut() {
            Some(enc) => {
                enc.write_all(data)
                    .map_err(|e| format!("deflate error: {}", e))?;
                Ok(())
            }
            None => Err("Encoder not initialized".to_string()),
        }
    }

    /// Feeds a string to the compressor.
    pub fn write_str(&mut self, s: &str) -> Result<(), String> {
        self.write(s.as_bytes())
    }

    /// Feeds an integer (converted to its decimal string representation)
    /// to the compressor.
    ///
    /// Mirrors the C++ `operator<<(int64_t i)`.
    pub fn write_i64(&mut self, i: i64) -> Result<(), String> {
        self.write_str(&i.to_string())
    }

    /// Finishes compression and returns the compressed output.
    ///
    /// Mirrors the C++ `str()` method. After this call, further calls to
    /// `write()` are not allowed.
    pub fn str(&mut self) -> Result<Vec<u8>, String> {
        match self.encoder.take() {
            Some(mut enc) => {
                let compressed = enc
                    .finish()
                    .map_err(|e| format!("deflate finish error: {}", e))?;
                self.internal_buf = compressed.clone();
                Ok(compressed)
            }
            None => Err("Encoder not initialized or already finished".to_string()),
        }
    }

    /// Releases any allocated resources.
    pub fn release(&mut self) {
        self.encoder = None;
        self.internal_buf.clear();
    }

    /// Returns the canonical name of this encoder.
    pub fn get_name(&self) -> &str {
        NAME
    }
}

impl Default for GZipEncoder {
    fn default() -> Self {
        Self::new()
    }
}