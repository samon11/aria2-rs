// Migrated from aria2 test/TimeTest.cc

//! Test-first migration of the C++ Time tests.

use aria2_rs::time::Time;

const EPOCH: i64 = 1220714793;

/// `Time::parse_rfc1123` parses `"Sat, 06 Sep 2008 15:26:33 GMT"` into
/// epoch 1220714793.
#[test]
fn test_parse_rfc1123() {
    let t = Time::parse_rfc1123("Sat, 06 Sep 2008 15:26:33 GMT");
    assert!(t.good());
    assert_eq!(t.get_time_from_epoch(), EPOCH);
}

/// `Time::parse_rfc850` parses `"Saturday, 06-Sep-08 15:26:33 GMT"`.
#[test]
fn test_parse_rfc850() {
    let t = Time::parse_rfc850("Saturday, 06-Sep-08 15:26:33 GMT");
    assert!(t.good());
    assert_eq!(t.get_time_from_epoch(), EPOCH);
}

/// `Time::parse_rfc850_ext` parses `"Saturday, 06-Sep-2008 15:26:33 GMT"`.
#[test]
fn test_parse_rfc850_ext() {
    let t = Time::parse_rfc850_ext("Saturday, 06-Sep-2008 15:26:33 GMT");
    assert!(t.good());
    assert_eq!(t.get_time_from_epoch(), EPOCH);
}

/// `Time::parse_ascctime` parses `"Sun Sep  6 15:26:33 2008"`.
#[test]
fn test_parse_ascctime() {
    let t = Time::parse_ascctime("Sun Sep  6 15:26:33 2008");
    assert!(t.good());
    assert_eq!(t.get_time_from_epoch(), EPOCH);
}

/// `Time::parse_http_date` dispatches across all supported formats.
#[test]
fn test_parse_http_date() {
    assert_eq!(
        Time::parse_http_date("Sat, 06 Sep 2008 15:26:33 GMT").get_time_from_epoch(),
        EPOCH
    );
    assert_eq!(
        Time::parse_http_date("Sat, 06-Sep-2008 15:26:33 GMT").get_time_from_epoch(),
        EPOCH
    );
    assert_eq!(
        Time::parse_http_date("Sat, 06-Sep-08 15:26:33 GMT").get_time_from_epoch(),
        EPOCH
    );
    assert_eq!(
        Time::parse_http_date("Sun Sep  6 15:26:33 2008").get_time_from_epoch(),
        EPOCH
    );
    assert!(Time::parse_http_date("Sat, 2008-09-06 15:26:33 GMT").bad());
}

/// `Time` ordering.
#[test]
fn test_operator_less() {
    let a = Time::from_epoch(1);
    let b = Time::from_epoch(2);
    let c = Time::from_epoch(1);
    assert!(a < b);
    assert!(!(a < c));
    assert!(!(b < a));
}

/// A `Time` from epoch 1220714793 formats back to the RFC 1123 string.
#[test]
fn test_to_http_date() {
    let t = Time::from_epoch(EPOCH);
    assert_eq!(t.to_http_date(), "Sat, 06 Sep 2008 15:26:33 GMT");
}