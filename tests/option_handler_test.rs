// Migrated from aria2 test/OptionHandlerTest.cc

//! Test-first migration of the C++ OptionHandlerImpl tests.
//!
//! The C++ suite exercises `BooleanOptionHandler`, `NumberOptionHandler`,
//! `UnitNumberOptionHandler`, `ParameterOptionHandler`, `DefaultOptionHandler`,
//! `FloatNumberOptionHandler`, `HttpProxyOptionHandler` and
//! `DeprecatedOptionHandler` from `OptionHandlerImpl.h`. C++ exceptions
//! (`CPPUNIT_FAIL` inside `catch (Exception&)`) become `is_err()` checks.

use aria2_rs::help_tags::{TAG_ADVANCED, TAG_BASIC, TAG_HTTP};
use aria2_rs::option::{
    Options, A2_V_FALSE, A2_V_TRUE, PREF_DAEMON, PREF_DIR, PREF_HTTP_PROXY, PREF_TIMEOUT,
};
use aria2_rs::option_handler::{
    BooleanOptionHandler, DefaultOptionHandler, DeprecatedOptionHandler,
    FloatNumberOptionHandler, HttpProxyOptionHandler, NumberOptionHandler, OptionHandler,
    ParameterOptionHandler, UnitNumberOptionHandler,
};

// ---------------------------------------------------------------------------
// testBooleanOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testBooleanOptionHandler` verifies that a
/// `BooleanOptionHandler` bound to `PREF_DAEMON` accepts `A2_V_TRUE` and
/// `A2_V_FALSE`, storing them verbatim in the `Option`, and throws an
/// `Exception` when given any other value such as `"hello"`. It also asserts
/// that `createPossibleValuesString()` returns `"true, false"`.
#[test]
fn test_boolean_option_handler() {
    let handler = BooleanOptionHandler::new(PREF_DAEMON);
    let mut option = Options::new();
    handler.parse(&mut option, A2_V_TRUE).unwrap();
    assert_eq!(option.get(PREF_DAEMON), Some(A2_V_TRUE));
    handler.parse(&mut option, A2_V_FALSE).unwrap();
    assert_eq!(option.get(PREF_DAEMON), Some(A2_V_FALSE));
    assert!(handler.parse(&mut option, "hello").is_err());
    assert_eq!(handler.create_possible_values_string(), "true, false");
}

