// Migrated from aria2 test/OptionParserTest.cc

//! Test-first migration of the C++ OptionParser tests.
//!
//! The C++ suite exercises `OptionParser` with a fixture that registers four
//! option handlers:
//! - `timeout`: `DefaultOptionHandler(PREF_TIMEOUT)`, short name `'A'`,
//!   default value `"ALPHA"`, tagged `TAG_BASIC`, erased after parse.
//! - `dir`: `DefaultOptionHandler(PREF_DIR)`, tagged `TAG_BASIC`, `TAG_HTTP`,
//!   `TAG_FILE`.
//! - `daemon`: `DefaultOptionHandler(PREF_DAEMON)`, short name `'C'`,
//!   default value `"CHARLIE"`, hidden, tagged `TAG_FILE`.
//! - `out`: `UnitNumberOptionHandler(PREF_OUT)` with default `"1M"`,
//!   short name `'D'`, tagged `TAG_FILE`.
//!
//! The C++ `setUp()` runs before every test; [`create_parser`] mirrors it.

use aria2_rs::help_tags::{TAG_BASIC, TAG_FILE, TAG_HTTP};
use aria2_rs::option::{
    Options, PREF_DAEMON, PREF_DIR, PREF_LOG, PREF_OUT, PREF_TIMEOUT,
};
use aria2_rs::option_handler::{
    ArgType, DefaultOptionHandler, NO_DESCRIPTION, OptionHandler, UnitNumberOptionHandler,
};
use aria2_rs::option_parser::OptionParser;
use aria2_rs::prefs::k2p;

/// Mirrors the C++ `OptionParserTest::setUp` fixture.
fn create_parser() -> OptionParser {
    let mut oparser = OptionParser::new();

    let mut timeout = DefaultOptionHandler::new_with_args(
        PREF_TIMEOUT,
        NO_DESCRIPTION,
        "ALPHA",
        "",
        ArgType::ReqArg,
        'A',
    );
    timeout.add_tag(TAG_BASIC);
    timeout.set_erase_after_parse(true);
    oparser.add_option_handler(Box::new(timeout));

    let mut dir = DefaultOptionHandler::new(PREF_DIR);
    dir.add_tag(TAG_BASIC);
    dir.add_tag(TAG_HTTP);
    dir.add_tag(TAG_FILE);
    oparser.add_option_handler(Box::new(dir));

    let mut daemon = DefaultOptionHandler::new_with_args(
        PREF_DAEMON,
        NO_DESCRIPTION,
        "CHARLIE",
        "",
        ArgType::ReqArg,
        'C',
    );
    daemon.hide();
    daemon.add_tag(TAG_FILE);
    oparser.add_option_handler(Box::new(daemon));

    let mut out =
        UnitNumberOptionHandler::new_with_args(PREF_OUT, NO_DESCRIPTION, "1M", -1, -1, 'D');
    out.add_tag(TAG_FILE);
    oparser.add_option_handler(Box::new(out));

    oparser
}

// ---------------------------------------------------------------------------
// testFindAll
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFindAll` verifies that `findAll()` returns only
/// the 3 non-hidden handlers, in registration order: `timeout`, `dir`, `out`
/// (the hidden `daemon` handler is excluded).
#[test]
fn test_find_all() {
    let oparser = create_parser();
    let res = oparser.find_all();
    assert_eq!(res.len(), 3);
    assert_eq!(res[0].get_name(), "timeout");
    assert_eq!(res[1].get_name(), "dir");
    assert_eq!(res[2].get_name(), "out");
}

// ---------------------------------------------------------------------------
// testFindByNameSubstring
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFindByNameSubstring` verifies that
/// `findByNameSubstring("i")` returns the handlers whose names contain the
/// substring `"i"`, in registration order: `timeout` and `dir`.
#[test]
fn test_find_by_name_substring() {
    let oparser = create_parser();
    let res = oparser.find_by_name_substring("i");
    assert_eq!(res.len(), 2);
    assert_eq!(res[0].get_name(), "timeout");
    assert_eq!(res[1].get_name(), "dir");
}

// ---------------------------------------------------------------------------
// testFindByTag
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFindByTag` verifies that `findByTag(TAG_FILE)`
/// returns the 2 handlers tagged `TAG_FILE`, in registration order: `dir`
/// and `out` (the hidden `daemon` handler also carries `TAG_FILE` but is
/// excluded because it is hidden).
#[test]
fn test_find_by_tag() {
    let oparser = create_parser();
    let res = oparser.find_by_tag(TAG_FILE);
    assert_eq!(res.len(), 2);
    assert_eq!(res[0].get_name(), "dir");
    assert_eq!(res[1].get_name(), "out");
}

// ---------------------------------------------------------------------------
// testFind
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFind` verifies that `find(PREF_DIR)` returns
/// the `dir` handler, while `find(PREF_DAEMON)` returns null (the daemon
/// handler is hidden) and `find(PREF_LOG)` returns null (not registered).
#[test]
fn test_find() {
    let oparser = create_parser();

    let dir = oparser.find(PREF_DIR);
    assert!(dir.is_some());
    assert_eq!(dir.unwrap().get_name(), "dir");

    assert!(oparser.find(PREF_DAEMON).is_none());

    assert!(oparser.find(PREF_LOG).is_none());
}

