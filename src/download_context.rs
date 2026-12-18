//! Migrated from aria2 `DownloadContext.h`.
//!
//! Holds the metadata describing a download (total length, piece length and
//! the list of files).

pub use crate::file_entry::FileEntry;
use crate::bittorrent::helper::TorrentAttribute;

/// Transfer statistics for a download (C++ `NetStat`).
#[derive(Debug, Clone, Copy, Default)]
pub struct NetStat {
    session_upload_length: u64,
    session_download_length: u64,
}

impl NetStat {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_upload(&mut self, length: u64) {
        self.session_upload_length += length;
    }

    pub fn update_download(&mut self, length: u64) {
        self.session_download_length += length;
    }

    pub fn get_session_upload_length(&self) -> u64 {
        self.session_upload_length
    }

    pub fn get_session_download_length(&self) -> u64 {
        self.session_download_length
    }
}

/// The context describing a single download.
#[derive(Debug, Clone, Default)]
pub struct DownloadContext {
    total_length: u64,
    piece_length: u64,
    files: Vec<FileEntry>,
    piece_hash_type: String,
    piece_hashes: Vec<String>,
    /// The BitTorrent TorrentAttribute, set when a torrent is loaded.
    torrent_attrs: Option<TorrentAttribute>,
    /// Explicit base path (C++ `basePath_`). When set, `get_base_path`
    /// returns this instead of the first file entry's path.
    base_path: Option<String>,
    /// Content type reported for the downloaded resource. This is additive
    /// Rust storage for `BtPostDownloadHandler`; aria2 keeps it on FileEntry.
    content_type: String,
    /// Transfer statistics (C++ `NetStat`).
    net_stat: NetStat,
    /// The digest of the whole download (C++ `digest_`), stored as the raw
    /// digest bytes.
    digest: Vec<u8>,
    /// The hash type used for the whole-download digest (C++ `hashType_`).
    hash_type: String,
    /// True once the checksum has been verified (C++ `checksumVerified_`).
    checksum_verified: bool,
}

impl DownloadContext {
    /// Creates a download context for a download of `total_length` bytes split
    /// into pieces of `piece_length` bytes.
    pub fn new(total_length: u64, piece_length: u64) -> Self {
        Self {
            total_length,
            piece_length,
            files: Vec::new(),
            piece_hash_type: String::new(),
            piece_hashes: Vec::new(),
            torrent_attrs: None,
            base_path: None,
            content_type: String::new(),
            net_stat: NetStat::new(),
            digest: Vec::new(),
            hash_type: String::new(),
            checksum_verified: false,
        }
    }

    /// Creates a download context with the given piece length, total length
    /// and output file path.
    pub fn with_params(piece_length: u64, total_length: u64, out: &str) -> Self {
        let mut files = Vec::new();
        if !out.is_empty() {
            files.push(FileEntry::new(out, total_length, 0));
        }
        Self {
            total_length,
            piece_length,
            files,
            piece_hash_type: String::new(),
            piece_hashes: Vec::new(),
            torrent_attrs: None,
            base_path: None,
            content_type: String::new(),
            net_stat: NetStat::new(),
            digest: Vec::new(),
            hash_type: String::new(),
            checksum_verified: false,
        }
    }

    /// Returns the number of pieces for this download.
    pub fn get_num_pieces(&self) -> u64 {
        if self.piece_length == 0 {
            0
        } else {
            self.total_length.div_ceil(self.piece_length)
        }
    }

    /// Sets the piece length in bytes.
    pub fn set_piece_length(&mut self, length: u64) {
        self.piece_length = length;
    }

    /// Returns the total download length in bytes.
    pub fn get_length(&self) -> u64 {
        self.total_length
    }

    /// Returns the total download length in bytes (alias for get_length).
    pub fn get_total_length(&self) -> u64 {
        self.total_length
    }

    /// Returns the piece length in bytes.
    pub fn get_piece_length(&self) -> u64 {
        self.piece_length
    }

