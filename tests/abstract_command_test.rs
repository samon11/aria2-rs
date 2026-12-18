// Migrated from aria2-src/test/AbstractCommandTest.cc
//
// AbstractCommand::getProxyUri selects the proxy URI for a protocol,
// honoring per-protocol options (http-proxy, ftp-proxy, https-proxy),
// the all-proxy fallback, and per-protocol/all proxy user and password
// overrides.

use aria2_rs::abstract_command::get_proxy_uri;
use aria2_rs::option::Options;

/// Mirrors AbstractCommandTest::testGetProxyUri.
///
/// Given an empty option set, getProxyUri returns an empty string for
/// any protocol.
///
/// With http-proxy="http://hu:hp@httpproxy/" and
/// ftp-proxy="ftp://fu:fp@ftpproxy/":
///   getProxyUri("http") == "http://hu:hp@httpproxy/"
///   getProxyUri("ftp")  == "ftp://fu:fp@ftpproxy/"
///
/// After all-proxy="http://au:ap@allproxy/":
///   getProxyUri("https") == "http://au:ap@allproxy/"
///
/// After all-proxy-user="aunew" and all-proxy-passwd="apnew":
///   getProxyUri("https") == "http://aunew:apnew@allproxy/"
///
/// After https-proxy="http://hsu:hsp@httpsproxy/":
///   getProxyUri("https") == "http://hsu:hsp@httpsproxy/"
///
/// An unknown protocol yields an empty string.
///
/// After http-proxy-user="hunew":
///   getProxyUri("http") == "http://hunew:hp@httpproxy/"
///
/// After http-proxy-passwd="hpnew":
///   getProxyUri("http") == "http://hunew:hpnew@httpproxy/"
///
/// After http-proxy-user="" (empty override clears the user but keeps
/// the original password behavior):
///   getProxyUri("http") == "http://httpproxy/"
#[test]
fn test_get_proxy_uri() {
    let op = Options::new();
    // Empty option set: no proxy for any protocol.
    assert_eq!(get_proxy_uri("http", &op), "");
    assert_eq!(get_proxy_uri("ftp", &op), "");
    assert_eq!(get_proxy_uri("https", &op), "");

    let mut op = Options::new();
    op.put("http-proxy", "http://hu:hp@httpproxy/");
    op.put("ftp-proxy", "ftp://fu:fp@ftpproxy/");
    assert_eq!(get_proxy_uri("http", &op), "http://hu:hp@httpproxy/");
    assert_eq!(get_proxy_uri("ftp", &op), "ftp://fu:fp@ftpproxy/");

    // https falls back to all-proxy.
    op.put("all-proxy", "http://au:ap@allproxy/");
    assert_eq!(get_proxy_uri("https", &op), "http://au:ap@allproxy/");

    // all-proxy user/password overrides.
    op.put("all-proxy-user", "aunew");
    op.put("all-proxy-passwd", "apnew");
    assert_eq!(get_proxy_uri("https", &op), "http://aunew:apnew@allproxy/");

    // Per-protocol https-proxy takes precedence over all-proxy.
    op.put("https-proxy", "http://hsu:hsp@httpsproxy/");
    assert_eq!(get_proxy_uri("https", &op), "http://hsu:hsp@httpsproxy/");

    // Unknown protocol.
    assert_eq!(get_proxy_uri("unknown", &op), "");

    // http-proxy-user override.
    op.put("http-proxy-user", "hunew");
    assert_eq!(get_proxy_uri("http", &op), "http://hunew:hp@httpproxy/");

    // http-proxy-passwd override.
    op.put("http-proxy-passwd", "hpnew");
    assert_eq!(get_proxy_uri("http", &op), "http://hunew:hpnew@httpproxy/");

    // Empty http-proxy-user override clears the user; with no username
    // construct() omits the userinfo entirely.
    op.put("http-proxy-user", "");
    assert_eq!(get_proxy_uri("http", &op), "http://httpproxy/");
}