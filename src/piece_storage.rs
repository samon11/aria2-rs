//! Migrated from aria2 `PieceStorage.h`.
//!
//! Abstraction over the storage that owns the downloaded pieces. The real
//! interface is much larger; only the members required by the current tests
//! are stubbed here.

/// Storage for downloaded pieces.
///
/// The C++ original is a large abstract class; this trait is intentionally
/// minimal and will grow as more of the API is migrated.
pub trait PieceStorage {
    /// Returns the number of bytes that have been downloaded successfully.
    fn completed_length(&self) -> u64;
}