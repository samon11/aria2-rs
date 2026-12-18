// Migrated from aria2 test/RequestTest.cc

use aria2_rs::request::Request;

/// C++ `testSetUri1`: checks `Request::setUri()` parsing of a plain URI and the
/// resulting request fields.
///
/// Input: `req.setUri("http://aria.rednoah.com/")` returns `true`. Expected:
/// - `getUri()` == `"http://aria.rednoah.com/"`
/// - `getCurrentUri()` == `"http://aria.rednoah.com/"`
/// - `getReferer()` == `""`
/// - `getProtocol()` == `"http"`
/// - `getPort()` == `80`
/// - `getHost()` == `"aria.rednoah.com"`
/// - `getDir()` == `"/"`
/// - `getFile()` == `""`
/// - `getQuery()` == `""`
/// - `getUsername()` == `""`
/// - `getPassword()` == `""`
/// - `isIPv6LiteralAddress()` == `false`
#[test]
fn test_set_uri1() {
    let mut req = Request::new();
    assert!(req.set_uri("http://aria.rednoah.com/"));
    assert_eq!(req.get_uri(), "http://aria.rednoah.com/");
    assert_eq!(req.get_current_uri(), "http://aria.rednoah.com/");
    assert_eq!(req.get_referer(), "");
    assert_eq!(req.get_protocol(), "http");
    assert_eq!(req.get_port(), 80);
    assert_eq!(req.get_host(), "aria.rednoah.com");
    assert_eq!(req.get_dir(), "/");
    assert_eq!(req.get_file(), "");
    assert_eq!(req.get_query(), "");
    assert_eq!(req.get_username(), "");
    assert_eq!(req.get_password(), "");
    assert!(!req.is_ipv6_literal_address());
}

/// C++ `testSetUri2`: checks `setUri()` with an explicit port and file, plus
/// that a subsequent `setReferer()` does not disturb the parsed URI.
///
/// Input: `req.setUri("http://aria.rednoah.com:8080/index.html")` returns
/// `true`; then `req.setReferer("http://aria.rednoah.com:8080")`. Expected:
/// - `getReferer()` == `"http://aria.rednoah.com:8080"` (unchanged)
/// - `getProtocol()` == `"http"`
/// - `getPort()` == `8080`
/// - `getHost()` == `"aria.rednoah.com"`
/// - `getDir()` == `"/"`
/// - `getFile()` == `"index.html"`
/// - `getQuery()` == `""`
#[test]
fn test_set_uri2() {
    let mut req = Request::new();
    assert!(req.set_uri("http://aria.rednoah.com:8080/index.html"));
    req.set_referer("http://aria.rednoah.com:8080");
    assert_eq!(req.get_referer(), "http://aria.rednoah.com:8080");
    assert_eq!(req.get_protocol(), "http");
    assert_eq!(req.get_port(), 8080);
    assert_eq!(req.get_host(), "aria.rednoah.com");
    assert_eq!(req.get_dir(), "/");
    assert_eq!(req.get_file(), "index.html");
    assert_eq!(req.get_query(), "");
}

/// C++ `testSetUri7`: checks that an invalid URI is rejected.
///
/// Input: `req.setUri("http://")`. Expected: returns `false`.
#[test]
fn test_set_uri7() {
    let mut req = Request::new();
    assert!(!req.set_uri("http://"));
}

/// C++ `testSetUri_supportsPersistentConnection`: checks that `setUri()`
/// resets the persistent-connection flag back to its default (`true`).
///
/// Sequence:
/// - `req.setUri("http://host/file")` returns `true`.
/// - `req.supportsPersistentConnection(false)`; then
///   `req.supportsPersistentConnection()` == `false`.
/// - `req.setUri("http://host/file")` again; then
///   `req.supportsPersistentConnection()` == `true`.
#[test]
fn test_set_uri_supports_persistent_connection() {
    let mut req = Request::new();
    assert!(req.set_uri("http://host/file"));
    req.set_supports_persistent_connection(false);
    assert!(!req.supports_persistent_connection());
    assert!(req.set_uri("http://host/file"));
    assert!(req.supports_persistent_connection());
}

