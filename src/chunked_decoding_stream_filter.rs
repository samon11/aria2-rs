//! [`ChunkedDecodingStreamFilter`] – decodes HTTP/1.1 chunked transfer
//! encoding (RFC 2616 §3.6.1) and delegates decoded chunks to an inner
//! [`StreamFilter`].
//!
//! Migrated from aria2 `ChunkedDecodingStreamFilter.h` /
//! `ChunkedDecodingStreamFilter.cc`.

use crate::disk_writer::DiskWriter;
use crate::stream_filter::{SegmentWriter, StreamFilter};

/// The canonical name of this filter.
pub const NAME: &str = "ChunkedDecodingStreamFilter";

/// State machine states, mirroring the C++ anonymous enum.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
enum State {
    PrevChunkSize = 0,
    ChunkSize,
    ChunkExtension,
    PrevChunkSizeLf,
    Chunk,
    PrevChunkCr,
    PrevChunkLf,
    PrevTrailer,
    Trailer,
    PrevTrailerLf,
    PrevEndCr,
    PrevEndLf,
    ChunksComplete,
}

/// Convert a single hex digit character to its numeric value.
fn hex_char_to_uint(ch: u8) -> u8 {
    match ch {
        b'0'..=b'9' => ch - b'0',
        b'a'..=b'f' => ch - b'a' + 10,
        b'A'..=b'F' => ch - b'A' + 10,
        _ => 0,
    }
}

/// Returns true if `c` is a hexadecimal digit.
fn is_hex_digit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// Decodes HTTP/1.1 chunked transfer encoding.
///
/// The filter parses the chunk-size line (hex digits, optional extensions
/// after `;`), reads the chunk data, and delegates each chunk to an inner
/// [`StreamFilter`] (typically a [`SinkStreamFilter`]).
pub struct ChunkedDecodingStreamFilter {
    delegate: Option<Box<dyn StreamFilter>>,
    state: State,
    chunk_size: i64,
    chunk_remaining: i64,
    bytes_processed: usize,
}

impl ChunkedDecodingStreamFilter {
    /// Creates a new filter with an optional delegate.
    pub fn new(delegate: Option<Box<dyn StreamFilter>>) -> Self {
        ChunkedDecodingStreamFilter {
            delegate,
            state: State::PrevChunkSize,
            chunk_size: 0,
            chunk_remaining: 0,
            bytes_processed: 0,
        }
    }
}

impl StreamFilter for ChunkedDecodingStreamFilter {
    fn init(&mut self) {
        self.state = State::PrevChunkSize;
        self.chunk_size = 0;
        self.chunk_remaining = 0;
        self.bytes_processed = 0;
        if let Some(ref mut d) = self.delegate {
            d.init();
        }
    }

    fn transform(
        &mut self,
        out: &mut dyn DiskWriter,
        segment: &mut dyn SegmentWriter,
        inbuf: &[u8],
    ) -> Result<i64, String> {
        let mut outlen: i64 = 0;
        let inlen = inbuf.len();
        let mut i: usize = 0;

        while i < inlen {
            let c = inbuf[i];
            match self.state {
                State::PrevChunkSize => {
                    if is_hex_digit(c) {
                        self.chunk_size = hex_char_to_uint(c) as i64;
                        self.state = State::ChunkSize;
                    } else {
                        return Err("Bad chunk size: not hex string".to_string());
                    }
                }
                State::ChunkSize => {
                    if is_hex_digit(c) {
                        // Check for overflow: bits 59-62 must not be set
                        if self.chunk_size & 0x7800_0000_0000_0000 != 0 {
                            return Err("Too big chunk size".to_string());
                        }
                        self.chunk_size <<= 4;
                        self.chunk_size += hex_char_to_uint(c) as i64;
                    } else if c == b';' {
                        self.state = State::ChunkExtension;
                    } else if c == b'\r' {
                        self.state = State::PrevChunkSizeLf;
                    } else {
                        return Err("Bad chunk size: not hex string".to_string());
                    }
                }
                State::ChunkExtension => {
                    if c == b'\r' {
                        self.state = State::PrevChunkSizeLf;
                    }
                    // Other characters in the extension are ignored.
                }
                State::PrevChunkSizeLf => {
                    if c == b'\n' {
                        self.chunk_remaining = self.chunk_size;
                        if self.chunk_size == 0 {
                            self.state = State::PrevTrailer;
                        } else {
                            self.state = State::Chunk;
                        }
                    } else {
                        return Err(
                            "Bad chunk encoding: missing LF at the end of chunk size".to_string()
                        );
                    }
                }
                State::Chunk => {
                    let readlen =
                        std::cmp::min(self.chunk_remaining, (inlen - i) as i64);
                    let readlen = readlen as usize;
                    if let Some(ref mut d) = self.delegate {
                        outlen += d
                            .transform(out, segment, &inbuf[i..i + readlen])?;
                    }
                    self.chunk_remaining -= readlen as i64;
                    i += readlen;
                    if self.chunk_remaining == 0 {
                        self.state = State::PrevChunkCr;
                    }
                    // Skip the for-loop increment since we already advanced i.
                    continue;
                }
                State::PrevChunkCr => {
                    if c == b'\r' {
                        self.state = State::PrevChunkLf;
                    } else {
                        return Err(
                            "Bad chunk encoding: missing CR at the end of chunk".to_string()
                        );
                    }
                }
                State::PrevChunkLf => {
                    if c == b'\n' {
                        if self.chunk_size == 0 {
                            self.state = State::PrevTrailer;
                        } else {
                            self.chunk_size = 0;
                            self.chunk_remaining = 0;
                            self.state = State::PrevChunkSize;
                        }
                    } else {
                        return Err(
                            "Bad chunk encoding: missing LF at the end of chunk".to_string()
                        );
                    }
                }
                State::PrevTrailer => {
                    if c == b'\r' {
                        // No trailer – next byte should be '\n' to end chunks.
                        self.state = State::PrevEndLf;
                    } else {
                        self.state = State::Trailer;
                    }
                }
                State::Trailer => {
                    if c == b'\r' {
                        self.state = State::PrevTrailerLf;
                    }
                    // Other trailer characters are consumed.
                }
                State::PrevTrailerLf => {
                    if c == b'\n' {
                        self.state = State::PrevTrailer;
                    } else {
                        return Err(
                            "Bad chunk encoding: missing LF at the end of trailer".to_string()
                        );
                    }
                }
                State::PrevEndCr => {
                    // Unused in current state machine (kept for completeness).
                    let _ = c;
                }
                State::PrevEndLf => {
                    if c == b'\n' {
                        self.state = State::ChunksComplete;
                        // Stop processing further input (goto fin in C++).
                        i += 1;
                        break;
                    } else {
                        return Err(
                            "Bad chunk encoding: missing LF at the end of chunks".to_string()
                        );
                    }
                }
                State::ChunksComplete => {
                    // Already complete – stop.
                    break;
                }
            }
            i += 1;
        }

        self.bytes_processed = i;
        Ok(outlen)
    }

    fn finished(&self) -> bool {
        if self.state != State::ChunksComplete {
            return false;
        }
        match &self.delegate {
            Some(d) => d.finished(),
            None => true,
        }
    }

    fn release(&mut self) {
        if let Some(ref mut d) = self.delegate {
            d.release();
        }
    }

    fn get_name(&self) -> &str {
        NAME
    }

    fn get_bytes_processed(&self) -> usize {
        self.bytes_processed
    }
}