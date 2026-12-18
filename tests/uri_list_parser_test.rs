// Migrated from aria2 test/UriListParserTest.cc

use aria2_rs::option::{Options, PREF_DIR, PREF_OUT};
use aria2_rs::uri_list_parser::UriListParser;

/// Mirrors UriListParserTest::testHasNext.
///
/// Parses the fixture file filelist1.txt, which contains a comment line, two
/// URI lines and per-URI option lines:
///
/// ```text
/// # comment line
/// http://localhost/index.html\thttp://localhost2/index.html
///
/// ftp://localhost/aria2.tar.bz2
///   dir=/tmp
/// # comment line
/// \t out=chunky_chocolate
/// ```
///
/// Expected iteration:
/// - hasNext() -> true; parseNext(uris, reqOp) yields uris ==
///   ["http://localhost/index.html", "http://localhost2/index.html"] and no
///   options (tab-separated URIs on one line)
/// - hasNext() -> true; parseNext yields uris ==
///   ["ftp://localhost/aria2.tar.bz2"] with reqOp dir == "/tmp" (PREF_DIR)
///   and out == "chunky_chocolate" (PREF_OUT); comment lines between options
///   are skipped
/// - hasNext() -> false; parseNext then yields an empty uris vector, and
///   hasNext() stays false.
#[test]
fn test_has_next() {
    let filename =
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/filelist1.txt");

    let mut flp = UriListParser::new(filename);

    let mut uris: Vec<String> = Vec::new();
    let mut req_op = Options::new();

    assert!(flp.has_next());

    flp.parse_next(&mut uris, &mut req_op);
    assert_eq!(
        uris,
        vec![
            "http://localhost/index.html".to_string(),
            "http://localhost2/index.html".to_string()
        ]
    );
    assert!(req_op.get(PREF_DIR).is_none());
    assert!(req_op.get(PREF_OUT).is_none());

    uris.clear();
    req_op.clear();

    assert!(flp.has_next());

    flp.parse_next(&mut uris, &mut req_op);
    assert_eq!(uris, vec!["ftp://localhost/aria2.tar.bz2".to_string()]);
    assert_eq!(req_op.get(PREF_DIR), Some("/tmp"));
    assert_eq!(req_op.get(PREF_OUT), Some("chunky_chocolate"));

    uris.clear();
    req_op.clear();

    assert!(!flp.has_next());

    flp.parse_next(&mut uris, &mut req_op);
    assert!(uris.is_empty());

    assert!(!flp.has_next());
}