/// C++ `testRedirectUri`: exercises `Request::redirectUri()` with absolute
/// paths, absolute URIs, relative paths, network-path references, and a query
/// containing `http://`. Verifies redirect counting and that redirection
/// resets the persistent-connection flag to `true`.
///
/// Setup: `req.supportsPersistentConnection(false)`;
/// `req.setUri("http://aria.rednoah.com:8080/aria2/index.html")`. Then:
/// - `redirectUri("/foo")` -> `true`; `getCurrentUri()` ==
///   `"http://aria.rednoah.com:8080/foo"`; `getRedirectCount()` == `1`.
/// - `redirectUri("http://aria.rednoah.co.jp/")` -> `true`;
///   `supportsPersistentConnection()` == `true`; `getUri()` ==
///   `"http://aria.rednoah.com:8080/aria2/index.html"` (unchanged);
///   `getCurrentUri()` == `"http://aria.rednoah.co.jp/"`; `getProtocol()` ==
///   `"http"`; `getHost()` == `"aria.rednoah.co.jp"`; `getPort()` == `80`;
///   `getDir()` == `"/"`; `getFile()` == `""`; `getQuery()` == `""`;
///   `getRedirectCount()` == `2`.
/// - `redirectUri("/abspath/to/file")` -> `true`; `getCurrentUri()` ==
///   `"http://aria.rednoah.co.jp/abspath/to/file"`;
///   `getRedirectCount()` == `3`.
/// - `redirectUri("relativepath/to/file")` -> `true`; `getCurrentUri()` ==
///   `"http://aria.rednoah.co.jp/abspath/to/relativepath/to/file"`;
///   `getRedirectCount()` == `4`.
/// - `redirectUri("//host/to/file")` -> `true`; `getCurrentUri()` ==
///   `"http://host/to/file"`; `getRedirectCount()` == `5`.
/// - `redirectUri("/abspath?uri=http://foo")` -> `true`; `getCurrentUri()` ==
///   `"http://host/abspath?uri=http://foo"`; `getRedirectCount()` == `6`.
#[test]
fn test_redirect_uri() {
    let mut req = Request::new();
    req.set_supports_persistent_connection(false);
    assert!(req.set_uri("http://aria.rednoah.com:8080/aria2/index.html"));
    // setUri resets the flag back to true.
    assert!(req.supports_persistent_connection());
    req.set_supports_persistent_connection(false);

    assert!(req.redirect_uri("/foo"));
    assert_eq!(req.get_current_uri(), "http://aria.rednoah.com:8080/foo");
    assert_eq!(req.get_redirect_count(), 1);

    assert!(req.redirect_uri("http://aria.rednoah.co.jp/"));
    assert!(req.supports_persistent_connection());
    assert_eq!(req.get_uri(), "http://aria.rednoah.com:8080/aria2/index.html");
    assert_eq!(req.get_current_uri(), "http://aria.rednoah.co.jp/");
    assert_eq!(req.get_protocol(), "http");
    assert_eq!(req.get_host(), "aria.rednoah.co.jp");
    assert_eq!(req.get_port(), 80);
    assert_eq!(req.get_dir(), "/");
    assert_eq!(req.get_file(), "");
    assert_eq!(req.get_query(), "");
    assert_eq!(req.get_redirect_count(), 2);

    assert!(req.redirect_uri("/abspath/to/file"));
    assert_eq!(req.get_current_uri(), "http://aria.rednoah.co.jp/abspath/to/file");
    assert_eq!(req.get_redirect_count(), 3);

    assert!(req.redirect_uri("relativepath/to/file"));
    assert_eq!(
        req.get_current_uri(),
        "http://aria.rednoah.co.jp/abspath/to/relativepath/to/file"
    );
    assert_eq!(req.get_redirect_count(), 4);

    assert!(req.redirect_uri("//host/to/file"));
    assert_eq!(req.get_current_uri(), "http://host/to/file");
    assert_eq!(req.get_redirect_count(), 5);

    assert!(req.redirect_uri("/abspath?uri=http://foo"));
    assert_eq!(req.get_current_uri(), "http://host/abspath?uri=http://foo");
    assert_eq!(req.get_redirect_count(), 6);
}

