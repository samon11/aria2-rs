//! Migrated from aria2 `IteratableChunkChecksumValidator.h` /
//! `IteratableChunkChecksumValidator.cc`.
//!
//! Validates every piece of a download against its expected hash.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bitfield::bitfield as bf;
use crate::download_context::DownloadContext;
use crate::iteratable_validator::{IteratablePieceStorage, IteratableValidator, ValidationError};
use crate::message_digest::MessageDigest;

/// Size of the read buffer, C++ `std::array<unsigned char, 4_k> buf`.
const BUF_SIZE: usize = 4 * 1024;

/// Validates the downloaded file piece by piece.
///
/// Mirrors the C++ `IteratableChunkChecksumValidator`.
///
/// The C++ class keeps a `BitfieldMan` for the pieces validated so far; the
/// migrated [`BitfieldMan`](crate::bitfield_man::BitfieldMan) does not expose
/// its raw bitfield, so this port keeps the bit vector itself and manipulates
/// it with the same MSB-first [`bitfield`](crate::bitfield) helpers.
pub struct IteratableChunkChecksumValidator {
    dctx: DownloadContext,
    piece_storage: Rc<RefCell<dyn IteratablePieceStorage>>,
    bitfield: Vec<u8>,
    current_index: usize,
    ctx: Option<MessageDigest>,
}

impl IteratableChunkChecksumValidator {
    /// Creates a validator for `dctx` writing its result into
    /// `piece_storage`.
    pub fn new(
        dctx: DownloadContext,
        piece_storage: Rc<RefCell<dyn IteratablePieceStorage>>,
    ) -> Self {
        let num_pieces = dctx.get_num_pieces() as usize;
        Self {
            dctx,
            piece_storage,
            bitfield: vec![0u8; num_pieces.div_ceil(8)],
            current_index: 0,
            ctx: None,
        }
    }

    /// The offset of the piece currently being validated (C++
    /// `getCurrentOffset`).
    pub fn get_current_offset(&self) -> i64 {
        self.current_index as i64 * self.dctx.get_piece_length() as i64
    }

    /// The total length of the download (C++ `getTotalLength`).
    pub fn get_total_length(&self) -> i64 {
        self.dctx.get_total_length() as i64
    }

    /// Hashes the piece at the current index and compares it against the
    /// expected hash (C++ `calculateActualChecksum`).
    fn calculate_actual_checksum(&mut self) -> Result<Vec<u8>, std::io::Error> {
        let offset = self.get_current_offset();
        // When validating the last piece
        let length = if self.current_index + 1 == self.dctx.get_num_pieces() as usize {
            self.dctx.get_total_length() as i64 - offset
        } else {
            self.dctx.get_piece_length() as i64
        };
        self.digest(offset, length as usize)
    }

    /// Hashes `[offset, offset + length)` (C++ `digest`).
    fn digest(&mut self, offset: i64, length: usize) -> Result<Vec<u8>, std::io::Error> {
        let mut buf = [0u8; BUF_SIZE];
        if let Some(ctx) = self.ctx.as_mut() {
            ctx.reset();
        }
        let mut offset = offset;
        let max = offset + length as i64;
        while offset < max {
            let want = std::cmp::min(BUF_SIZE as i64, max - offset) as usize;
            let read = {
                let mut storage = self.piece_storage.borrow_mut();
                storage.read_data_drop_cache(&mut buf[..want], offset)?
            };
            if read == 0 {
                // C++ throws DL_ABORT_EX("data is too short") here; the
                // caller turns that into an invalid piece.
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "data is too short",
                ));
            }
            if let Some(ctx) = self.ctx.as_mut() {
                ctx.update(&buf[..read]);
            }
            offset += read as i64;
        }
        Ok(self
            .ctx
            .as_mut()
            .map(|ctx| ctx.digest())
            .unwrap_or_default())
    }
}

impl IteratableValidator for IteratableChunkChecksumValidator {
    fn init(&mut self) {
        // A digest context can only be created for a supported hash type;
        // C++ throws here, this port leaves `ctx` empty so that validation
        // simply fails instead.
        self.ctx = MessageDigest::create(&self.dctx.get_piece_hash_type());
        for byte in self.bitfield.iter_mut() {
            *byte = 0;
        }
        self.current_index = 0;
    }

    fn validate_chunk(&mut self) -> Result<(), ValidationError> {
        if self.finished() {
            return Ok(());
        }
        match self.calculate_actual_checksum() {
            Ok(actual_checksum) => {
                if actual_checksum == self.dctx.get_piece_hash_bytes(self.current_index) {
                    bf::set_bit(&mut self.bitfield, self.current_index);
                } else {
                    // C++ logs EX_INVALID_CHUNK_CHECKSUM here.
                    bf::clear_bit(&mut self.bitfield, self.current_index);
                }
            }
            Err(_ex) => {
                // C++ catches the RecoverableException thrown by a short
                // read, logs it and continues with the piece marked invalid.
                bf::clear_bit(&mut self.bitfield, self.current_index);
            }
        }

        self.current_index += 1;
        if self.finished() {
            let bitfield_length = self.bitfield.len();
            self.piece_storage
                .borrow_mut()
                .set_bitfield(&self.bitfield, bitfield_length);
        }
        Ok(())
    }

    fn finished(&self) -> bool {
        self.current_index >= self.dctx.get_num_pieces() as usize
    }

    fn current_offset(&self) -> i64 {
        self.get_current_offset()
    }

    fn total_length(&self) -> i64 {
        self.get_total_length()
    }
}
