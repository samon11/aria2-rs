//! Metalink parser controller
//! Manages the transactional parsing of Metalink XML into MetalinkEntry objects.
//!
//! Migrated from aria2 `MetalinkParserController.h` / `MetalinkParserController.cc`.

use super::entry::{MetalinkEntry, FileEntry, Checksum, ChunkChecksum, Signature};
use super::resource::{MetalinkResource, ResourceType};
use super::metaurl::MetalinkMetaurl;
use super::util::escape_path;
use crate::message_digest::MessageDigest;

/// Result container returned by MetalinkParserController
#[derive(Debug, Clone, Default)]
pub struct Metalink {
    entries: Vec<MetalinkEntry>,
}

impl Metalink {
    pub fn new() -> Self {
        Metalink { entries: Vec::new() }
    }

    pub fn get_entries(&self) -> &Vec<MetalinkEntry> {
        &self.entries
    }

    pub fn add_entry(&mut self, entry: MetalinkEntry) {
        self.entries.push(entry);
    }
}

/// Controls the parsing of Metalink XML into MetalinkEntry objects.
#[derive(Debug, Clone, Default)]
pub struct MetalinkParserController {
    result: Metalink,
    current_entry: Option<MetalinkEntry>,
    base_uri: String,

    // Transaction state
    in_entry_transaction: bool,
    in_resource_transaction: bool,
    in_metaurl_transaction: bool,
    in_checksum_transaction: bool,
    in_chunk_checksum_transaction: bool,
    in_chunk_checksum_transaction_v4: bool,
    in_signature_transaction: bool,

    // Pending transaction data
    pending_resource: Option<MetalinkResource>,
    pending_metaurl: Option<MetalinkMetaurl>,
    pending_checksum: Option<Checksum>,
    /// v3 chunk checksum transaction. Piece hashes are collected as
    /// (order, digest) pairs and sorted by order at commit time, mirroring
    /// the C++ `tempChunkChecksums_` handling.
    pending_chunk_checksum: Option<ChunkChecksum>,
    temp_chunk_checksums: Vec<(u32, Vec<u8>)>,
    /// v4 chunk checksum transaction, kept separate from the v3 one just
    /// like the C++ `tChunkChecksum_` / `tChunkChecksumV4_` pair.
    pending_chunk_checksum_v4: Option<ChunkChecksum>,
    pending_signature: Option<Signature>,
}

impl MetalinkParserController {
    pub fn new() -> Self {
        MetalinkParserController {
            result: Metalink::new(),
            current_entry: None,
            base_uri: String::new(),
            in_entry_transaction: false,
            in_resource_transaction: false,
            in_metaurl_transaction: false,
            in_checksum_transaction: false,
            in_chunk_checksum_transaction: false,
            in_chunk_checksum_transaction_v4: false,
            in_signature_transaction: false,
            pending_resource: None,
            pending_metaurl: None,
            pending_checksum: None,
            pending_chunk_checksum: None,
            temp_chunk_checksums: Vec::new(),
            pending_chunk_checksum_v4: None,
            pending_signature: None,
        }
    }

    pub fn set_base_uri(&mut self, uri: &str) {
        self.base_uri = uri.to_string();
    }

    // ---- Entry transaction ----

    pub fn new_entry_transaction(&mut self) {
        self.current_entry = Some(MetalinkEntry::new());
        self.in_entry_transaction = true;
        // Reset any pending sub-transactions
        self.in_resource_transaction = false;
        self.in_metaurl_transaction = false;
        self.in_checksum_transaction = false;
        self.in_chunk_checksum_transaction = false;
        self.in_chunk_checksum_transaction_v4 = false;
        self.in_signature_transaction = false;
        self.pending_resource = None;
        self.pending_metaurl = None;
        self.pending_checksum = None;
        self.pending_chunk_checksum = None;
        self.temp_chunk_checksums = Vec::new();
        self.pending_chunk_checksum_v4 = None;
        self.pending_signature = None;
    }

