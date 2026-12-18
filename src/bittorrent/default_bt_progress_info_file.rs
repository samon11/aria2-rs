//! Persistent BitTorrent progress information.
//!
//! Migrated from aria2 `DefaultBtProgressInfoFile.h` /
//! `DefaultBtProgressInfoFile.cc`. The control file format is the same
//! binary layout: a two-byte version, a four-byte extension field, optional
//! info hash, piece geometry, upload length, bitfield, and in-flight pieces.

use std::cell::RefCell;
use std::rc::Rc;

use crate::bitfield_man::BitfieldMan;
use crate::bt_runtime::BtRuntime;
use crate::download_context::DownloadContext;
use crate::option::Options;
use crate::util;

/// Serialized representation of an in-flight piece.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PieceData {
    index: u64,
    length: u64,
    bitfield: Vec<u8>,
}

impl PieceData {
    pub fn new(index: u64, length: u64, bitfield: Vec<u8>) -> Self {
        Self {
            index,
            length,
            bitfield,
        }
    }

    pub fn get_index(&self) -> u64 {
        self.index
    }

    pub fn get_length(&self) -> u64 {
        self.length
    }

    pub fn get_bitfield(&self) -> &[u8] {
        &self.bitfield
    }

    pub fn get_bitfield_length(&self) -> usize {
        self.bitfield.len()
    }
}

/// Piece-storage operations required by the control-file serializer.
///
/// This is the narrow Rust interface corresponding to the C++
/// `PieceStorage` methods used by `DefaultBtProgressInfoFile`.
pub trait BtProgressPieceStorage {
    fn get_bitfield(&self) -> Vec<u8>;
    fn get_bitfield_length(&self) -> usize;
    fn set_bitfield(&mut self, bitfield: &[u8]) -> Result<(), String>;
    fn count_in_flight_piece(&self) -> usize;
    fn get_in_flight_pieces(&self) -> Vec<PieceData>;
    fn add_in_flight_pieces(&mut self, pieces: Vec<PieceData>) -> Result<(), String>;
}

/// Reads/writes the `.aria2` control file for a download.
pub struct DefaultBtProgressInfoFile {
    download_context: Rc<RefCell<DownloadContext>>,
    option: Option<Options>,
    filename: String,
}

impl DefaultBtProgressInfoFile {
    /// Creates a new control-file object. The file name is derived from the
    /// download context's base path and the `.aria2` suffix.
    pub fn new(
        download_context: Rc<RefCell<DownloadContext>>,
        option: Option<Options>,
    ) -> Self {
        let filename = create_filename(&download_context);
        Self {
            download_context,
            option,
            filename,
        }
    }

    /// Returns the control file name.
    pub fn get_filename(&self) -> &str {
        &self.filename
    }

    /// Recomputes the control file name from the current download context.
    pub fn update_filename(&mut self) {
        self.filename = create_filename(&self.download_context);
    }

