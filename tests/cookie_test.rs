// Migrated from aria2 CookieTest.cc

use aria2_rs::cookie::Cookie;

fn create_session_cookie(
    name: &str,
    value: &str,
    domain: &str,
    host_only: bool,
    path: &str,
    secure: bool,
) -> Cookie {
    Cookie::new(
        name,
        value,
        0,
        false,
        domain,
        host_only,
        path,
        secure,
        false,
        0,
    )
}

fn create_cookie(
    name: &str,
    value: &str,
    expiry_time: i64,
    domain: &str,
    host_only: bool,
    path: &str,
    secure: bool,
) -> Cookie {
    Cookie::new(
        name,
        value,
        expiry_time,
        true,
        domain,
        host_only,
        path,
        secure,
        false,
        0,
    )
}

#[test]
fn test_operator_equal() {
    let a = create_session_cookie("k", "v", "localhost", true, "/", false);
    let b = create_session_cookie("k", "v", "localhost", true, "/", true);
    let wrong_path = create_session_cookie("k", "v", "localhost", true, "/a", false);
    let wrong_domain = create_session_cookie("k", "v", "mydomain", true, "/", false);
    let wrong_name = create_session_cookie("h", "v", "localhost", true, "/a", false);
    let case_sensitive_name = create_session_cookie("K", "v", "localhost", true, "/a", false);

    assert_eq!(a, b);
    assert_ne!(a, wrong_path);
    assert_ne!(a, wrong_domain);
    assert_ne!(a, wrong_name);
    assert_ne!(a, case_sensitive_name);
}

#[test]
fn test_match() {
    let c = create_session_cookie("k", "v", "aria2.org", false, "/downloads", false);
    let c2 = create_session_cookie("k", "v", "aria2.org", false, "/downloads", false);
    let c3 = create_session_cookie("k", "v", "aria2.org", true, "/downloads", false);
    let c4 = create_session_cookie("k", "v", "localhost", true, "/downloads", false);
    assert!(c.match_request("www.aria2.org", "/downloads", 0, false));
    assert!(c2.match_request("www.aria2.org", "/downloads", 0, false));
    assert!(!c.match_request("www.aria.org", "/downloads", 0, false));
    assert!(!c.match_request("www.aria2.org", "/examples", 0, false));
    assert!(c.match_request("www.aria2.org", "/downloads", 0, true));
    assert!(c.match_request("www.aria2.org", "/downloads/latest", 0, false));
    assert!(!c.match_request("www.aria2.org", "/downloadss/latest", 0, false));
    assert!(!c.match_request("www.aria2.org", "/DOWNLOADS", 0, false));
    assert!(!c3.match_request("www.aria2.org", "/downloads", 0, false));
    assert!(c4.match_request("localhost", "/downloads", 0, false));

    let secure_cookie = create_session_cookie("k", "v", "secure.aria2.org", false, "/", true);
    assert!(secure_cookie.match_request("secure.aria2.org", "/", 0, true));
    assert!(!secure_cookie.match_request("secure.aria2.org", "/", 0, false));
    assert!(!secure_cookie.match_request("ssecure.aria2.org", "/", 0, true));
    assert!(secure_cookie.match_request("www.secure.aria2.org", "/", 0, true));

    let expire_test = create_cookie("k", "v", 1000, "aria2.org", false, "/", false);
    assert!(expire_test.match_request("www.aria2.org", "/", 999, false));
    assert!(expire_test.match_request("www.aria2.org", "/", 1000, false));
    assert!(!expire_test.match_request("www.aria2.org", "/", 1001, false));

    let from_numeric_host = create_session_cookie("k", "v", "192.168.1.1", true, "/foo", false);
    assert!(from_numeric_host.match_request("192.168.1.1", "/foo", 0, false));
    assert!(!from_numeric_host.match_request("www.aria2.org", "/foo", 0, false));
    assert!(!from_numeric_host.match_request("1.192.168.1.1", "/foo", 0, false));
    assert!(!from_numeric_host.match_request("192.168.1.1", "/", 0, false));
}

#[test]
fn test_is_expired() {
    let cookie = create_cookie("k", "v", 1000, "localhost", true, "/", false);
    assert!(cookie.is_expired(1001));
    assert!(!cookie.is_expired(1000));
    assert!(!cookie.is_expired(999));
    let session_cookie = create_session_cookie("k", "v", "localhost", true, "/", false);
    assert!(!session_cookie.is_expired(i64::MAX));
}

#[test]
fn test_to_ns_cookie_format() {
    assert_eq!(
        create_cookie("hello", "world", 12345678, "domain.org", false, "/", false)
            .to_ns_cookie_format(),
        ".domain.org\tTRUE\t/\tFALSE\t12345678\thello\tworld"
    );
    assert_eq!(
        create_session_cookie("hello", "world", "domain.org", true, "/", true)
            .to_ns_cookie_format(),
        "domain.org\tFALSE\t/\tTRUE\t0\thello\tworld"
    );
}
