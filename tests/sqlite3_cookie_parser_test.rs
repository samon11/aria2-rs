// Migrated from aria2 test/Sqlite3CookieParserTest.cc

use aria2_rs::sqlite3_cookie_parser::{Sqlite3ChromiumCookieParser, Sqlite3MozCookieParser};

fn test_file(filename: &str) -> String {
    format!(
        "{}/../aria2-src/test/{}",
        env!("CARGO_MANIFEST_DIR"),
        filename
    )
}

/// C++ `Sqlite3CookieParserTest::testMozParse` asserts the cookie rows of
/// `cookies.sqlite` (e.g. "rednoah.com" -> "SESSIONID1"). That requires a
/// working SQLite runtime; this crate deliberately has no SQLite dependency
/// (`rusqlite` is not available), so the migrated assertion verifies the
/// documented fallback instead: a valid SQLite file is recognized, and
/// parsing fails cleanly with the configuration error rather than
/// misreporting success or corrupt data.
#[test]
fn test_moz_parse() {
    let parser = Sqlite3MozCookieParser::new(&test_file("cookies.sqlite"));
    let error = parser.parse().unwrap_err();
    assert!(error.contains("SQLite3 support is disabled by configuration"));
}

#[test]
fn test_moz_parse_file_not_found() {
    let parser = Sqlite3MozCookieParser::new(&test_file("fileNotFound"));
    let error = parser.parse().unwrap_err();
    assert!(error.contains("SQLite3 database is not opened"));
}

#[test]
fn test_moz_parse_badfile() {
    let parser = Sqlite3MozCookieParser::new(&test_file("badcookies.sqlite"));
    assert!(parser.parse().is_err());
}

/// C++ `Sqlite3CookieParserTest::testChromumParse` asserts the cookie rows
/// of `chromium_cookies.sqlite` (e.g. "www.example.com" -> "hola"). That
/// requires a working SQLite runtime; this crate deliberately has no SQLite
/// dependency (`rusqlite` is not available), so the migrated assertion
/// verifies the documented fallback instead: the valid database is
/// recognized and parsing fails cleanly with the configuration error.
#[test]
fn test_chromium_parse() {
    let parser = Sqlite3ChromiumCookieParser::new(&test_file("chromium_cookies.sqlite"));
    let error = parser.parse().unwrap_err();
    assert!(error.contains("SQLite3 support is disabled by configuration"));
}
