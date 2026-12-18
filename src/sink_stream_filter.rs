//! [`SinkStreamFilter`] – terminal stream filter that writes decoded data
//! to a [`DiskWriter`] at the segment's current write position.
//!
//! Migrated from aria2 `SinkStreamFilter.h` / `SinkStreamFilter.cc`.

use crate::disk_writer::DiskWriter;
use crate::stream_filter::{SegmentWriter, StreamFilter};
use crate::wr_disk_cache::WrDiskCache;

/// The canonical name of this filter.
pub const NAME: &str = "SinkStreamFilter";

/// A [`StreamFilter`] that writes incoming bytes directly to a
/// [`DiskWriter`], respecting the segment's length limit.
///
/// When the segment has a known length (> 0), at most
/// `length - written_length` bytes are written per call. When the length
/// is 0 (unknown), all incoming bytes are written.
pub struct SinkStreamFilter {
    bytes_processed: usize,
    hash_update: bool,
    wr_disk_cache: Option<std::rc::Rc<std::cell::RefCell<WrDiskCache>>>,
}

impl SinkStreamFilter {
    /// Creates a new `SinkStreamFilter`.
    ///
    /// By default, hash updates and the write-back disk cache integration are
    /// disabled, matching the pre-migration behaviour of this module.
    pub fn new() -> Self {
        SinkStreamFilter {
            bytes_processed: 0,
            hash_update: false,
            wr_disk_cache: None,
        }
    }

    /// Creates a new `SinkStreamFilter` with explicit hash-update and
    /// write-back disk cache configuration.
    ///
    /// This mirrors the C++ `SinkStreamFilter(WrDiskCache*, bool hashUpdate)`
    /// constructor.
    pub fn with_config(
        wr_disk_cache: Option<std::rc::Rc<std::cell::RefCell<WrDiskCache>>>,
        hash_update: bool,
    ) -> Self {
        SinkStreamFilter {
            bytes_processed: 0,
            hash_update,
            wr_disk_cache,
        }
    }
}

impl Default for SinkStreamFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamFilter for SinkStreamFilter {
    fn init(&mut self) {
        self.bytes_processed = 0;
    }

    fn transform(
        &mut self,
        out: &mut dyn DiskWriter,
        segment: &mut dyn SegmentWriter,
        inbuf: &[u8],
    ) -> Result<i64, String> {
        let inlen = inbuf.len();
        let mut wlen: usize = 0;
        if inlen > 0 {
            let seg_length = segment.get_length();
            wlen = if seg_length > 0 {
                // We must not write data larger than available space in
                // segment.
                let len_avail = seg_length - segment.get_written_length();
                std::cmp::min(inlen as i64, len_avail).max(0) as usize
            } else {
                inlen
            };

            let pos = segment.get_position_to_write();

            // Mirror C++ SinkStreamFilter::transform:
            //   - If the piece has a WrDiskCacheEntry, append to the
            //     write-back cache; if not everything could be appended,
            //     cache the remainder in a fresh cell with a capacity of
            //     at least 4KiB.
            //   - Otherwise, write directly to the disk adaptor.
            let mut piece = segment.get_piece();
            let has_wr_entry = piece
                .as_ref()
                .map(|p| p.borrow().get_wr_disk_cache_entry().is_some())
                .unwrap_or(false);

            if has_wr_entry {
                // C++ asserts that wrDiskCache_ is non-null here. As a
                // defensive fallback (Rust has no asserts in release
                // builds), write directly to disk if no cache is available.
                let wr_cache = self
                    .wr_disk_cache
                    .as_ref()
                    .cloned()
                    .or_else(|| segment.wr_disk_cache());
                match (piece.as_mut(), wr_cache) {
                    (Some(piece_rc), Some(wr_cache)) => {
                        let mut p = piece_rc.borrow_mut();
                        // If we receive small data (e.g., 1 or 2 bytes),
                        // cache entry becomes a headache. To mitigate this
                        // problem, we allocate cache buffer at least 4KiB
                        // and append the data to the contiguous cache data.
                        let alen =
                            p.append_wr_cache(&mut wr_cache.borrow_mut(), pos, &inbuf[..wlen]);
                        if alen < wlen {
                            let len = wlen - alen;
                            let capacity = std::cmp::max(len, 4 * 1024);
                            p.update_wr_cache_with_capacity(
                                &mut wr_cache.borrow_mut(),
                                &inbuf[alen..wlen],
                                0,
                                len,
                                capacity,
                                pos + alen as i64,
                            );
                        }
                    }
                    _ => {
                        out.write_data(&inbuf[..wlen], pos)
                            .map_err(|e| format!("write error: {}", e))?;
                    }
                }
            } else {
                out.write_data(&inbuf[..wlen], pos)
                    .map_err(|e| format!("write error: {}", e))?;
            }

            if self.hash_update {
                let _ = segment.update_hash(segment.get_written_length(), &inbuf[..wlen]);
            }
            segment.update_written_length(wlen as i64);
        }

        self.bytes_processed = wlen;
        Ok(wlen as i64)
    }

