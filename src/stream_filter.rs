//! Shared [`StreamFilter`] trait and [`SegmentWriter`] trait for the
//! stream-filter family (chunked decoding, gzip decoding, sink).
//!
//! Migrated from aria2 `StreamFilter.h`.

use crate::disk_writer::DiskWriter;
use crate::piece::Piece;
use crate::wr_disk_cache::WrDiskCache;

/// Minimal segment interface required by stream filters.
///
/// Mirrors the subset of `Segment` that `SinkStreamFilter`,
/// `ChunkedDecodingStreamFilter`, and `GZipDecodingStreamFilter` consume.
pub trait SegmentWriter {
    /// Total expected length of the segment (0 means unknown/unlimited).
    fn get_length(&self) -> i64;

    /// Number of bytes written so far.
    fn get_written_length(&self) -> i64;

    /// Current write position (offset into the output stream).
    fn get_position_to_write(&self) -> i64;

    /// Advance the written length by `bytes`.
    fn update_written_length(&mut self, bytes: i64);

    /// Mirror of the C++ `Segment::getPiece` accessor, but optional.
    ///
    /// The default implementation returns `None`, keeping this trait small
    /// and backwards compatible for mocks.
    fn get_piece(&self) -> Option<std::rc::Rc<std::cell::RefCell<Piece>>> {
        None
    }

    /// Mirror of the C++ `Segment::updateHash` API.
    ///
    /// The default implementation returns `true` for compatibility with
    /// existing mock segments.
    fn update_hash(&mut self, _begin: i64, _data: &[u8]) -> bool {
        true
    }

    /// Mirror of the C++ `Segment::isHashCalculated` API.
    fn is_hash_calculated(&self) -> bool {
        false
    }

    /// Mirror of the C++ `Segment::getDigest` API.
    fn get_digest(&mut self) -> Vec<u8> {
        Vec::new()
    }

    /// Mirror of the C++ `Segment::complete` API.
    fn complete(&self) -> bool {
        false
    }

    /// Mirror of the C++ `Segment::clear` API.
    ///
    /// The default implementation resets the written length but does not
    /// touch any piece.
    fn clear(&mut self) {
        // No piece to clear in the base trait.
    }

    /// Optional access to the global write-back disk cache, mirroring the
    /// C++ `SinkStreamFilter` integration with `WrDiskCache`.
    ///
    /// The default implementation returns `None`, keeping this trait small
    /// and backwards compatible.
    fn wr_disk_cache(&self) -> Option<std::rc::Rc<std::cell::RefCell<WrDiskCache>>> {
        None
    }
}

/// A simple mock segment for testing, mirroring the C++ `MockSegment`.
///
/// By default, `get_position_to_write()` returns 0, `get_length()` returns 0,
/// `get_written_length()` returns 0, and `update_written_length()` is a no-op —
/// matching the C++ `MockSegment` defaults.
///
/// Use [`MockSegment::with_position_tracking`] for tests that need sequential
/// write positions (e.g. the GZipDecodingStreamFilter test).
pub struct MockSegment {
    length: i64,
    written_length: i64,
    position_to_write: i64,
    track_position: bool,
}

impl MockSegment {
    /// Creates a new mock segment matching C++ `MockSegment` defaults
    /// (length=0, written=0, position=0, update is noop).
    pub fn new(length: i64) -> Self {
        MockSegment {
            length,
            written_length: 0,
            position_to_write: 0,
            track_position: false,
        }
    }

    /// Creates a mock segment that tracks write position (for tests that
    /// need sequential writes, like the GZipDecodingStreamFilter test).
    pub fn with_position_tracking(length: i64) -> Self {
        MockSegment {
            length,
            written_length: 0,
            position_to_write: 0,
            track_position: true,
        }
    }

    /// Sets the length (for tests that change it mid-test).
    pub fn set_length(&mut self, length: i64) {
        self.length = length;
    }
}

impl SegmentWriter for MockSegment {
    fn get_length(&self) -> i64 {
        self.length
    }

    fn get_written_length(&self) -> i64 {
        self.written_length
    }

    fn get_position_to_write(&self) -> i64 {
        if self.track_position {
            self.position_to_write
        } else {
            0
        }
    }

    fn update_written_length(&mut self, bytes: i64) {
        if self.track_position {
            self.position_to_write += bytes;
        }
        self.written_length += bytes;
    }
}

/// Interface for basic decoding / transformation of a byte stream.
///
/// Migrated from aria2 `StreamFilter`. Each filter may own a
/// *delegate* filter that it chains to (e.g. `ChunkedDecodingStreamFilter`
/// delegates decoded chunks to a `SinkStreamFilter`).
pub trait StreamFilter {
    /// Initialize the filter. Must be called before [`transform`](StreamFilter::transform).
    fn init(&mut self);

    /// Transform `inbuf` and write output to `out` via `segment`.
    ///
    /// Returns the number of bytes written to the output stream, or an
    /// error message if the input is malformed.
    fn transform(
        &mut self,
        out: &mut dyn DiskWriter,
        segment: &mut dyn SegmentWriter,
        inbuf: &[u8],
    ) -> Result<i64, String>;

    /// Returns `true` when the filter has finished processing.
    fn finished(&self) -> bool;

    /// Release any allocated resources.
    fn release(&mut self);

    /// Returns the human-readable name of this filter.
    fn get_name(&self) -> &str;

    /// Returns the number of input bytes processed in the last
    /// [`transform`](StreamFilter::transform) invocation.
    fn get_bytes_processed(&self) -> usize;
}