//! Migrated from aria2 Signature.cc
//!
//! Represents a BitTorrent tracker signature ("signature include" / si=
//! parameter in announce URLs).

/// A BitTorrent tracker signature.
///
/// Mirrors the C++ `Signature` class: a hash type, the signature file path
/// and the signature body, with `save` delegating to `util::saveAs`.
#[derive(Debug, Clone, Default)]
pub struct Signature {
    hash_type: String,
    file: String,
    body: String,
}

impl Signature {
    /// Creates an empty signature.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the hash type (e.g. "rsa-sha256").
    pub fn set_type(&mut self, hash_type: &str) {
        self.hash_type = hash_type.to_string();
    }

    /// Returns the hash type.
    pub fn get_type(&self) -> &str {
        &self.hash_type
    }

    /// Sets the signature file path.
    pub fn set_file(&mut self, file: &str) {
        self.file = file.to_string();
    }

    /// Returns the signature file path.
    pub fn get_file(&self) -> &str {
        &self.file
    }

    /// Sets the signature body.
    pub fn set_body(&mut self, body: &str) {
        self.body = body.to_string();
    }

    /// Returns the signature body.
    pub fn get_body(&self) -> &str {
        &self.body
    }

    /// Saves the signature to `filepath`.
    ///
    /// Mirrors the C++ `Signature::save`, which delegates to
    /// `util::saveAs`: creates a NEW file and writes the body. Returns
    /// `false` if the file already exists (or otherwise cannot be created),
    /// `true` on success.
    pub fn save(&self, filepath: &str) -> bool {
        use std::fs::OpenOptions;
        use std::io::Write;

        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(filepath)
        {
            Ok(f) => f,
            Err(_) => return false,
        };
        file.write_all(self.body.as_bytes()).is_ok()
    }
}