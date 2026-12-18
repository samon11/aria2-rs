//! Migrated from aria2 message_digest_helper.cc
//!
//! Helpers for computing digests of data and file ranges.

use crate::message_digest::MessageDigest;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

/// Computes the digest of the byte range [`offset`, `offset + length`) of
/// the file at `path` using the given digest instance.
///
/// Mirrors the C++ `MessageDigestHelper::digest` usage in
/// `MessageDigestHelperTest.cc` (which digests a byte range of a file
/// opened through a read-only `DefaultDiskWriter`); the Rust port takes a
/// path and reads the range directly.
pub fn digest_file_path(
    md: &mut MessageDigest,
    path: &str,
    offset: u64,
    length: u64,
) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    digest_from_file(md, &file, offset, length)
}

/// Computes the digest of the byte range [`offset`, `offset + length`) of
/// an open file using the given digest instance.
pub fn digest_from_file(
    md: &mut MessageDigest,
    file: &File,
    offset: u64,
    length: u64,
) -> io::Result<Vec<u8>> {
    // Seek on a File requires a mutable handle; clone the descriptor so
    // the caller's &File stays untouched.
    let mut file = file.try_clone()?;
    file.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; length as usize];
    file.read_exact(&mut buf)?;
    md.update(&buf);
    Ok(md.digest())
}

/// Computes the digest of an in-memory buffer using the given digest instance.
pub fn digest_data(md: &mut MessageDigest, data: &[u8]) -> Vec<u8> {
    md.update(data);
    md.digest()
}