    /// Finds a file entry by offset.
    ///
    /// The `index` field of each file entry is interpreted as its starting
    /// offset, matching the layout used by the migrated C++ tests.
    pub fn find_file_entry_by_offset(&self, offset: u64) -> Option<&FileEntry> {
        self.files.iter().find(|entry| {
            let start = entry.index.max(0) as u64;
            offset >= start && offset < start.saturating_add(entry.length)
        })
    }

    /// Sets the file entries.
    ///
    /// Mirrors C++ `DownloadContext::setFileEntries`: each entry's `index`
    /// field acts as its starting offset, and the context's total length is
    /// derived from the entries (`C++ getTotalLength() ==
    /// fileEntries_.back()->getLastOffset()`).
    pub fn set_file_entries(&mut self, mut entries: Vec<FileEntry>) {
        let mut offset = 0i64;
        for entry in &mut entries {
            if entry.length == 0 && entry.index == 0 {
                entry.offset = offset;
            } else {
                entry.offset = entry.index.max(0);
            }
            offset = entry.offset.saturating_add(entry.length as i64);
        }
        if !entries.is_empty() {
            self.total_length = offset.max(0) as u64;
        }
        self.files = entries;
    }

    /// Sets the piece hash type and the piece hashes.
    pub fn set_piece_hashes(&mut self, hash_type: &str, hashes: &[String]) {
        self.piece_hash_type = hash_type.to_string();
        self.piece_hashes = hashes.to_vec();
    }

    /// Returns a shared reference to the first file entry, if any.
    pub fn get_first_file_entry(&self) -> Option<&FileEntry> {
        self.files.first()
    }

    /// Returns a mutable reference to the first file entry, if any.
    pub fn get_first_file_entry_mut(&mut self) -> Option<&mut FileEntry> {
        self.files.first_mut()
    }

    /// Returns the file entries belonging to this download.
    pub fn get_file_entries(&self) -> &[FileEntry] {
        &self.files
    }

    /// Returns a mutable slice of the file entries belonging to this download.
    pub fn get_file_entries_mut(&mut self) -> &mut [FileEntry] {
        &mut self.files
    }

    /// Returns the raw hash of the piece at `index`.
    pub fn get_piece_hash(&self, index: usize) -> String {
        self.piece_hashes.get(index).cloned().unwrap_or_default()
    }

    /// Returns the raw bytes of the piece hash at `index`.
    ///
    /// [`get_piece_hash`](Self::get_piece_hash) hands the hash out as a
    /// `String` that stores one raw byte per `char` (the migration's Latin-1
    /// convention for C++ `std::string` payloads, see
    /// [`bittorrent::helper`](crate::bittorrent::helper)); this converts it
    /// back to the original digest bytes.
    pub fn get_piece_hash_bytes(&self, index: usize) -> Vec<u8> {
        self.piece_hashes
            .get(index)
            .map(|hash| hash.chars().map(|c| c as u8).collect())
            .unwrap_or_default()
    }

    /// Sets the hash type and the raw digest of the whole download (C++
    /// `DownloadContext::setDigest`).
    pub fn set_digest(&mut self, hash_type: &str, digest: &[u8]) {
        self.hash_type = hash_type.to_string();
        self.digest = digest.to_vec();
    }

    /// Returns the raw digest bytes of the whole download (C++
    /// `DownloadContext::getDigest`).
    pub fn get_digest(&self) -> &[u8] {
        &self.digest
    }

    /// Returns the hash type used for the whole-download digest (C++
    /// `DownloadContext::getHashType`).
    pub fn get_hash_type(&self) -> String {
        self.hash_type.clone()
    }

    /// Records whether the checksum has been verified (C++
    /// `DownloadContext::setChecksumVerified`).
    pub fn set_checksum_verified(&mut self, verified: bool) {
        self.checksum_verified = verified;
    }