    pub fn cancel_entry_transaction(&mut self) {
        self.current_entry = None;
        self.in_entry_transaction = false;
        // Cancel any pending sub-transactions
        self.cancel_resource_transaction();
        self.cancel_metaurl_transaction();
        self.cancel_checksum_transaction();
        self.cancel_chunk_checksum_transaction_v4();
        self.cancel_chunk_checksum_transaction();
        self.cancel_signature_transaction();
    }

    pub fn commit_entry_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        // Auto-commit any pending sub-transactions
        self.commit_resource_transaction();
        self.commit_metaurl_transaction();
        self.commit_checksum_transaction();
        self.commit_chunk_checksum_transaction_v4();
        self.commit_chunk_checksum_transaction();
        self.commit_signature_transaction();
        if let Some(entry) = self.current_entry.take() {
            self.result.add_entry(entry);
        }
        self.in_entry_transaction = false;
    }

    pub fn set_file_name_of_entry(&mut self, file_name: &str) {
        if let Some(ref mut entry) = self.current_entry {
            let escaped = escape_path(file_name);
            let length = entry.file.as_ref().map(|f| f.length).unwrap_or(0);
            entry.file = Some(FileEntry::new(escaped, length, 0));
        }
    }

    pub fn set_file_length_of_entry(&mut self, length: i64) {
        if let Some(ref mut entry) = self.current_entry {
            if let Some(ref mut file) = entry.file {
                file.length = length;
                entry.size_known = true;
            }
            // C++ no-ops when the file entry does not exist yet.
        }
    }

    pub fn set_version_of_entry(&mut self, version: &str) {
        if let Some(ref mut entry) = self.current_entry {
            entry.version = version.to_string();
        }
    }

    pub fn set_language_of_entry(&mut self, language: &str) {
        if let Some(ref mut entry) = self.current_entry {
            entry.languages.push(language.to_string());
        }
    }

    pub fn set_os_of_entry(&mut self, os: &str) {
        if let Some(ref mut entry) = self.current_entry {
            entry.oses.push(os.to_string());
        }
    }

    pub fn set_max_connections_of_entry(&mut self, max_connections: i32) {
        if let Some(ref mut entry) = self.current_entry {
            entry.max_connections = max_connections;
        }
    }

    // ---- Resource transaction ----

    pub fn new_resource_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_resource = Some(MetalinkResource::new());
        self.in_resource_transaction = true;
    }

    pub fn cancel_resource_transaction(&mut self) {
        self.pending_resource = None;
        self.in_resource_transaction = false;
    }

    pub fn commit_resource_transaction(&mut self) {
        if self.in_resource_transaction {
            if let Some(res) = self.pending_resource.take() {
                if res.rtype == ResourceType::Bittorrent {
                    // A BitTorrent resource is turned into a metaurl so that
                    // the .torrent file can be downloaded (and the dependent
                    // download can be deferred until it completes).
                    let mut metaurl = MetalinkMetaurl::new();
                    metaurl.url = res.url.clone();
                    metaurl.priority = res.priority;
                    metaurl.mediatype = MetalinkMetaurl::MEDIATYPE_TORRENT.to_string();
                    if let Some(ref mut entry) = self.current_entry {
                        entry.metaurls.push(metaurl);
                    }
                } else if let Some(ref mut entry) = self.current_entry {
                    entry.resources.push(res);
                }
            }
        }
        self.in_resource_transaction = false;
    }

    pub fn set_url_of_resource(&mut self, url: &str) {
        // Mirror C++ MetalinkParserController::setURLOfResource: join
        // against the base URI; on a successful split adopt the joined URI
        // and, when the type is still unknown (Metalink4Spec has no type
        // attribute), derive it from the URI scheme. On a failed split keep
        // the raw text.
        let joined = crate::uri::join_uri(&self.base_uri, url);
        match crate::uri_split::uri_split(&joined) {
            Ok(us) => {
                if let Some(ref mut res) = self.pending_resource {
                    res.url = joined.clone();
                    if res.rtype == ResourceType::Unknown {
                        use crate::uri_split::UriField;
                        let scheme = us.field_str(UriField::Scheme, &joined);
                        res.rtype = ResourceType::from_str(scheme);
                    }
                }
            }
            Err(()) => {
                if let Some(ref mut res) = self.pending_resource {
                    res.url = url.to_string();
                }
            }
        }
    }

    pub fn set_type_of_resource(&mut self, type_str: &str) {
        if let Some(ref mut res) = self.pending_resource {
            res.rtype = ResourceType::from_str(type_str);
        }
    }

    pub fn set_location_of_resource(&mut self, location: &str) {
        if let Some(ref mut res) = self.pending_resource {
            res.location = location.to_string();
        }
    }

    pub fn set_priority_of_resource(&mut self, priority: i32) {
        if let Some(ref mut res) = self.pending_resource {
            res.priority = priority;
        }
    }

    pub fn set_max_connections_of_resource(&mut self, max_connections: i32) {
        if let Some(ref mut res) = self.pending_resource {
            res.max_connections = max_connections;
        }
    }

    // ---- Metaurl transaction ----

    pub fn new_metaurl_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_metaurl = Some(MetalinkMetaurl::new());
        self.in_metaurl_transaction = true;
    }

    pub fn cancel_metaurl_transaction(&mut self) {
        self.pending_metaurl = None;
        self.in_metaurl_transaction = false;
    }

    pub fn commit_metaurl_transaction(&mut self) {
        if self.in_metaurl_transaction {
            if let Some(metaurl) = self.pending_metaurl.take() {
                // Only torrent mediatype metaurls are collected; other
                // mediatypes are silently dropped.
                if metaurl.mediatype == MetalinkMetaurl::MEDIATYPE_TORRENT {
                    if let Some(ref mut entry) = self.current_entry {
                        entry.metaurls.push(metaurl);
                    }
                }
            }
        }
        self.in_metaurl_transaction = false;
    }

    pub fn set_url_of_metaurl(&mut self, url: &str) {
        if self.pending_metaurl.is_none() {
            return;
        }
        // ENABLE_BITTORRENT: magnet links are taken verbatim.
        if crate::protocol_detector::ProtocolDetector::new().guess_torrent_magnet(url) {
            if let Some(ref mut metaurl) = self.pending_metaurl {
                metaurl.url = url.to_string();
            }
            return;
        }
        let resolved = self.resolve_uri(url);
        if let Some(ref mut metaurl) = self.pending_metaurl {
            metaurl.url = resolved;
        }
    }

    pub fn set_mediatype_of_metaurl(&mut self, mediatype: &str) {
        if let Some(ref mut metaurl) = self.pending_metaurl {
            metaurl.mediatype = mediatype.to_string();
        }
    }

    pub fn set_name_of_metaurl(&mut self, name: &str) {
        if let Some(ref mut metaurl) = self.pending_metaurl {
            metaurl.name = name.to_string();
        }
    }

    pub fn set_priority_of_metaurl(&mut self, priority: i32) {
        if let Some(ref mut metaurl) = self.pending_metaurl {
            metaurl.priority = priority;
        }
    }

    // ---- Checksum transaction ----

    pub fn new_checksum_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_checksum = Some(Checksum::new());
        self.in_checksum_transaction = true;
    }

    pub fn cancel_checksum_transaction(&mut self) {
        self.pending_checksum = None;
        self.in_checksum_transaction = false;
    }

    pub fn commit_checksum_transaction(&mut self) {
        if self.in_checksum_transaction {
            if let Some(cs) = self.pending_checksum.take() {
                if let Some(ref mut entry) = self.current_entry {
                    let stronger = match &entry.checksum {
                        None => true,
                        Some(existing) => {
                            MessageDigest::is_stronger(cs.get_hash_type(), existing.get_hash_type())
                        }
                    };
                    if stronger {
                        entry.checksum = Some(cs);
                    }
                }
            }
        }
        self.in_checksum_transaction = false;
    }

    pub fn set_type_of_checksum(&mut self, hash_type: &str) {
        let calgo = MessageDigest::get_canonical_hash_type(hash_type);
        if MessageDigest::supports(&calgo) {
            if let Some(ref mut cs) = self.pending_checksum {
                cs.set_hash_type(calgo);
            }
        } else {
            // Unsupported hash type: drop the whole transaction.
            self.cancel_checksum_transaction();
        }
    }

    pub fn set_hash_of_checksum(&mut self, hash: &str) {
        if !self.in_checksum_transaction {
            return;
        }
        let hash_type = self
            .pending_checksum
            .as_ref()
            .map(|cs| cs.get_hash_type().to_string())
            .unwrap_or_default();
        if MessageDigest::is_valid_hash(&hash_type, hash) {
            if let Some(ref mut cs) = self.pending_checksum {
                cs.set_digest(hex::decode(hash).unwrap_or_default());
            }
        } else {
            // Invalid hash: cancel the checksum transaction,
            // mirroring the C++ implementation.
            self.cancel_checksum_transaction();
        }
    }

    // ---- Chunk checksum transaction (v3) ----

    pub fn new_chunk_checksum_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_chunk_checksum = Some(ChunkChecksum::new());
        self.in_chunk_checksum_transaction = true;
        self.temp_chunk_checksums = Vec::new();
    }

    pub fn cancel_chunk_checksum_transaction(&mut self) {
        self.pending_chunk_checksum = None;
        self.in_chunk_checksum_transaction = false;
        self.temp_chunk_checksums = Vec::new();
    }

    pub fn commit_chunk_checksum_transaction(&mut self) {
        if self.in_chunk_checksum_transaction {
            // Sort the collected hashes by piece order before touching the
            // entry (mirrors the C++ `tempChunkChecksums_` handling).
            self.temp_chunk_checksums
                .sort_by_key(|(order, _)| *order);
            let hashes: Vec<Vec<u8>> = self
                .temp_chunk_checksums
                .iter()
                .map(|(_, bytes)| bytes.clone())
                .collect();
            if let Some(mut cc) = self.pending_chunk_checksum.take() {
                if let Some(ref mut entry) = self.current_entry {
                    let stronger = match &entry.chunk_checksum {
                        None => true,
                        Some(existing) => MessageDigest::is_stronger(
                            cc.get_hash_type(),
                            existing.get_hash_type(),
                        ),
                    };
                    if stronger {
                        cc.set_piece_hashes(hashes);
                        entry.chunk_checksum = Some(cc);
                    }
                }
            }
        }
        self.in_chunk_checksum_transaction = false;
        self.temp_chunk_checksums = Vec::new();
    }

    pub fn set_type_of_chunk_checksum(&mut self, hash_type: &str) {
        let calgo = MessageDigest::get_canonical_hash_type(hash_type);
        if MessageDigest::supports(&calgo) {
            if let Some(ref mut cc) = self.pending_chunk_checksum {
                cc.set_hash_type(calgo);
            }
        } else {
            self.cancel_chunk_checksum_transaction();
        }
    }

    pub fn set_length_of_chunk_checksum(&mut self, piece_length: i32) {
        if !self.in_chunk_checksum_transaction {
            return;
        }
        if piece_length > 0 {
            if let Some(ref mut cc) = self.pending_chunk_checksum {
                cc.set_piece_length(piece_length);
            }
        } else {
            self.cancel_chunk_checksum_transaction();
        }
    }

    /// Convenience form of the C++ `createNewHashOfChunkChecksum` /
    /// `setMessageDigestOfChunkChecksum` / `addHashOfChunkChecksum` trio:
    /// validates `hash` against the transaction's hash type and records it
    /// at `piece_index`. An invalid hash cancels the transaction.
    pub fn add_hash_of_chunk_checksum(&mut self, piece_index: u32, hash: &str) {
        if !self.in_chunk_checksum_transaction {
            return;
        }
        let hash_type = self
            .pending_chunk_checksum
            .as_ref()
            .map(|cc| cc.get_hash_type().to_string())
            .unwrap_or_default();
        if MessageDigest::is_valid_hash(&hash_type, hash) {
            self.temp_chunk_checksums
                .push((piece_index, hex::decode(hash).unwrap_or_default()));
        } else {
            self.cancel_chunk_checksum_transaction();
        }
    }

    // ---- Chunk checksum transaction (v4) ----

    pub fn new_chunk_checksum_transaction_v4(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_chunk_checksum_v4 = Some(ChunkChecksum::new());
        self.in_chunk_checksum_transaction_v4 = true;
    }

    pub fn cancel_chunk_checksum_transaction_v4(&mut self) {
        self.pending_chunk_checksum_v4 = None;
        self.in_chunk_checksum_transaction_v4 = false;
    }

    pub fn commit_chunk_checksum_transaction_v4(&mut self) {
        if self.in_chunk_checksum_transaction_v4 {
            if let Some(cc) = self.pending_chunk_checksum_v4.take() {
                if let Some(ref mut entry) = self.current_entry {
                    let stronger = match &entry.chunk_checksum {
                        None => true,
                        Some(existing) => {
                            MessageDigest::is_stronger(cc.get_hash_type(), existing.get_hash_type())
                        }
                    };
                    if stronger {
                        entry.chunk_checksum = Some(cc);
                    }
                }
            }
        }
        self.in_chunk_checksum_transaction_v4 = false;
    }

    pub fn set_type_of_chunk_checksum_v4(&mut self, hash_type: &str) {
        let calgo = MessageDigest::get_canonical_hash_type(hash_type);
        if MessageDigest::supports(&calgo) {
            if let Some(ref mut cc) = self.pending_chunk_checksum_v4 {
                cc.set_hash_type(calgo);
            }
        } else {
            self.cancel_chunk_checksum_transaction_v4();
        }
    }

    pub fn set_length_of_chunk_checksum_v4(&mut self, piece_length: i32) {
        if !self.in_chunk_checksum_transaction_v4 {
            return;
        }
        if piece_length > 0 {
            if let Some(ref mut cc) = self.pending_chunk_checksum_v4 {
                cc.set_piece_length(piece_length);
            }
        } else {
            self.cancel_chunk_checksum_transaction_v4();
        }
    }

    pub fn add_hash_of_chunk_checksum_v4(&mut self, hash: &str) {
        if !self.in_chunk_checksum_transaction_v4 {
            return;
        }
        let hash_type = self
            .pending_chunk_checksum_v4
            .as_ref()
            .map(|cc| cc.get_hash_type().to_string())
            .unwrap_or_default();
        if MessageDigest::is_valid_hash(&hash_type, hash) {
            if let Some(ref mut cc) = self.pending_chunk_checksum_v4 {
                cc.add_piece_hash(hex::decode(hash).unwrap_or_default());
            }
        } else {
            self.cancel_chunk_checksum_transaction_v4();
        }
    }

    // ---- Signature transaction ----

    pub fn new_signature_transaction(&mut self) {
        if self.current_entry.is_none() {
            return;
        }
        self.pending_signature = Some(Signature::new());
        self.in_signature_transaction = true;
    }

    pub fn cancel_signature_transaction(&mut self) {
        self.pending_signature = None;
        self.in_signature_transaction = false;
    }

    pub fn commit_signature_transaction(&mut self) {
        if self.in_signature_transaction {
            if let Some(sig) = self.pending_signature.take() {
                if let Some(ref mut entry) = self.current_entry {
                    entry.set_signature(sig);
                }
            }
        }
        self.in_signature_transaction = false;
    }

    pub fn set_type_of_signature(&mut self, sig_type: &str) {
        if let Some(ref mut sig) = self.pending_signature {
            sig.set_type(sig_type.to_string());
        }
    }

    pub fn set_file_of_signature(&mut self, file: &str) {
        if let Some(ref mut sig) = self.pending_signature {
            sig.set_file(file.to_string());
        }
    }

    pub fn set_body_of_signature(&mut self, body: &str) {
        if let Some(ref mut sig) = self.pending_signature {
            sig.set_body(body.to_string());
        }
    }

    // ---- Result ----

    pub fn get_result(&self) -> &Metalink {
        &self.result
    }

    // ---- Helpers ----

    fn resolve_uri(&self, uri: &str) -> String {
        // Mirror C++ MetalinkParserController::setURLOfResource /
        // setURLOfMetaurl: join against the base URI and keep the result
        // only if it parses as a URI; otherwise keep the raw text.
        let joined = crate::uri::join_uri(&self.base_uri, uri);
        if crate::uri_split::uri_split(&joined).is_ok() {
            joined
        } else {
            uri.to_string()
        }
    }
}