//! [`GZipDecodingStreamFilter`] – a [`StreamFilter`] that decompresses
//! gzip data and delegates the decoded output to an inner filter.
//!
//! Migrated from aria2 `GZipDecodingStreamFilter.h` /
//! `GZipDecodingStreamFilter.cc`.

use std::io::Read;

use flate2::read::MultiGzDecoder;

use crate::disk_writer::DiskWriter;
use crate::stream_filter::{SegmentWriter, StreamFilter};

/// The canonical name of this filter.
pub const NAME: &str = "GZipDecodingStreamFilter";

/// Output buffer size (16 KiB), matching C++ `OUTBUF_LENGTH`.
const OUTBUF_LENGTH: usize = 16 * 1024;

/// Decodes gzip (and deflate) compressed data in a streaming fashion,
/// delegating decoded chunks to an inner [`StreamFilter`] (typically a
/// [`SinkStreamFilter`](crate::sink_stream_filter::SinkStreamFilter)).
pub struct GZipDecodingStreamFilter {
    delegate: Option<Box<dyn StreamFilter>>,
    /// All compressed input accumulated so far.
    input: Vec<u8>,
    /// Full decoded output so far.
    total_decoded: Vec<u8>,
    /// How many bytes of decoded output have been delegated.
    delegated_len: usize,
    finished: bool,
    bytes_processed: usize,
}

impl GZipDecodingStreamFilter {
    /// Creates a new filter with an optional delegate.
    pub fn new(delegate: Option<Box<dyn StreamFilter>>) -> Self {
        GZipDecodingStreamFilter {
            delegate,
            input: Vec::new(),
            total_decoded: Vec::new(),
            delegated_len: 0,
            finished: false,
            bytes_processed: 0,
        }
    }
}

impl StreamFilter for GZipDecodingStreamFilter {
    fn init(&mut self) {
        self.input.clear();
        self.total_decoded.clear();
        self.delegated_len = 0;
        self.finished = false;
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
        self.bytes_processed = 0;

        if inbuf.is_empty() {
            return Ok(0);
        }

        self.input.extend_from_slice(inbuf);

        if self.finished {
            self.bytes_processed = inbuf.len();
            return Ok(0);
        }

        // Decode the full accumulated input.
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
                    break;
                }
            }
        }

        // Delegate only the new portion of decoded output.
        let new_len = full_output.len();
        let mut outlen: i64 = 0;

        if new_len > self.delegated_len {
            let new_data = &full_output[self.delegated_len..new_len];
            if let Some(ref mut d) = self.delegate {
                outlen = d.transform(out, segment, new_data)?;
            }
            self.delegated_len = new_len;
        }

        // Check if we have output before moving full_output.
        let has_output = !full_output.is_empty();

        self.total_decoded = full_output;

        if got_eof && has_output {
            self.finished = true;
        }

        self.bytes_processed = inbuf.len();
        Ok(outlen)
    }

    fn finished(&self) -> bool {
        if !self.finished {
            return false;
        }
        match &self.delegate {
            Some(d) => d.finished(),
            None => true,
        }
    }

    fn release(&mut self) {
        self.input.clear();
        self.total_decoded.clear();
        self.delegated_len = 0;
        self.finished = false;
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