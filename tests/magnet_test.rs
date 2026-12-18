// Migrated from aria2 test/MagnetTest.cc

use aria2_rs::bittorrent::magnet;

#[cfg(test)]
mod tests {
    use super::magnet;

    /// Mirrors MagnetTest::testParse.
    #[test]
    fn test_parse() {
        let parsed = magnet::parse(
            "magnet:?xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c&dn=aria2\
             &tr=http%3A%2F%2Ftracker1&tr=http://tracker2",
        )
        .expect("magnet URI should parse");

        assert_eq!(
            parsed.get_first("xt"),
            Some("urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c")
        );
        assert_eq!(parsed.get_first("dn"), Some("aria2"));
        assert_eq!(parsed.get("tr"), ["http://tracker1", "http://tracker2"]);
        assert!(magnet::parse("http://localhost").is_none());
    }
}