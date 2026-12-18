// Migrated from aria2-src/test/ValueBaseJsonParserTest.cc
//
// Tests for json::ValueBaseJsonParser (json.h / ValueBaseJsonParser.h):
// incremental + final JSON parsing into json::ValueBase trees
// (Dict, List, String, Integer, Bool, Null).

use aria2_rs::value_base_json_parser::ValueBaseJsonParser;

/// C++ `checkDecodeError`: malformed input must yield no value and a
/// negative error code.
fn check_decode_error(src: &str) {
    let mut parser = ValueBaseJsonParser::new();
    let (value, error) = parser.parse_final(src.as_bytes());
    assert!(value.is_none(), "expected no value for input {:?}", src);
    assert!(error < 0, "expected negative error for input {:?}", src);
}

/// Mirrors ValueBaseJsonParserTest::testParseUpdate.
///
/// Parses a series of JSON documents with parseFinal and verifies the
/// resulting ValueBase trees.
#[test]
fn test_parse_update() {
    let mut parser = ValueBaseJsonParser::new();

    {
        // empty object
        let (r, _e) = parser.parse_final(b"{}");
        let r = r.unwrap();
        assert!(r.as_dict().unwrap().is_empty());
    }
    {
        // empty object with whitespace
        let (r, _e) = parser.parse_final(b"{  }");
        let r = r.unwrap();
        assert!(r.as_dict().unwrap().is_empty());
    }
    {
        // empty array
        let (r, _e) = parser.parse_final(b"[]");
        let r = r.unwrap();
        assert!(r.as_list().unwrap().is_empty());
    }
    {
        // empty array with whitespace
        let (r, _e) = parser.parse_final(b"[ ]");
        let r = r.unwrap();
        assert!(r.as_list().unwrap().is_empty());
    }
    {
        // empty string
        let (r, _e) = parser.parse_final(b"[\"\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some(""));
    }
    {
        // string
        let (r, _e) = parser.parse_final(b"[\"foobar\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("foobar"));
    }
    {
        // string with escape: \foo""bar
        let (r, _e) = parser.parse_final(b"[\"\\\\foo\\\"\\\"bar\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("\\foo\"\"bar"));
    }
    {
        // string with escape: foo"
        let (r, _e) = parser.parse_final(b"[\"foo\\\"\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("foo\""));
    }
    {
        // string: utf-8 1 to 3 bytes ($ C EUR)
        let (r, _e) = parser.parse_final(b"[\"\\u0024\\u00A2\\u20AC\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("$\u{A2}\u{20AC}"));
    }
    {
        // string: utf-8 4 bytes (surrogate pair -> U+1D5A2)
        let (r, _e) = parser.parse_final(b"[\"\\uD852\\uDF62\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_bytes().unwrap(), &[0xF0u8, 0xA4, 0xAD, 0xA2][..]);
    }
    {
        // null
        let (r, _e) = parser.parse_final(b"[null]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert!(list[0].is_null());
    }
    {
        // true, false
        let (r, _e) = parser.parse_final(b"[true, false]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_bool(), Some(true));
        assert_eq!(list[1].as_bool(), Some(false));
    }
    {
        // object: 1 member
        let (r, _e) = parser.parse_final(b"{\"foo\":[\"bar\"]}");
        let r = r.unwrap();
        let dict = r.as_dict().unwrap();
        let list = dict.get("foo").unwrap().as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("bar"));
    }
    {
        // object: 2 members
        let (r, _e) = parser.parse_final(b"{\"foo\":[\"bar\"], \"alpha\" : \"bravo\"}");
        let r = r.unwrap();
        let dict = r.as_dict().unwrap();
        let list = dict.get("foo").unwrap().as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("bar"));
        assert_eq!(dict.get("alpha").unwrap().as_str(), Some("bravo"));
    }
    {
        // array: 2 values (string then empty dict)
        let (r, _e) = parser.parse_final(b"[\"foo\", {}]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("foo"));
        assert!(list[1].as_dict().unwrap().is_empty());
    }
    {
        // Number: fractional and exponent parts are ignored.
        let (r, _e) = parser.parse_final(b"[0,-1,1.2,-1.2e-10,-1e10]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_integer(), Some(0));
        assert_eq!(list[1].as_integer(), Some(-1));
        assert_eq!(list[2].as_integer(), Some(1));
        assert_eq!(list[3].as_integer(), Some(-1));
        assert_eq!(list[4].as_integer(), Some(-1));
    }
    {
        // escape chars: " \ / \b \f \n \r \t
        let (r, _e) = parser.parse_final(b"[\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("\"\\/\u{08}\u{0C}\n\r\t"));
    }
    {
        // string: literal + escaped chars.
        let (r, _e) = parser.parse_final(b"[\"foo\\u0024b\\u00A2\\u20ACbaz\"]");
        let r = r.unwrap();
        let list = r.as_list().unwrap();
        assert_eq!(list[0].as_str(), Some("foo$b\u{A2}\u{20AC}baz"));
    }
    {
        // ignore garbage at the end of the input.
        let (r, error) = parser.parse_final(b"[]trail");
        let r = r.unwrap();
        assert!(r.as_list().unwrap().is_empty());
        assert_eq!(error, 2);
    }
}

/// Mirrors ValueBaseJsonParserTest::testParseUpdate_error.
///
/// Verifies malformed inputs are rejected (parse returns null value and a
/// negative error code).
#[test]
fn test_parse_update_error() {
    // object
    check_decode_error("{");
    check_decode_error("}");
    check_decode_error("{\"\":");
    check_decode_error("{\"\":\"\",");
    // array
    check_decode_error("[");
    check_decode_error("]");
    check_decode_error("[\"\"");
    check_decode_error("[\"\",");
    // string
    check_decode_error("[\"foo]");
    check_decode_error("[\"\\u\"]");
    check_decode_error("[\"\\u");
    check_decode_error("[\"\\u000\"]");
    check_decode_error("[\"\\u000");
    check_decode_error("[\"\\uD852foo\"]");
    check_decode_error("[\"\\uD852");
    check_decode_error("[\"\\uD852\\u\"]");
    check_decode_error("[\"\\uD852\\u");
    check_decode_error("[\"\\uD852\\u0000\"]");
    check_decode_error("[\"\\uD852\\uDF62");
    // object structure
    check_decode_error("{:\"\"}");
    check_decode_error("{\"foo\":}");
    // number (leading zeros "[00]" are allowed by design)
    check_decode_error("[1.]");
    check_decode_error("[1.1e]");
    // bool
    check_decode_error("[t");
    // too deep structure
    check_decode_error(&format!("{}{}", "[".repeat(51), "]".repeat(51)));
    check_decode_error(&format!(
        "{}{}{}",
        "[".repeat(50),
        "{\"foo\":100}",
        "]".repeat(50)
    ));
}