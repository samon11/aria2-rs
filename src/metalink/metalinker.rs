//! Metalinker - manages metalink entries

use super::entry::MetalinkEntry;

/// Metalinker holds and manages Metalink entries
#[derive(Debug, Clone, Default)]
pub struct Metalinker {
    entries: Vec<MetalinkEntry>,
}

impl Metalinker {
    pub fn new() -> Self {
        Metalinker {
            entries: Vec::new(),
        }
    }

    pub fn add_entry(&mut self, entry: MetalinkEntry) {
        self.entries.push(entry);
    }

    pub fn get_entry(&self, index: usize) -> Option<&MetalinkEntry> {
        self.entries.get(index)
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[MetalinkEntry] {
        &self.entries
    }

    pub fn get_entries(&self) -> &Vec<MetalinkEntry> {
        &self.entries
    }

    pub fn query_entry(&self, version: &str, language: &str, os: &str) -> Vec<MetalinkEntry> {
        self.entries
            .iter()
            .filter(|entry| {
                (version.is_empty() || version == entry.version) &&
                (language.is_empty() || entry.contains_language(language)) &&
                (os.is_empty() || entry.contains_os(os))
            })
            .cloned()
            .collect()
    }
}