/// C++ `testRedirectUri2`: checks that the referer is preserved across a
/// redirection.
///
/// Sequence:
/// - `req.setUri("http://aria.rednoah.com/download.html")`
/// - `req.setReferer("http://aria.rednoah.com/")`
/// - `req.redirectUri("http://aria.rednoah.com/403.html")`
/// Expected: `getReferer()` == `"http://aria.rednoah.com/"` (unchanged).
#[test]
fn test_redirect_uri2() {
    let mut req = Request::new();
    assert!(req.set_uri("http://aria.rednoah.com/download.html"));
    req.set_referer("http://aria.rednoah.com/");
    assert!(req.redirect_uri("http://aria.rednoah.com/403.html"));
    assert_eq!(req.get_referer(), "http://aria.rednoah.com/");
}

/// C++ `testRedirectUri_supportsPersistentConnection`: checks that
/// `redirectUri()` resets the persistent-connection flag to `true`.
///
/// Sequence:
/// - `req.setUri("http://host/file")` returns `true`.
/// - `req.supportsPersistentConnection(false)`; then
///   `req.supportsPersistentConnection()` == `false`.
/// - `req.redirectUri("http://host/file")`; then
///   `req.supportsPersistentConnection()` == `true`.
#[test]
fn test_redirect_uri_supports_persistent_connection() {
    let mut req = Request::new();
    assert!(req.set_uri("http://host/file"));
    req.set_supports_persistent_connection(false);
    assert!(!req.supports_persistent_connection());
    assert!(req.redirect_uri("http://host/file"));
    assert!(req.supports_persistent_connection());
}

/// C++ `testRedirectUri_uriNormalization`: checks that `redirectUri()`
/// normalizes the resulting URI (strips fragments, resolves `.`/`..` segments,
/// preserves queries).
///
/// Setup: `req.setUri("http://host/file?a")` returns `true`. Then:
/// - `redirectUri("/redir1")` -> `getCurrentUri()` == `"http://host/redir1"`.
/// - `redirectUri("/redir2?b")` -> `getCurrentUri()` == `"http://host/redir2?b"`.
/// - `redirectUri("/redir3?c#d")` -> `getCurrentUri()` == `"http://host/redir3?c"`
///   (fragment `#d` stripped).
/// - `redirectUri("/redir4/gone/.././2nd/foo?a")` -> `getCurrentUri()` ==
///   `"http://host/redir4/2nd/foo?a"` (path normalized).
/// - `redirectUri("../new2nd/bar?b")` -> `getCurrentUri()` ==
///   `"http://host/redir4/new2nd/bar?b"`.
#[test]
fn test_redirect_uri_uri_normalization() {
    let mut req = Request::new();
    assert!(req.set_uri("http://host/file?a"));

    assert!(req.redirect_uri("/redir1"));
    assert_eq!(req.get_current_uri(), "http://host/redir1");

    assert!(req.redirect_uri("/redir2?b"));
    assert_eq!(req.get_current_uri(), "http://host/redir2?b");

    assert!(req.redirect_uri("/redir3?c#d"));
    assert_eq!(req.get_current_uri(), "http://host/redir3?c");

    assert!(req.redirect_uri("/redir4/gone/.././2nd/foo?a"));
    assert_eq!(req.get_current_uri(), "http://host/redir4/2nd/foo?a");

    assert!(req.redirect_uri("../new2nd/bar?b"));
    assert_eq!(req.get_current_uri(), "http://host/redir4/new2nd/bar?b");
}