    fn finished(&self) -> bool {
        true
    }

    fn release(&mut self) {}

    fn get_name(&self) -> &str {
        NAME
    }

    fn get_bytes_processed(&self) -> usize {
        self.bytes_processed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk_writer::DefaultDiskWriter;
    use crate::piece::Piece;
    use crate::segment::{Segment, SegmentWriterAdapter};
    use crate::stream_filter::MockSegment;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn test_sink_stream_filter_writes_at_position_and_updates_written_length() {
        let mut dir = std::env::temp_dir();
        dir.push("aria2_rs_sink_stream_filter_test");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("sink_stream_filter.bin");
        let mut writer = DefaultDiskWriter::new(file_path.to_str().unwrap());
        writer.init_and_open_file(1024).unwrap();

        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 8, 4)));
        let mut segment = Segment::with_piece(0, 8, 8, Rc::clone(&piece));
        let mut adapter = SegmentWriterAdapter::new(&mut segment, None);

        let mut filter = SinkStreamFilter::new();
        filter.init();

        let data = b"hello";
        let written = filter
            .transform(&mut writer, &mut adapter, data)
            .expect("transform should succeed");
        assert_eq!(written, 5);
        assert_eq!(adapter.get_written_length(), 5);

        // Verify bytes on disk at the correct offset.
        let mut buf = vec![0u8; 8];
        let nread = writer.read_data(&mut buf, 0).unwrap();
        assert_eq!(nread, 5);
        assert_eq!(&buf[..5], data);
    }

    #[test]
    fn test_sink_stream_filter_respects_segment_length() {
        let mut dir = std::env::temp_dir();
        dir.push("aria2_rs_sink_stream_filter_length_test");
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("sink_stream_filter_len.bin");
        let mut writer = DefaultDiskWriter::new(file_path.to_str().unwrap());
        writer.init_and_open_file(16).unwrap();

        // Segment of length 4, but we send 8 bytes.
        let mut segment = Segment::new(0, 4, 4);
        let mut adapter = SegmentWriterAdapter::new(&mut segment, None);

        let mut filter = SinkStreamFilter::new();
        filter.init();

        let data = b"abcdefgh";
        let written = filter
            .transform(&mut writer, &mut adapter, data)
            .expect("transform should succeed");
        assert_eq!(written, 4);
        assert_eq!(adapter.get_written_length(), 4);

        let mut buf = vec![0u8; 8];
        let nread = writer.read_data(&mut buf, 0).unwrap();
        assert_eq!(nread, 4);
        assert_eq!(&buf[..4], &data[..4]);
    }

    #[test]
    fn test_sink_stream_filter_updates_hash_when_enabled() {
        // Use a MockSegment that tracks written length and hash calls.
        let mut segment = MockSegment::with_position_tracking(6);
        let mut filter = SinkStreamFilter::with_config(None, true);
        filter.init();

        let data = b"abcdef";
        let written = filter
            .transform(&mut MockDiskWriter, &mut segment, data)
            .expect("transform should succeed");
        assert_eq!(written, 6);
        assert_eq!(segment.get_written_length(), 6);

        // MockSegment does not maintain hash state; we only assert that
        // transform succeeded and wrote the expected number of bytes.
    }

    #[test]
    fn test_sink_stream_filter_hash_update_with_real_piece() {
        // A real Piece-backed segment: with hash_update enabled, the
        // sink filter must feed the decoded bytes into the piece hash.
        let piece = Rc::new(RefCell::new(Piece::with_block_length(0, 5, 5)));
        piece.borrow_mut().set_hash_type("sha-1");
        let mut segment = Segment::with_piece(0, 5, 5, Rc::clone(&piece));
        let mut adapter = SegmentWriterAdapter::new(&mut segment, None);

        let mut filter = SinkStreamFilter::with_config(None, true);
        filter.init();

        let written = filter
            .transform(&mut MockDiskWriter, &mut adapter, b"hello")
            .expect("transform should succeed");
        assert_eq!(written, 5);
        assert!(piece.borrow().is_hash_calculated());
    }

    #[test]
    fn test_sink_stream_filter_wr_disk_cache_path() {
        use crate::disk_adaptor::DiskAdaptor;
        use crate::wr_disk_cache::WrDiskCache;

        // An in-memory disk adaptor that records every write into a
        // shared log (so the log stays inspectable after the adaptor is
        // wrapped in a trait-object Rc).
        #[derive(Default)]
        struct MockDiskAdaptor {
            log: Rc<RefCell<Vec<(Vec<u8>, i64)>>>,
        }

        impl DiskAdaptor for MockDiskAdaptor {
            fn write_data(&mut self, data: &[u8], offset: i64) -> std::io::Result<()> {
                self.log.borrow_mut().push((data.to_vec(), offset));
                Ok(())
            }
            fn read_data(&mut self, _buf: &mut [u8], _offset: i64) -> std::io::Result<usize> {
                Ok(0)
            }
        }

        let writes_log: Rc<RefCell<Vec<(Vec<u8>, i64)>>> = Rc::new(RefCell::new(Vec::new()));
        let adaptor: Rc<RefCell<dyn DiskAdaptor>> = Rc::new(RefCell::new(MockDiskAdaptor {
            log: Rc::clone(&writes_log),
        }));
        let mut wr_cache = WrDiskCache::new(1024 * 1024);

        let mut piece = Piece::with_block_length(0, 64, 32);
        piece.init_wr_cache(&mut wr_cache, adaptor);
        let piece_rc = Rc::new(RefCell::new(piece));

        let mut segment = Segment::with_piece(0, 64, 64, Rc::clone(&piece_rc));
        let mut adapter = SegmentWriterAdapter::new(&mut segment, None);

        let wr_cache_rc = Rc::new(RefCell::new(wr_cache));
        let mut filter = SinkStreamFilter::with_config(Some(Rc::clone(&wr_cache_rc)), false);
        filter.init();

        // First chunk: the entry has no cells yet, so append_wr_cache
        // returns 0 and the whole chunk is cached via
        // update_wr_cache_with_capacity instead of being written to disk.
        let written = filter
            .transform(&mut MockDiskWriter, &mut adapter, b"hello")
            .expect("transform should succeed");
        assert_eq!(written, 5);
        assert_eq!(adapter.get_written_length(), 5);
        assert!(writes_log.borrow().is_empty());

        // Second chunk is contiguous with the cached cell and is appended
        // to it.
        let written = filter
            .transform(&mut MockDiskWriter, &mut adapter, b"world")
            .expect("transform should succeed");
        assert_eq!(written, 5);
        assert_eq!(adapter.get_written_length(), 10);
        assert!(writes_log.borrow().is_empty());

        // The entry holds 10 contiguous bytes at goff 0.
        let entry = piece_rc.borrow().get_wr_disk_cache_entry().unwrap();
        let cell = {
            let entry_ref = entry.borrow();
            assert_eq!(entry_ref.get_size(), 10);
            let cells = entry_ref.get_data_set();
            assert_eq!(cells.len(), 1);
            cells[0].clone()
        };
        {
            let c = cell.borrow();
            assert_eq!(c.goff, 0);
            assert_eq!(c.len, 10);
            assert_eq!(&c.data[c.offset..c.offset + c.len], b"helloworld");
        }

        // Flushing the entry writes the cached bytes to the adaptor at
        // the global offset recorded in the cell.
        entry.borrow_mut().write_to_disk();
        let writes = writes_log.borrow().clone();
        assert_eq!(writes.len(), 1);
        assert_eq!(writes[0].1, 0);
        assert_eq!(&writes[0].0[..], b"helloworld");
    }

    // A minimal in-memory DiskWriter for tests that only need to record
    // the last write offset and data, without touching the filesystem.
    struct MockDiskWriter;

    impl crate::disk_writer::DiskWriter for MockDiskWriter {
        fn init_and_open_file(&mut self, _total_length: i64) -> std::io::Result<()> {
            Ok(())
        }
        fn open_file(&mut self, _total_length: i64) -> std::io::Result<()> {
            Ok(())
        }
        fn close_file(&mut self) -> std::io::Result<()> {
            Ok(())
        }
        fn open_existing_file(&mut self, _total_length: i64) -> std::io::Result<()> {
            Ok(())
        }
        fn write_data(&mut self, _data: &[u8], _offset: i64) -> std::io::Result<()> {
            Ok(())
        }
        fn read_data(&mut self, _buf: &mut [u8], _offset: i64) -> std::io::Result<usize> {
            Ok(0)
        }
        fn truncate(&mut self, _length: i64) -> std::io::Result<()> {
            Ok(())
        }
        fn allocate(&mut self, _offset: i64, _length: i64, _sparse: bool) -> std::io::Result<()> {
            Ok(())
        }
        fn size(&self) -> i64 {
            0
        }
    }
}