// ---------------------------------------------------------------------------
// testFindByShortName
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFindByShortName` verifies that
/// `findByShortName('A')` returns the `timeout` handler, while
/// `findByShortName('C')` returns null because the `daemon` handler that owns
/// the short name `'C'` is hidden.
#[test]
fn test_find_by_short_name() {
    let oparser = create_parser();

    let timeout = oparser.find_by_short_name('A');
    assert!(timeout.is_some());
    assert_eq!(timeout.unwrap().get_name(), "timeout");

    assert!(oparser.find_by_short_name('C').is_none());
}

// ---------------------------------------------------------------------------
// testFindById
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testFindById` verifies that `findById` with the
/// enum id of `PREF_TIMEOUT` returns the `timeout` handler, and that an
/// unknown id (9999) returns null.
#[test]
fn test_find_by_id() {
    let oparser = create_parser();

    let timeout = oparser.find_by_id(k2p(PREF_TIMEOUT).i);
    assert!(timeout.is_some());
    assert_eq!(timeout.unwrap().get_name(), "timeout");

    assert!(oparser.find_by_id(9999).is_none());
}

// ---------------------------------------------------------------------------
// testParseDefaultValues
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testParseDefaultValues` verifies that
/// `parseDefaultValues(option)` populates the option with each handler's
/// default value: `timeout` becomes `"ALPHA"`, `out` becomes `"1048576"` (the
/// `"1M"` default expanded), and `daemon` becomes `"CHARLIE"`. `dir` has no
/// default and remains undefined.
#[test]
fn test_parse_default_values() {
    let oparser = create_parser();
    let mut option = Options::new();
    oparser.parse_default_values(&mut option).unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("ALPHA"));
    assert_eq!(option.get(PREF_OUT), Some("1048576"));
    assert_eq!(option.get(PREF_DAEMON), Some("CHARLIE"));
    assert!(!option.defined(PREF_DIR));
}

// ---------------------------------------------------------------------------
// testParseArg
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testParseArg` verifies that `parseArg` handles a
/// command line consisting of `aria2c -A ALPHA --dir BRAVO nonopt1 nonopt2`:
/// the stream output receives `"timeout=ALPHA\ndir=BRAVO\n"`, the collected
/// non-option arguments are `["nonopt1", "nonopt2"]`, and each consumed
/// argument buffer is overwritten with `"*****"` (values are scrubbed from
/// argv after parsing).
#[test]
fn test_parse_arg() {
    let oparser = create_parser();

    let mut argv = vec![
        "aria2c".to_string(),
        "-A".to_string(),
        "ALPHA".to_string(),
        "--dir".to_string(),
        "BRAVO".to_string(),
        "nonopt1".to_string(),
        "nonopt2".to_string(),
    ];
    let mut out = String::new();
    let mut nonopts = Vec::new();

    oparser
        .parse_arg(&mut out, &mut nonopts, &mut argv)
        .unwrap();

    assert_eq!(out, "timeout=ALPHA\ndir=BRAVO\n");

    assert_eq!(nonopts.len(), 2);
    assert_eq!(nonopts[0], "nonopt1");
    assert_eq!(nonopts[1], "nonopt2");

    // The timeout value is scrubbed from argv (erase-after-parse).
    assert_eq!(argv[2], "*****");
}

// ---------------------------------------------------------------------------
// testParse
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testParse` verifies that `parse(option, in)` reads
/// `key=value` lines from an input stream, ignoring unknown keys (`UNKNOWN=x`)
/// and blank lines: with input `"timeout=Hello\nUNKNOWN=x\n\ndir=World"`,
/// `PREF_TIMEOUT` becomes `"Hello"` and `PREF_DIR` becomes `"World"`.
#[test]
fn test_parse() {
    let oparser = create_parser();
    let mut option = Options::new();
    let input = "timeout=Hello\nUNKNOWN=x\n\ndir=World";
    oparser.parse_lines(&mut option, input).unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("Hello"));
    assert_eq!(option.get(PREF_DIR), Some("World"));
}

// ---------------------------------------------------------------------------
// testParseKeyVals
// ---------------------------------------------------------------------------

/// C++ `OptionParserTest::testParseKeyVals` verifies that `parse(option, kv)`
/// applies a list of key/value pairs the same way the stream overload does:
/// known keys (`timeout`, `dir`) are stored while unknown keys (`UNKNOWN`)
/// are ignored.
#[test]
fn test_parse_key_vals() {
    let oparser = create_parser();
    let mut option = Options::new();
    let kv = vec![
        ("timeout".to_string(), "Hello".to_string()),
        ("UNKNOWN".to_string(), "x".to_string()),
        ("dir".to_string(), "World".to_string()),
    ];
    oparser.parse_key_vals(&mut option, &kv).unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("Hello"));
    assert_eq!(option.get(PREF_DIR), Some("World"));
}