    /// Returns true once the checksum has been verified (C++
    /// `DownloadContext::isChecksumVerified`).
    pub fn is_checksum_verified(&self) -> bool {
        self.checksum_verified
    }

    /// Returns the hash type used for piece hashes, e.g. "sha-1".
    pub fn get_piece_hash_type(&self) -> String {
        self.piece_hash_type.clone()
    }

    /// Returns the base path of the download.
    ///
    /// If an explicit base path has been set (via [`set_base_path`]), returns
    /// that. Otherwise returns the first file entry's path (or empty string
    /// if there are no file entries). Mirrors C++ `DownloadContext::getBasePath`.
    pub fn get_base_path(&self) -> String {
        if let Some(ref bp) = self.base_path {
            return bp.clone();
        }
        self.files
            .first()
            .map(|entry| entry.path.clone())
            .unwrap_or_default()
    }

    /// Sets the explicit base path (C++ `DownloadContext::setBasePath`).
    pub fn set_base_path(&mut self, base_path: &str) {
        self.base_path = Some(base_path.to_string());
    }

    /// Sets the file path of the file entry at `index`.
    ///
    /// `index` is 1-based, matching the C++ `DownloadContext::setFilePathWithIndex`
    /// where index starts from 1.
    pub fn set_file_path_with_index(&mut self, index: usize, path: &str) {
        if index >= 1 {
            if let Some(entry) = self.files.get_mut(index - 1) {
                entry.set_path(path);
            }
        }
    }

    /// Sets the BitTorrent TorrentAttribute (C++ `DownloadContext::setAttribute(CTX_ATTR_BT, ...)`).
    pub fn set_torrent_attrs(&mut self, attrs: TorrentAttribute) {
        self.torrent_attrs = Some(attrs);
    }

    /// Returns a reference to the BitTorrent TorrentAttribute, if set.
    pub fn get_torrent_attrs(&self) -> Option<&TorrentAttribute> {
        self.torrent_attrs.as_ref()
    }

    /// Returns a mutable reference to the BitTorrent TorrentAttribute, if set.
    pub fn get_torrent_attrs_mut(&mut self) -> Option<&mut TorrentAttribute> {
        self.torrent_attrs.as_mut()
    }

    /// Returns true when BitTorrent attributes are present (C++
    /// `hasAttribute(CTX_ATTR_BT)`).
    pub fn has_torrent_attrs(&self) -> bool {
        self.torrent_attrs.is_some()
    }

    /// Sets the content type associated with this download.
    pub fn set_content_type(&mut self, content_type: &str) {
        self.content_type = content_type.to_string();
    }

    /// Returns the content type associated with this download.
    pub fn get_content_type(&self) -> &str {
        &self.content_type
    }

    /// Returns the download's transfer statistics.
    pub fn get_net_stat(&self) -> &NetStat {
        &self.net_stat
    }

    /// Returns a mutable reference to the download's transfer statistics.
    pub fn get_net_stat_mut(&mut self) -> &mut NetStat {
        &mut self.net_stat
    }

    /// Selects which files to download based on the given segments.
    ///
    /// Port of C++ `DownloadContext::setFileFilter`. The segment list holds
    /// 1-based file indices; if the list is empty or there is only a single
    /// file entry, every entry is requested.
    pub fn set_file_filter(&mut self, sgl: &crate::seg_list::SegList<i32>) {
        if !sgl.has_next() || self.files.len() == 1 {
            for entry in &mut self.files {
                entry.set_requested(true);
            }
            return;
        }
        let mut sgl = sgl.clone();
        let len = self.files.len();
        let mut i = 0usize;
        while i < len && sgl.has_next() {
            let idx = (sgl.peek() - 1).max(0) as usize;
            if i == idx {
                self.files[i].set_requested(true);
                sgl.next_i32();
            } else if i < idx {
                self.files[i].set_requested(false);
            }
            i += 1;
        }
        while i < len {
            self.files[i].set_requested(false);
            i += 1;
        }
    }
}
