// Migrated from aria2 test/RpcHelperTest.cc
//
// Tests for rpc::xmlParseMemory (XML-RPC methodCall parsing). All tests in
// the C++ suite are guarded by ENABLE_XML_RPC; only the 3 registered tests
// are migrated here (testParseMemory_withoutParams is declared but not
// registered in the C++ suite).

use aria2_rs::rpc_helper::xml_parse_memory;

/// Mirrors RpcHelperTest::testParseMemory (ENABLE_XML_RPC).
///
/// Parses an XML-RPC methodCall document for "aria2.addURI" with three
/// params: an i4 (100), a struct (max-count: i4 65535, seed-ratio: double
/// 0.99) and an array (string "pudding", base64 "aGVsbG8gd29ybGQ=").
#[test]
fn test_parse_memory() {
    let s = r#"<?xml version="1.0"?><methodCall><methodName>aria2.addURI</methodName><params><param><value><i4>100</i4></value></param><param><value><struct><member><name>max-count</name><value><i4>65535</i4></value></member><member><name>seed-ratio</name><value><double>0.99</double></value></member></struct></value></param><param><value><array><data><value><string>pudding</string></value><value><base64>aGVsbG8gd29ybGQ=</base64></value></data></array></value></param></params></methodCall>"#;
    let req = xml_parse_memory(s).expect("expected a valid request");

    assert_eq!("aria2.addURI", req.method_name);
    let params = req.params.as_list().expect("params should be a list");
    assert_eq!(3, params.len());

    assert_eq!(100, params[0].as_integer().unwrap());

    let dict = params[1].as_dict().unwrap();
    assert_eq!(65535, dict.get("max-count").unwrap().as_integer().unwrap());
    // Current implementation handles double as string.
    assert_eq!("0.99", dict.get("seed-ratio").unwrap().as_str().unwrap());

    let list = params[2].as_list().unwrap();
    assert_eq!("pudding", list[0].as_str().unwrap());
    assert_eq!("hello world", list[1].as_str().unwrap());
}

/// Mirrors RpcHelperTest::testParseMemory_shouldFail (ENABLE_XML_RPC).
///
/// xmlParseMemory on a truncated methodCall document (params opened but not
/// closed) must fail.
#[test]
fn test_parse_memory_should_fail() {
    let s = "<methodCall><methodName>aria2.addURI</methodName><params><param><value><i4>100</i4></value></param>";
    assert!(xml_parse_memory(s).is_err(), "expected a parse error");
}

/// Mirrors RpcHelperTest::testParseMemory_withoutStringTag (ENABLE_XML_RPC).
///
/// Parses an XML-RPC document where <value> elements contain bare text or
/// mixed content instead of typed <string>/<i4>/... tags.
#[test]
fn test_parse_memory_without_string_tag() {
    let s = r#"<?xml version="1.0"?><methodCall><methodName>aria2.addUri</methodName><params><param><value>http://aria2.sourceforge.net</value></param><param><value>http://aria2.<foo/>sourceforge.net</value></param><param><value><struct><member><name>hello</name><value>world</value></member></struct></value></param><param><value><array><data><value>apple</value><value>banana</value><value><string>lemon</string>peanuts</value></data></array></value></param></params></methodCall>"#;
    let req = xml_parse_memory(s).expect("expected a valid request");

    let params = req.params.as_list().unwrap();
    assert_eq!(4, params.len());
    assert_eq!("http://aria2.sourceforge.net", params[0].as_str().unwrap());
    // The unknown <foo/> element and its content are dropped.
    assert_eq!("http://aria2.sourceforge.net", params[1].as_str().unwrap());

    let dict = params[2].as_dict().unwrap();
    assert_eq!("world", dict.get("hello").unwrap().as_str().unwrap());

    let list = params[3].as_list().unwrap();
    assert_eq!("apple", list[0].as_str().unwrap());
    assert_eq!("banana", list[1].as_str().unwrap());
    // Text outside the typed <string> tag ("peanuts") is ignored.
    assert_eq!("lemon", list[2].as_str().unwrap());
}