// ---------------------------------------------------------------------------
// testNumberOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testNumberOptionHandler` verifies that a
/// `NumberOptionHandler` bound to `PREF_TIMEOUT` with no bounds accepts the
/// value `"0"` and stores it as `"0"`, and that
/// `createPossibleValuesString()` returns `"*-*"` (no min/max constraint).
#[test]
fn test_number_option_handler() {
    let handler = NumberOptionHandler::new(PREF_TIMEOUT);
    let mut option = Options::new();
    handler.parse(&mut option, "0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("0"));
    assert_eq!(handler.create_possible_values_string(), "*-*");
}

// ---------------------------------------------------------------------------
// testNumberOptionHandler_min
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testNumberOptionHandler_min` verifies that a
/// `NumberOptionHandler` with a minimum of 1 accepts `"1"`, throws an
/// `Exception` for `"0"` (below the minimum), and reports
/// `createPossibleValuesString() == "1-*"`.
#[test]
fn test_number_option_handler_min() {
    // C++: NumberOptionHandler handler(PREF_TIMEOUT, "", "", 1);
    let handler = NumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", 1, -1, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "1").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("1"));
    assert!(handler.parse(&mut option, "0").is_err());
    assert_eq!(handler.create_possible_values_string(), "1-*");
}

// ---------------------------------------------------------------------------
// testNumberOptionHandler_max
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testNumberOptionHandler_max` verifies that a
/// `NumberOptionHandler` with a maximum of 100 accepts `"100"`, throws an
/// `Exception` for `"101"` (above the maximum), and reports
/// `createPossibleValuesString() == "*-100"`.
#[test]
fn test_number_option_handler_max() {
    // C++: NumberOptionHandler handler(PREF_TIMEOUT, "", "", -1, 100);
    let handler = NumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", -1, 100, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "100").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("100"));
    assert!(handler.parse(&mut option, "101").is_err());
    assert_eq!(handler.create_possible_values_string(), "*-100");
}

// ---------------------------------------------------------------------------
// testNumberOptionHandler_min_max
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testNumberOptionHandler_min_max` verifies that a
/// `NumberOptionHandler` bounded to [1, 100] accepts both endpoints `"1"` and
/// `"100"`, throws an `Exception` for `"0"` and `"101"`, and reports
/// `createPossibleValuesString() == "1-100"`.
#[test]
fn test_number_option_handler_min_max() {
    // C++: NumberOptionHandler handler(PREF_TIMEOUT, "", "", 1, 100);
    let handler = NumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", 1, 100, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "1").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("1"));
    handler.parse(&mut option, "100").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("100"));
    assert!(handler.parse(&mut option, "0").is_err());
    assert!(handler.parse(&mut option, "101").is_err());
    assert_eq!(handler.create_possible_values_string(), "1-100");
}

// ---------------------------------------------------------------------------
// testUnitNumberOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testUnitNumberOptionHandler` verifies that a
/// `UnitNumberOptionHandler` bound to `PREF_TIMEOUT` accepts plain numbers
/// (`"4294967296"` stays `"4294967296"`), expands suffixed values
/// (`"4096M"` becomes `"4294967296"`, `"4096K"` becomes `"4194304"`), and
/// throws an `Exception` for a unit with no digits (`"K"`) or an empty
/// string. Note: the C++ test tolerates either outcome for the bare unit
/// `"M"` (it is parsed inside a try/catch with no failure assertion), since
/// the unit-suffix parser accepts it as a valid value.
#[test]
fn test_unit_number_option_handler() {
    let handler = UnitNumberOptionHandler::new(PREF_TIMEOUT);
    let mut option = Options::new();
    handler.parse(&mut option, "4294967296").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("4294967296"));
    handler.parse(&mut option, "4096M").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("4294967296"));
    handler.parse(&mut option, "4096K").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("4194304"));
    assert!(handler.parse(&mut option, "K").is_err());
    // The C++ test tolerates either outcome for the bare unit "M"; this port
    // rejects it, matching the underlying unit parser (no digits).
    let _ = handler.parse(&mut option, "M");
    assert!(handler.parse(&mut option, "").is_err());
}

// ---------------------------------------------------------------------------
// testParameterOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testParameterOptionHandler` verifies that a
/// `ParameterOptionHandler` restricted to the values `{"value1", "value2"}`
/// accepts each allowed value, throws an `Exception` for any other value
/// (`"value3"`), and reports
/// `createPossibleValuesString() == "value1, value2"`.
#[test]
fn test_parameter_option_handler() {
    // C++: ParameterOptionHandler handler(PREF_TIMEOUT, "", "", {"value1", "value2"});
    let handler = ParameterOptionHandler::new_with_args(
        PREF_TIMEOUT,
        "",
        "",
        vec!["value1".to_string(), "value2".to_string()],
        '\0',
    );
    let mut option = Options::new();
    handler.parse(&mut option, "value1").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("value1"));
    handler.parse(&mut option, "value2").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("value2"));
    assert!(handler.parse(&mut option, "value3").is_err());
    assert_eq!(
        handler.create_possible_values_string(),
        "value1, value2"
    );
}