/// C++ `testResetUri`: checks that `resetUri()` restores the original URI after
/// a redirection and leaves the referer unchanged.
///
/// Sequence:
/// - `req.setUri("http://aria.rednoah.com:8080/aria2/index.html")`
/// - `req.setReferer("http://aria.rednoah.com:8080/")`
/// - `req.redirectUri("ftp://aria.rednoah.co.jp/index_en.html?view=wide")`
/// - `req.resetUri()` returns `true`.
/// Expected:
/// - `getUri()` == `"http://aria.rednoah.com:8080/aria2/index.html"`
/// - `getCurrentUri()` == `getUri()`
/// - `getReferer()` == `"http://aria.rednoah.com:8080/"` (unchanged)
/// - `getProtocol()` == `"http"`; `getPort()` == `8080`; `getHost()` ==
///   `"aria.rednoah.com"`; `getDir()` == `"/aria2/"`; `getFile()` ==
///   `"index.html"`; `getQuery()` == `""`.
#[test]
fn test_reset_uri() {
    let mut req = Request::new();
    assert!(req.set_uri("http://aria.rednoah.com:8080/aria2/index.html"));
    req.set_referer("http://aria.rednoah.com:8080/");
    assert!(req.redirect_uri("ftp://aria.rednoah.co.jp/index_en.html?view=wide"));
    assert!(req.reset_uri());
    assert_eq!(req.get_uri(), "http://aria.rednoah.com:8080/aria2/index.html");
    assert_eq!(req.get_current_uri(), req.get_uri());
    assert_eq!(req.get_referer(), "http://aria.rednoah.com:8080/");
    assert_eq!(req.get_protocol(), "http");
    assert_eq!(req.get_port(), 8080);
    assert_eq!(req.get_host(), "aria.rednoah.com");
    assert_eq!(req.get_dir(), "/aria2/");
    assert_eq!(req.get_file(), "index.html");
    assert_eq!(req.get_query(), "");
}

/// C++ `testResetUri_supportsPersistentConnection`: checks that `resetUri()`
/// resets the persistent-connection flag to `true`.
///
/// Sequence:
/// - `req.setUri("http://host/file")` returns `true`.
/// - `req.supportsPersistentConnection(false)`; then
///   `req.supportsPersistentConnection()` == `false`.
/// - `req.resetUri()`; then `req.supportsPersistentConnection()` == `true`.
#[test]
fn test_reset_uri_supports_persistent_connection() {
    let mut req = Request::new();
    assert!(req.set_uri("http://host/file"));
    req.set_supports_persistent_connection(false);
    assert!(!req.supports_persistent_connection());
    assert!(req.reset_uri());
    assert!(req.supports_persistent_connection());
}

/// C++ `testInnerLink`: checks that a URI fragment is kept in `getUri()` but
/// stripped from `getCurrentUri()`.
///
/// Input: `req.setUri("http://aria.rednoah.com/index.html#download")` returns
/// `true`. Expected:
/// - `getUri()` == `"http://aria.rednoah.com/index.html#download"`
/// - `getCurrentUri()` == `"http://aria.rednoah.com/index.html"`
/// - `getFile()` == `"index.html"`
/// - `getQuery()` == `""`
#[test]
fn test_inner_link() {
    let mut req = Request::new();
    assert!(req.set_uri("http://aria.rednoah.com/index.html#download"));
    assert_eq!(req.get_uri(), "http://aria.rednoah.com/index.html#download");
    assert_eq!(req.get_current_uri(), "http://aria.rednoah.com/index.html");
    assert_eq!(req.get_file(), "index.html");
    assert_eq!(req.get_query(), "");
}

/// C++ `testInnerLinkInReferer`: checks that a fragment in the referer is
/// stripped when set.
///
/// Input: `req.setReferer("http://aria.rednoah.com/home.html#top")`. Expected:
/// `getReferer()` == `"http://aria.rednoah.com/home.html"`.
#[test]
fn test_inner_link_in_referer() {
    let mut req = Request::new();
    req.set_referer("http://aria.rednoah.com/home.html#top");
    assert_eq!(req.get_referer(), "http://aria.rednoah.com/home.html");
}

/// C++ `testGetURIHost`: checks `Request::getURIHost()` for an IPv6 literal
/// address.
///
/// Input: `req.setUri("http://[::1]")` returns `true`. Expected:
/// `getURIHost()` == `"[::1]"`.
#[test]
fn test_get_uri_host() {
    let mut req = Request::new();
    assert!(req.set_uri("http://[::1]"));
    assert_eq!(req.get_uri_host(), "[::1]");
}