    /// Saves the control file. When `bt_runtime` is present, this is treated
    /// as a BitTorrent download and the info hash / upload length are saved.
    pub fn save(
        &self,
        piece_storage: &mut dyn BtProgressPieceStorage,
        bt_runtime: Option<&BtRuntime>,
    ) -> Result<(), String> {
        let dctx = self.download_context.borrow();
        let torrent_download = bt_runtime.is_some();
        let mut out = Vec::new();

        out.extend_from_slice(&[0x00, 0x01]);
        let mut extension = [0u8; 4];
        if torrent_download {
            extension[3] = 1;
        }
        out.extend_from_slice(&extension);

        let mut info_hash = Vec::new();
        if torrent_download {
            let attrs = dctx
                .get_torrent_attrs()
                .ok_or("BitTorrent progress file requires torrent attributes")?;
            info_hash.extend_from_slice(&attrs.info_hash);
            if info_hash.len() != 20 {
                return Err(format!("Invalid info hash length: {}", info_hash.len()));
            }
            out.extend_from_slice(&(info_hash.len() as u32).to_be_bytes());
            out.extend_from_slice(&info_hash);
        } else {
            out.extend_from_slice(&0u32.to_be_bytes());
        }

        out.extend_from_slice(&(dctx.get_piece_length() as u32).to_be_bytes());
        out.extend_from_slice(&(dctx.get_total_length() as u64).to_be_bytes());
        let upload_length = bt_runtime.map_or(0, |runtime| {
            runtime.get_upload_length_at_startup() as u64
                + dctx.get_net_stat().get_session_upload_length()
        });
        out.extend_from_slice(&upload_length.to_be_bytes());

        let bitfield = piece_storage.get_bitfield();
        let bitfield_length = piece_storage.get_bitfield_length();
        if bitfield.len() != bitfield_length {
            return Err("Bitfield length does not match bitfield data".to_string());
        }
        out.extend_from_slice(&(bitfield_length as u32).to_be_bytes());
        out.extend_from_slice(&bitfield);

        let in_flight_pieces = piece_storage.get_in_flight_pieces();
        out.extend_from_slice(&(in_flight_pieces.len() as u32).to_be_bytes());
        for piece in &in_flight_pieces {
            out.extend_from_slice(&(piece.index as u32).to_be_bytes());
            out.extend_from_slice(&(piece.length as u32).to_be_bytes());
            out.extend_from_slice(&(piece.bitfield.len() as u32).to_be_bytes());
            out.extend_from_slice(&piece.bitfield);
        }
        drop(dctx);

        let temp_filename = format!("{}__temp", self.filename);
        std::fs::write(&temp_filename, &out)
            .map_err(|e| format!("Failed to write {}: {}", temp_filename, e))?;
        std::fs::rename(&temp_filename, &self.filename)
            .map_err(|e| format!("Failed to rename control file: {}", e))?;
        Ok(())
    }

    /// Loads the control file. Bitfield and in-flight state are restored when
    /// the saved piece length matches the current one. When it differs and
    /// `allow-piece-length-change` is enabled, the bitfield is converted and
    /// in-flight state is discarded.
    pub fn load(
        &self,
        piece_storage: &mut dyn BtProgressPieceStorage,
        bt_runtime: Option<&mut BtRuntime>,
    ) -> Result<(), String> {
        let data = std::fs::read(&self.filename)
            .map_err(|e| format!("Failed to read {}: {}", self.filename, e))?;
        let mut reader = FileReader::new(&data);

        let version_bytes = reader.read_array(2)?;
        let version = if version_bytes == [0x00, 0x00] {
            0
        } else if version_bytes == [0x00, 0x01] {
            1
        } else {
            return Err(format!(
                "Unsupported ctrl file version: {}",
                util::to_hex(version_bytes)
            ));
        };
        let big_endian = version >= 1;

        let extension = reader.read_array(4)?;
        let is_torrent_download = bt_runtime.is_some();
        let info_hash_check_enabled = (extension[3] & 1) != 0 && is_torrent_download;

        let info_hash_length = reader.read_u32(big_endian)? as usize;
        if info_hash_length > 20
            || (info_hash_length != 20 && info_hash_check_enabled)
        {
            return Err(format!("Invalid info hash length: {}", info_hash_length));
        }
        let saved_info_hash = reader.read_array(info_hash_length)?;
        if info_hash_check_enabled {
            let dctx = self.download_context.borrow();
            let attrs = dctx
                .get_torrent_attrs()
                .ok_or("Info hash check requires torrent attributes")?;
            if attrs.info_hash != saved_info_hash {
                return Err(format!(
                    "info hash mismatch. expected: {}, actual: {}",
                    util::to_hex(&attrs.info_hash),
                    util::to_hex(saved_info_hash)
                ));
            }
        }

        let saved_piece_length = reader.read_u32(big_endian)? as u64;
        if saved_piece_length == 0 {
            return Err("piece length must not be 0".to_string());
        }
        let total_length = reader.read_u64(big_endian)?;
        {
            let dctx = self.download_context.borrow();
            if total_length != dctx.get_total_length() {
                return Err(format!(
                    "total length mismatch. expected: {}, actual: {}",
                    dctx.get_total_length(),
                    total_length
                ));
            }
        }

        let upload_length = reader.read_u64(big_endian)?;
        if let Some(runtime) = bt_runtime {
            runtime.set_upload_length_at_startup(upload_length as i64);
        }

        let bitfield_length = reader.read_u32(big_endian)? as usize;
        let expected_bitfield_length =
            ((total_length + saved_piece_length - 1) / saved_piece_length + 7) / 8;
        if expected_bitfield_length as usize != bitfield_length {
            return Err(format!(
                "bitfield length mismatch. expected: {}, actual: {}",
                expected_bitfield_length, bitfield_length
            ));
        }
        let saved_bitfield = reader.read_array(bitfield_length)?;

        let current_piece_length = self.download_context.borrow().get_piece_length();
        if saved_piece_length == current_piece_length {
            piece_storage.set_bitfield(saved_bitfield)?;
            let num_in_flight = reader.read_u32(big_endian)? as usize;
            let mut pieces = Vec::with_capacity(num_in_flight);
            for _ in 0..num_in_flight {
                let index = reader.read_u32(big_endian)? as u64;
                if index >= self.download_context.borrow().get_num_pieces() {
                    return Err(format!("piece index out of range: {}", index));
                }
                let length = reader.read_u32(big_endian)? as u64;
                if length > saved_piece_length {
                    return Err(format!("piece length out of range: {}", length));
                }
                let piece_bitfield_length = reader.read_u32(big_endian)? as usize;
                let expected_piece_bitfield_length =
                    if length == 0 { 0 } else { ((length + 16 * 1024 - 1) / (16 * 1024)) as usize };
                if expected_piece_bitfield_length != piece_bitfield_length {
                    return Err(format!(
                        "piece bitfield length mismatch. expected: {}, actual: {}",
                        expected_piece_bitfield_length, piece_bitfield_length
                    ));
                }
                let bitfield = reader.read_array(piece_bitfield_length)?;
                pieces.push(PieceData::new(index, length, bitfield.to_vec()));
            }
            piece_storage.add_in_flight_pieces(pieces)?;
        } else {
            let num_in_flight = reader.read_u32(big_endian)? as usize;
            let src = bitfield_man_from_bytes(saved_piece_length, total_length, saved_bitfield)?;
            let allow_piece_length_change = self
                .option
                .as_ref()
                .map_or(false, |option| option.get_as_bool("allow-piece-length-change"));
            if (src.get_completed_length() != 0 || num_in_flight != 0)
                && !allow_piece_length_change
            {
                return Err(
                    "WARNING: Detected a change in piece length. You can proceed with \
                     --allow-piece-length-change=true, but you may lose some download progress."
                        .to_string(),
                );
            }
            let mut dest = BitfieldMan::new(current_piece_length as i64, total_length as i64);
            util::convert_bitfield(&mut dest, &src);
            piece_storage.set_bitfield(&bitfield_to_bytes(&dest))?;
        }
        Ok(())
    }
}

