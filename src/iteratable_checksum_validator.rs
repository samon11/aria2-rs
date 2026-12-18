//! Migrated from aria2 `IteratableChecksumValidator.h` /
//! `IteratableChecksumValidator.cc`.
//!
//! Validates the whole downloaded file against a single expected digest.

use std::cell::RefCell;
use std::rc::Rc;

use crate::download_context::DownloadContext;
use crate::iteratable_validator::{IteratablePieceStorage, IteratableValidator, ValidationError};
use crate::message_digest::MessageDigest;

/// Size of the read buffer, C++ `std::array<unsigned char, 4_k> buf`.
const BUF_SIZE: usize = 4 * 1024;

/// Validates the downloaded file as a whole against the digest stored in the
/// [`DownloadContext`].
///
/// Mirrors the C++ `IteratableChecksumValidator`.
pub struct IteratableChecksumValidator {
    dctx: DownloadContext,
    piece_storage: Rc<RefCell<dyn IteratablePieceStorage>>,
    current_offset: i64,
    ctx: Option<MessageDigest>,
}

impl IteratableChecksumValidator {
    /// Creates a validator for `dctx` writing its result into
    /// `piece_storage`.
    pub fn new(
        dctx: DownloadContext,
        piece_storage: Rc<RefCell<dyn IteratablePieceStorage>>,
    ) -> Self {
        Self {
            dctx,
            piece_storage,
            current_offset: 0,
            ctx: None,
        }
    }

    /// The offset validated so far (C++ `getCurrentOffset`).
    pub fn get_current_offset(&self) -> i64 {
        self.current_offset
    }

    /// The total length of the download (C++ `getTotalLength`).
    pub fn get_total_length(&self) -> i64 {
        self.dctx.get_total_length() as i64
    }
}

impl IteratableValidator for IteratableChecksumValidator {
    fn init(&mut self) {
        self.current_offset = 0;
        // A digest context can only be created for a supported hash type;
        // C++ throws here, this port leaves `ctx` empty so that validation
        // simply fails instead.
        self.ctx = MessageDigest::create(&self.dctx.get_hash_type());
    }

    fn validate_chunk(&mut self) -> Result<(), ValidationError> {
        // Don't guard with !finished() to allow zero-length files to be
        // verified.
        let mut buf = [0u8; BUF_SIZE];
        let length = {
            let mut storage = self.piece_storage.borrow_mut();
            storage.read_data_drop_cache(&mut buf, self.current_offset)?
        };
        if let Some(ctx) = self.ctx.as_mut() {
            ctx.update(&buf[..length]);
        }
        self.current_offset += length as i64;
        if self.finished() {
            let actual_digest = self
                .ctx
                .as_mut()
                .map(|ctx| ctx.digest())
                .unwrap_or_default();
            if self.dctx.get_digest() == actual_digest.as_slice() {
                self.piece_storage.borrow_mut().mark_all_pieces_done();
                self.dctx.set_checksum_verified(true);
            } else {
                // C++ logs the expected/actual digests here and clears the
                // bitfield so that the download is no longer considered
                // finished.
                let num_pieces = self.dctx.get_num_pieces() as usize;
                let bitfield_length = num_pieces.div_ceil(8);
                self.piece_storage.borrow_mut().set_bitfield(
                    &vec![0u8; bitfield_length],
                    bitfield_length,
                );
            }
        }
        Ok(())
    }

    fn finished(&self) -> bool {
        self.current_offset >= self.dctx.get_total_length() as i64
    }

    fn current_offset(&self) -> i64 {
        self.current_offset
    }

    fn total_length(&self) -> i64 {
        self.dctx.get_total_length() as i64
    }
}
