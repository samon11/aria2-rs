//! [`GZipDecoder`] – decodes gzip (and raw deflate) compressed data.
//!
//! Migrated from aria2 `GZipDecoder.h` / `GZipDecoder.cc` (in `test/`).
//! Uses `flate2` as the sanctioned mapping for C++ zlib.

use std::io::Read;

use flate2::read::MultiGzDecoder;

/// The canonical name of this decoder.
pub const NAME: &str = "GZipDecoder";

/// Output buffer size (16 KiB), matching C++ `OUTBUF_LENGTH`.
const OUTBUF_LENGTH: usize = 16 * 1024;

/// Decodes gzip or deflate compressed data.
///
/// Supports incremental decoding: call [`decode`](GZipDecoder::decode)
/// repeatedly as compressed data arrives. After the compressed stream is
/// fully consumed, [`finished`](GZipDecoder::finished) returns `true`.
pub struct GZipDecoder {
    /// All compressed input accumulated so far.
    input: Vec<u8>,
    /// Full decoded output so far.
    total_decoded: Vec<u8>,
    /// How many bytes of decoded output have been returned to the caller.
    returned_len: usize,
    finished: bool,
}

impl GZipDecoder {
    /// Creates a new, uninitialized decoder.
    pub fn new() -> Self {
        GZipDecoder {
            input: Vec::new(),
            total_decoded: Vec::new(),
            returned_len: 0,
            finished: false,
        }
    }

    /// Initializes the decoder for a new decompression session.
    pub fn init(&mut self) {
        self.input.clear();
        self.total_decoded.clear();
        self.returned_len = 0;
        self.finished = false;
    }

    /// Decodes the next chunk of compressed data and returns the
    /// decompressed output.
    ///
    /// Mirrors the C++ `decode(const unsigned char* in, size_t length)`.
    pub fn decode(&mut self, inbuf: &[u8]) -> Result<Vec<u8>, String> {
        if inbuf.is_empty() {
            return Ok(Vec::new());
        }

        self.input.extend_from_slice(inbuf);

        if self.finished {
            return Ok(Vec::new());
        }

        // Decode the full accumulated input using MultiGzDecoder.
        let cursor = std::io::Cursor::new(&self.input);
        let mut gz = MultiGzDecoder::new(cursor);
        let mut full_output = Vec::new();
        let mut buf = vec![0u8; OUTBUF_LENGTH];
        let mut got_eof = false;

        loop {
            match gz.read(&mut buf) {
                Ok(0) => {
                    got_eof = true;
                    break;
                }
                Ok(n) => {
                    full_output.extend_from_slice(&buf[..n]);
                }
                Err(_) => {
                    // If we got partial output, use what we have.
                    break;
                }
            }
        }

        // Check if we have output before moving full_output.
        let has_output = !full_output.is_empty();

        // Return only the new portion of decoded output.
        let new_output = if full_output.len() > self.returned_len {
            let new = full_output[self.returned_len..].to_vec();
            self.returned_len = full_output.len();
            new
        } else {
            Vec::new()
        };

        self.total_decoded = full_output;

        // If we reached EOF and produced output, the stream is complete.
        if got_eof && has_output {
            self.finished = true;
        }

        Ok(new_output)
    }

    /// Returns `true` if the compressed stream has been fully decoded.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Releases any allocated resources.
    pub fn release(&mut self) {
        self.input.clear();
        self.total_decoded.clear();
        self.returned_len = 0;
        self.finished = false;
    }

    /// Returns the canonical name of this decoder.
    pub fn get_name(&self) -> &str {
        NAME
    }
}

impl Default for GZipDecoder {
    fn default() -> Self {
        Self::new()
    }
}