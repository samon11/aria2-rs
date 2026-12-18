//! Wrapper base class intended to provide fopen/fclose/fread/fwrite/fgets
//! functionality.
//!
//! Migrated from aria2 `IOFile.h`.

/// A trait abstracting buffered text/binary file I/O.
pub trait IOFile {
    /// Reads up to `count` bytes into `buf`, returning the number of bytes
    /// actually read.
    fn read(&mut self, buf: &mut [u8]) -> usize;

    /// Writes the contents of `buf`, returning the number of bytes written.
    fn write(&mut self, buf: &[u8]) -> usize;

    /// Reads a single line (fgets semantics): at most `size - 1` bytes, stopping
    /// after a `'\n'` (inclusive) or EOF. Returns `None` at EOF with no data.
    fn gets(&mut self, size: usize) -> Option<Vec<u8>>;

    /// Like [`IOFile::gets`], but a trailing `'\n'` is stripped.
    fn getsn(&mut self, size: usize) -> Option<Vec<u8>>;

    /// Flushes any buffered data. Returns 0 on success.
    fn flush(&mut self) -> i32;

    /// Closes the file. Returns 0 on success.
    fn close(&mut self) -> i32;

    /// Returns `true` if the file is not open or the EOF flag is set.
    fn eof(&self) -> bool;

    /// Returns `true` if the underlying file is open and no error occurred.
    fn is_valid(&self) -> bool;

    /// Returns `true` if the file is currently open.
    fn is_open(&self) -> bool;
}

/// Mode for reading.
pub const READ: &str = "rb";
/// Mode for writing.
pub const WRITE: &str = "wb";
/// Mode for append.
pub const APPEND: &str = "ab";