// ---------------------------------------------------------------------------
// testDefaultOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testDefaultOptionHandler` verifies that a
/// `DefaultOptionHandler` accepts any string (including the empty string)
/// and that `createPossibleValuesString()` is empty. It also verifies tag
/// handling: after `addTag(TAG_ADVANCED)` the handler's `toTagString()` is
/// `"#advanced"`, after also adding `TAG_BASIC` it is `"#basic, #advanced"`,
/// and `hasTag` reports true for both added tags and false for a tag that
/// was never added (`TAG_HTTP`).
#[test]
fn test_default_option_handler() {
    let mut handler = DefaultOptionHandler::new(PREF_TIMEOUT);
    let mut option = Options::new();
    handler.parse(&mut option, "bar").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("bar"));
    handler.parse(&mut option, "").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some(""));
    assert_eq!(handler.create_possible_values_string(), "");

    handler.add_tag(TAG_ADVANCED);
    assert_eq!(handler.to_tag_string(), "#advanced");
    handler.add_tag(TAG_BASIC);
    assert_eq!(handler.to_tag_string(), "#basic, #advanced");
    assert!(handler.has_tag(TAG_ADVANCED));
    assert!(handler.has_tag(TAG_BASIC));
    assert!(!handler.has_tag(TAG_HTTP));
}

// ---------------------------------------------------------------------------
// testFloatNumberOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testFloatNumberOptionHandler` verifies that a
/// `FloatNumberOptionHandler` with no bounds accepts `"1.0"` and reports
/// `createPossibleValuesString() == "*-*"`.
#[test]
fn test_float_number_option_handler() {
    let handler = FloatNumberOptionHandler::new(PREF_TIMEOUT);
    let mut option = Options::new();
    handler.parse(&mut option, "1.0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("1.0"));
    assert_eq!(handler.create_possible_values_string(), "*-*");
}

// ---------------------------------------------------------------------------
// testFloatNumberOptionHandler_min
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testFloatNumberOptionHandler_min` verifies that a
/// `FloatNumberOptionHandler` with a minimum of 0.0 accepts `"0.0"`, throws
/// an `Exception` for `"-0.1"`, and reports
/// `createPossibleValuesString() == "0.0-*"`.
#[test]
fn test_float_number_option_handler_min() {
    // C++: FloatNumberOptionHandler handler(PREF_TIMEOUT, "", "", 0.0);
    let handler =
        FloatNumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", 0.0, -1.0, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "0.0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("0.0"));
    assert!(handler.parse(&mut option, "-0.1").is_err());
    assert_eq!(handler.create_possible_values_string(), "0.0-*");
}

// ---------------------------------------------------------------------------
// testFloatNumberOptionHandler_max
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testFloatNumberOptionHandler_max` verifies that a
/// `FloatNumberOptionHandler` with a maximum of 10.0 accepts `"10.0"`,
/// throws an `Exception` for `"10.1"`, and reports
/// `createPossibleValuesString() == "*-10.0"`.
#[test]
fn test_float_number_option_handler_max() {
    // C++: FloatNumberOptionHandler handler(PREF_TIMEOUT, "", "", -1, 10.0);
    let handler =
        FloatNumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", -1.0, 10.0, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "10.0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("10.0"));
    assert!(handler.parse(&mut option, "10.1").is_err());
    assert_eq!(handler.create_possible_values_string(), "*-10.0");
}

