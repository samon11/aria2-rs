//! Metalink helper functions for parsing and querying.
//!
//! Migrated from aria2 `metalink_helper.h` / `metalink_helper.cc`.

use super::entry::MetalinkEntry;
use super::metalinker::Metalinker;
use super::state_machine::{MetalinkError, MetalinkParserStateMachine};
use crate::option::Options;

/// Preference keys used when querying a parsed Metalink document.
pub const PREF_METALINK_VERSION: &str = "metalink-version";
pub const PREF_METALINK_LANGUAGE: &str = "metalink-language";
pub const PREF_METALINK_OS: &str = "metalink-os";

/// Parse a Metalink XML file.
///
/// Migrated from `metalink::parseFile`. Returns an error if the document
/// cannot be read, is not well-formed XML, or violates the Metalink
/// specification.
pub fn parse_file(file_path: &str) -> Result<Metalinker, MetalinkError> {
    parse_file_with_base_uri(file_path, "")
}

/// Parse a Metalink XML file, resolving relative URIs against `base_uri`.
pub fn parse_file_with_base_uri(
    file_path: &str,
    base_uri: &str,
) -> Result<Metalinker, MetalinkError> {
    let data = std::fs::read(file_path)?;
    parse_binary_stream_with_base_uri(&data, base_uri)
}

/// Parse a Metalink XML document from an in-memory binary stream.
///
/// Migrated from `metalink::parseBinaryStream`.
pub fn parse_binary_stream(data: &[u8]) -> Result<Metalinker, MetalinkError> {
    parse_binary_stream_with_base_uri(data, "")
}

/// Parse a Metalink XML document from an in-memory binary stream,
/// resolving relative URIs against `base_uri`.
pub fn parse_binary_stream_with_base_uri(
    data: &[u8],
    base_uri: &str,
) -> Result<Metalinker, MetalinkError> {
    let mut psm = MetalinkParserStateMachine::new();
    psm.set_base_uri(base_uri);
    psm.parse(data)?;
    psm.into_result()
}

/// Parse a Metalink XML file and return the entries matching the query
/// expressed by `option` (PREF_METALINK_VERSION / PREF_METALINK_LANGUAGE /
/// PREF_METALINK_OS).
///
/// Migrated from `metalink::parseAndQuery`.
pub fn parse_and_query(file_path: &str, option: &Options) -> Result<Vec<MetalinkEntry>, MetalinkError> {
    parse_and_query_with_base_uri(file_path, option, "")
}

/// Parse a Metalink XML file and return the entries matching the query,
/// resolving relative URIs against `base_uri`.
pub fn parse_and_query_with_base_uri(
    file_path: &str,
    option: &Options,
    base_uri: &str,
) -> Result<Vec<MetalinkEntry>, MetalinkError> {
    let metalinker = parse_file_with_base_uri(file_path, base_uri)?;
    Ok(query(&metalinker, option))
}

/// Parse a Metalink XML document and return the entries matching the query.
pub fn parse_and_query_binary_stream(
    data: &[u8],
    option: &Options,
    base_uri: &str,
) -> Result<Vec<MetalinkEntry>, MetalinkError> {
    let metalinker = parse_binary_stream_with_base_uri(data, base_uri)?;
    Ok(query(&metalinker, option))
}

/// Migrated from the anonymous-namespace `query` helper in
/// metalink_helper.cc.
fn query(metalinker: &Metalinker, option: &Options) -> Vec<MetalinkEntry> {
    metalinker.query_entry(
        &option.get_str(PREF_METALINK_VERSION),
        &option.get_str(PREF_METALINK_LANGUAGE),
        &option.get_str(PREF_METALINK_OS),
    )
}

/// Group entries by their metaurl name.
///
/// Entries without metaurls are grouped under an empty key. Otherwise the
/// group key is the URL of the first metaurl. An entry is merged into an
/// existing group only when that group already has a metaurl name and the
/// entry's size is known and its own first metaurl has a name; otherwise the
/// entry starts a new group. This mirrors the C++ implementation in
/// metalink_helper.cc.
pub fn group_entry_by_metaurl_name(
    entries: &[MetalinkEntry],
) -> Vec<(String, Vec<MetalinkEntry>)> {
    let mut result: Vec<(String, Vec<MetalinkEntry>)> = Vec::new();
    for entry in entries {
        if entry.metaurls.is_empty() {
            result.push((String::new(), vec![entry.clone()]));
        } else {
            let metaurl = &entry.metaurls[0];
            // Entries whose metaurl has no name, or whose size is unknown,
            // always start a new group.
            let start = if metaurl.name.is_empty() || !entry.size_known {
                result.len()
            } else {
                0
            };
            let mut matched = false;
            for group in result.iter_mut().skip(start) {
                let group_has_name = group
                    .1
                    .first()
                    .and_then(|e| e.metaurls.first())
                    .map(|m| !m.name.is_empty())
                    .unwrap_or(false);
                if group.0 == metaurl.url && group_has_name {
                    group.1.push(entry.clone());
                    matched = true;
                    break;
                }
            }
            if !matched {
                result.push((metaurl.url.clone(), vec![entry.clone()]));
            }
        }
    }
    result
}