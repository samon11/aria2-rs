//! Migrated from aria2 `IteratableValidator.h`.
//!
//! The validator interface, plus the small piece of the C++ `PieceStorage`
//! interface that the iteratable checksum validators actually use.

/// Errors that can abort a [`IteratableValidator::validate_chunk`] call.
///
/// The C++ validators signal a failed read by throwing a
/// `RecoverableException`/`DlAbortEx`; the chunk checksum validator catches it
/// and keeps going, while the whole-file checksum validator lets it propagate.
#[derive(Debug)]
pub enum ValidationError {
    /// Reading the downloaded data failed.
    Io(std::io::Error),
}

impl From<std::io::Error> for ValidationError {
    fn from(err: std::io::Error) -> Self {
        ValidationError::Io(err)
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValidationError::Io(err) => write!(f, "checksum validation read error: {err}"),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Interface to validate downloaded files chunk by chunk.
///
/// Mirrors the C++ `IteratableValidator`. Call [`init`](Self::init) before the
/// first [`validate_chunk`](Self::validate_chunk) call, then keep calling
/// [`validate_chunk`](Self::validate_chunk) until [`finished`](Self::finished)
/// returns true.
pub trait IteratableValidator {
    /// Prepares the validator for a fresh run.
    fn init(&mut self);

    /// Validates the next chunk. C++ throws on a failed read; the error is
    /// returned here instead.
    fn validate_chunk(&mut self) -> Result<(), ValidationError>;

    /// Returns true when every chunk has been validated.
    fn finished(&self) -> bool;

    /// The offset up to which the data has been consumed.
    fn current_offset(&self) -> i64;

    /// The total length of the download being validated.
    fn total_length(&self) -> i64;
}

/// The subset of the C++ `PieceStorage` interface the iteratable checksum
/// validators rely on.
///
/// Mirrors the `PieceStorage` methods used by
/// `IteratableChecksumValidator` and `IteratableChunkChecksumValidator`:
/// reading the downloaded bytes through the disk adaptor, and publishing the
/// validation result back to the storage.
pub trait IteratablePieceStorage {
    /// Reads up to `buf.len()` bytes at `offset`, dropping the OS cache for
    /// the range (C++ `PieceStorage::getDiskAdaptor()->readDataDropCache`).
    ///
    /// The migrated [`DiskAdaptor`](crate::disk_adaptor::DiskAdaptor) has no
    /// separate cache-dropping step (`DefaultDiskWriter::drop_cache` is a
    /// no-op by default), so this maps to `DiskAdaptor::read_data`.
    fn read_data_drop_cache(
        &mut self,
        buf: &mut [u8],
        offset: i64,
    ) -> Result<usize, std::io::Error>;

    /// Marks every piece as downloaded (C++ `markAllPiecesDone`).
    fn mark_all_pieces_done(&mut self);

    /// Replaces the piece bitfield and records the pieces as seen
    /// (C++ `setBitfield`).
    fn set_bitfield(&mut self, bitfield: &[u8], bitfield_length: usize);
}
