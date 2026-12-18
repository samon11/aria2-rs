//! Magnet URI parsing.
//!
//! Migrated from aria2 `magnet.h` / `magnet.cc`. Unlike
//! [`crate::bittorrent::helper::parse_magnet`], which converts a magnet URI
//! directly into torrent attributes, this module preserves the raw query
//! parameters (including repeated keys), matching C++ `magnet::parse`.

use std::collections::BTreeMap;

use crate::util;

/// Parsed magnet URI parameters.
///
/// Each key maps to all values supplied for that key, in URI order. This
/// mirrors the C++ `Dict` of `List` values returned by `magnet::parse`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MagnetDict {
    params: BTreeMap<String, Vec<String>>,
}

impl MagnetDict {
    /// Returns all values for `key`, or an empty slice when absent.
    pub fn get(&self, key: &str) -> &[String] {
        self.params.get(key).map_or(&[], Vec::as_slice)
    }

    /// Returns the first value for `key`, if present.
    pub fn get_first(&self, key: &str) -> Option<&str> {
        self.get(key).first().map(String::as_str)
    }

    /// Returns the keys present in the parsed URI.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.params.keys()
    }
}

/// Parses a BitTorrent magnet URI.
///
/// Returns `None` when the URI does not start with `magnet:?`. Query values
/// are percent-decoded, and repeated parameter names accumulate in order.
pub fn parse(magnet: &str) -> Option<MagnetDict> {
    if !magnet.starts_with("magnet:?") {
        return None;
    }

    let mut dict = MagnetDict::default();
    for query in magnet[8..].split('&') {
        if query.is_empty() {
            continue;
        }
        let (name, value) = match query.find('=') {
            Some(pos) => (&query[..pos], &query[pos + 1..]),
            None => (query, ""),
        };
        let decoded = util::percent_decode(value.as_bytes());
        dict.params
            .entry(name.to_string())
            .or_default()
            .push(String::from_utf8_lossy(&decoded).into_owned());
    }
    Some(dict)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse() {
        let parsed = parse(
            &( "magnet:?xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c&dn=aria2"
                .to_string()
                + "&tr=http%3A%2F%2Ftracker1&tr=http://tracker2"),
        )
        .expect("magnet URI should parse");

        assert_eq!(
            parsed.get_first("xt"),
            Some("urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c")
        );
        assert_eq!(parsed.get_first("dn"), Some("aria2"));
        assert_eq!(parsed.get("tr"), ["http://tracker1", "http://tracker2"]);
        assert!(parse("http://localhost").is_none());
    }
}