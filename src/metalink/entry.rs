//! Metalink entry types

use super::resource::MetalinkResource;
use super::metaurl::MetalinkMetaurl;

/// Represents a file entry in a Metalink
#[derive(Debug, Clone, Default)]
pub struct FileEntry {
    pub path: String,
    pub length: i64,
    pub offset: i64,
}

impl FileEntry {
    pub fn new(path: String, length: i64, offset: i64) -> Self {
        FileEntry { path, length, offset }
    }
}

/// Checksum information for a file
#[derive(Debug, Clone, Default)]
pub struct Checksum {
    hash_type: String,
    digest: Vec<u8>,
}

impl Checksum {
    pub fn new() -> Self {
        Checksum::default()
    }

    pub fn set_hash_type(&mut self, hash_type: String) {
        self.hash_type = hash_type;
    }

    pub fn get_hash_type(&self) -> &str {
        &self.hash_type
    }

    pub fn set_digest(&mut self, digest: Vec<u8>) {
        self.digest = digest;
    }

    pub fn get_digest(&self) -> &[u8] {
        &self.digest
    }
}

/// Chunk checksum information for a file
#[derive(Debug, Clone, Default)]
pub struct ChunkChecksum {
    hash_type: String,
    piece_length: i32,
    piece_hashes: Vec<Vec<u8>>,
}

impl ChunkChecksum {
    pub fn new() -> Self {
        ChunkChecksum::default()
    }

    pub fn set_hash_type(&mut self, hash_type: String) {
        self.hash_type = hash_type;
    }

    pub fn get_hash_type(&self) -> &str {
        &self.hash_type
    }

    pub fn set_piece_length(&mut self, piece_length: i32) {
        self.piece_length = piece_length;
    }

    pub fn get_piece_length(&self) -> i32 {
        self.piece_length
    }

    pub fn set_piece_hashes(&mut self, piece_hashes: Vec<Vec<u8>>) {
        self.piece_hashes = piece_hashes;
    }

    pub fn get_piece_hashes(&self) -> &Vec<Vec<u8>> {
        &self.piece_hashes
    }

    pub fn get_piece_hash(&self, index: usize) -> Option<&Vec<u8>> {
        self.piece_hashes.get(index)
    }

    pub fn count_piece_hash(&self) -> usize {
        self.piece_hashes.len()
    }

    pub fn add_piece_hash(&mut self, hash: Vec<u8>) {
        self.piece_hashes.push(hash);
    }
}

/// Signature information
#[derive(Debug, Clone, Default)]
pub struct Signature {
    sig_type: String,
    file: String,
    body: String,
}

impl Signature {
    pub fn new() -> Self {
        Signature::default()
    }

    pub fn set_type(&mut self, sig_type: String) {
        self.sig_type = sig_type;
    }

    pub fn get_type(&self) -> &str {
        &self.sig_type
    }

    pub fn set_file(&mut self, file: String) {
        self.file = file;
    }

    pub fn get_file(&self) -> &str {
        &self.file
    }

    pub fn set_body(&mut self, body: String) {
        self.body = body;
    }

    pub fn get_body(&self) -> &str {
        &self.body
    }
}

/// Represents a Metalink entry
#[derive(Debug, Clone, Default)]
pub struct MetalinkEntry {
    pub file: Option<FileEntry>,
    pub version: String,
    pub languages: Vec<String>,
    pub oses: Vec<String>,
    pub size_known: bool,
    pub resources: Vec<MetalinkResource>,
    pub metaurls: Vec<MetalinkMetaurl>,
    pub max_connections: i32,
    pub checksum: Option<Checksum>,
    pub chunk_checksum: Option<ChunkChecksum>,
    pub signature: Option<Signature>,
}

impl MetalinkEntry {
    pub fn new() -> Self {
        MetalinkEntry {
            file: None,
            version: String::new(),
            languages: Vec::new(),
            oses: Vec::new(),
            size_known: false,
            resources: Vec::new(),
            metaurls: Vec::new(),
            max_connections: -1,
            checksum: None,
            chunk_checksum: None,
            signature: None,
        }
    }

    pub fn get_path(&self) -> &str {
        self.file.as_ref().map(|f| f.path.as_str()).unwrap_or("")
    }

    pub fn get_length(&self) -> i64 {
        self.file.as_ref().map(|f| f.length).unwrap_or(0)
    }

    pub fn get_offset(&self) -> i64 {
        self.file.as_ref().map(|f| f.offset).unwrap_or(0)
    }

    pub fn pop_file(&mut self) -> Option<FileEntry> {
        self.file.take()
    }

    pub fn drop_unsupported_resource(&mut self) {
        self.resources.retain(|res| {
            matches!(res.rtype,
                super::resource::ResourceType::Ftp |
                super::resource::ResourceType::Http |
                super::resource::ResourceType::Https |
                super::resource::ResourceType::Bittorrent
            )
        });
    }

    pub fn reorder_resources_by_priority(&mut self) {
        self.resources.sort_by_key(|res| res.priority);
    }

    pub fn reorder_metaurls_by_priority(&mut self) {
        self.metaurls.sort_by_key(|metaurl| metaurl.priority);
    }

    pub fn contains_language(&self, lang: &str) -> bool {
        self.languages.iter().any(|l| l == lang)
    }

    pub fn contains_os(&self, os: &str) -> bool {
        self.oses.iter().any(|o| o == os)
    }

    pub fn set_location_priority(&mut self, locations: &[String], priority_to_add: i32) {
        for res in &mut self.resources {
            if locations.iter().any(|loc| loc == &res.location) {
                res.priority += priority_to_add;
            }
        }
    }

    pub fn set_protocol_priority(&mut self, protocol: &str, priority_to_add: i32) {
        for res in &mut self.resources {
            if protocol == res.get_type_string() {
                res.priority += priority_to_add;
            }
        }
    }

    pub fn set_signature(&mut self, signature: Signature) {
        self.signature = Some(signature);
    }

    pub fn get_signature(&self) -> Option<&Signature> {
        self.signature.as_ref()
    }

    pub fn pop_signature(&mut self) -> Option<Signature> {
        self.signature.take()
    }
}

/// Convert a vector of MetalinkEntry to FileEntry
pub fn to_file_entry(mut metalink_entries: Vec<MetalinkEntry>) -> Vec<FileEntry> {
    metalink_entries
        .iter_mut()
        .filter_map(|entry| entry.pop_file())
        .collect()
}