fn create_filename(download_context: &Rc<RefCell<DownloadContext>>) -> String {
    format!("{}.aria2", download_context.borrow().get_base_path())
}

fn bitfield_to_bytes(bitfield: &BitfieldMan) -> Vec<u8> {
    let length = bitfield.num_piece().div_ceil(8);
    let mut bytes = vec![0u8; length];
    for index in 0..bitfield.num_piece() {
        if bitfield.is_bit_set(index) {
            bytes[index / 8] |= 0x80 >> (index % 8);
        }
    }
    bytes
}

fn bitfield_man_from_bytes(
    piece_length: u64,
    total_length: u64,
    bytes: &[u8],
) -> Result<BitfieldMan, String> {
    let mut bitfield = BitfieldMan::new(piece_length as i64, total_length as i64);
    bitfield.clear_all_bit();
    for index in 0..bitfield.num_piece() {
        let byte_index = index / 8;
        if byte_index < bytes.len() && (bytes[byte_index] & (0x80 >> (index % 8))) != 0 {
            bitfield.set_bit(index);
        }
    }
    Ok(bitfield)
}

struct FileReader<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> FileReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn read_array(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(length)
            .ok_or("Control file length overflow")?;
        if end > self.data.len() {
            return Err(format!(
                "Unexpected end of control file at offset {}",
                self.offset
            ));
        }
        let result = &self.data[self.offset..end];
        self.offset = end;
        Ok(result)
    }

    fn read_u32(&mut self, big_endian: bool) -> Result<u32, String> {
        let bytes = self.read_array(4)?;
        Ok(if big_endian {
            u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        } else {
            u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
        })
    }

    fn read_u64(&mut self, big_endian: bool) -> Result<u64, String> {
        let bytes = self.read_array(8)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(bytes);
        Ok(if big_endian {
            u64::from_be_bytes(arr)
        } else {
            u64::from_le_bytes(arr)
        })
    }
}