// ---------------------------------------------------------------------------
// testFloatNumberOptionHandler_min_max
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testFloatNumberOptionHandler_min_max` verifies
/// that a `FloatNumberOptionHandler` bounded to [0.0, 10.0] accepts both
/// endpoints, throws an `Exception` for `"-0.1"` and `"10.1"`, and reports
/// `createPossibleValuesString() == "0.0-10.0"`.
#[test]
fn test_float_number_option_handler_min_max() {
    // C++: FloatNumberOptionHandler handler(PREF_TIMEOUT, "", "", 0.0, 10.0);
    let handler =
        FloatNumberOptionHandler::new_with_args(PREF_TIMEOUT, "", "", 0.0, 10.0, '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "0.0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("0.0"));
    handler.parse(&mut option, "10.0").unwrap();
    assert_eq!(option.get(PREF_TIMEOUT), Some("10.0"));
    assert!(handler.parse(&mut option, "-0.1").is_err());
    assert!(handler.parse(&mut option, "10.1").is_err());
    assert_eq!(handler.create_possible_values_string(), "0.0-10.0");
}

// ---------------------------------------------------------------------------
// testHttpProxyOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testHttpProxyOptionHandler` verifies that an
/// `HttpProxyOptionHandler` normalizes proxy values: `"proxy:65535"` becomes
/// `"http://proxy:65535/"` and `"http://proxy:8080"` becomes
/// `"http://proxy:8080/"`. An empty string leaves the option defined but
/// blank. An out-of-range port (`"http://bar:65536"`) throws an `Exception`.
/// `createPossibleValuesString()` returns
/// `"[http://][USER:PASSWORD@]HOST[:PORT]"`. Percent-encoded credentials
/// (`"http://user%40:passwd%40@proxy:8080"`) and IPv6 hosts
/// (`"http://[::1]:8080"`) are preserved and normalized with a trailing
/// slash.
#[test]
fn test_http_proxy_option_handler() {
    // C++: HttpProxyOptionHandler handler(PREF_HTTP_PROXY, "", "");
    let handler = HttpProxyOptionHandler::new_with_args(PREF_HTTP_PROXY, "", "", '\0');
    let mut option = Options::new();
    handler.parse(&mut option, "proxy:65535").unwrap();
    assert_eq!(option.get(PREF_HTTP_PROXY), Some("http://proxy:65535/"));

    handler.parse(&mut option, "http://proxy:8080").unwrap();
    assert_eq!(option.get(PREF_HTTP_PROXY), Some("http://proxy:8080/"));

    handler.parse(&mut option, "").unwrap();
    assert!(option.defined(PREF_HTTP_PROXY));
    assert!(option.blank(PREF_HTTP_PROXY));

    assert!(handler.parse(&mut option, "http://bar:65536").is_err());

    assert_eq!(
        handler.create_possible_values_string(),
        "[http://][USER:PASSWORD@]HOST[:PORT]"
    );

    handler
        .parse(&mut option, "http://user%40:passwd%40@proxy:8080")
        .unwrap();
    assert_eq!(
        option.get(PREF_HTTP_PROXY),
        Some("http://user%40:passwd%40@proxy:8080/")
    );

    handler.parse(&mut option, "http://[::1]:8080").unwrap();
    assert_eq!(option.get(PREF_HTTP_PROXY), Some("http://[::1]:8080/"));
}

// ---------------------------------------------------------------------------
// testDeprecatedOptionHandler
// ---------------------------------------------------------------------------

/// C++ `OptionHandlerTest::testDeprecatedOptionHandler` verifies that a
/// `DeprecatedOptionHandler` wrapping a `DefaultOptionHandler` for
/// `PREF_TIMEOUT` discards parsed values: after `parse(option, "foo")`,
/// `PREF_TIMEOUT` is not defined. When a second handler (`PREF_DIR`) is
/// supplied, the parsed value is redirected to it instead: `PREF_TIMEOUT`
/// stays undefined while `PREF_DIR` becomes `"foo"`.
#[test]
fn test_deprecated_option_handler() {
    {
        let handler = DeprecatedOptionHandler::new(Box::new(DefaultOptionHandler::new(
            PREF_TIMEOUT,
        )));
        let mut option = Options::new();
        handler.parse(&mut option, "foo").unwrap();
        assert!(!option.defined(PREF_TIMEOUT));
    }
    {
        let handler = DeprecatedOptionHandler::new_with_args(
            Box::new(DefaultOptionHandler::new(PREF_TIMEOUT)),
            Some(Box::new(DefaultOptionHandler::new(PREF_DIR))),
            false,
            String::new(),
        );
        let mut option = Options::new();
        handler.parse(&mut option, "foo").unwrap();
        assert!(!option.defined(PREF_TIMEOUT));
        assert_eq!(option.get(PREF_DIR), Some("foo"));
    }
}
