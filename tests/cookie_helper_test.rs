// Migrated from aria2 CookieHelperTest.cc

use aria2_rs::cookie_helper::{domain_match, parse, parse_date, path_match, reverse_domain_level};

#[test]
fn test_parse_date() {
    assert_eq!(
        parse_date("Sat, 06 Sep 2008 15:26:33 GMT"),
        Some(1220714793)
    );
    assert_eq!(
        parse_date("Saturday, 06-Sep-08 15:26:33 GMT"),
        Some(1220714793)
    );
    assert_eq!(parse_date("Sun Sep  6 15:26:33 2008"), Some(1220714793));
    assert_eq!(parse_date("Thu Jan 1 0:0:0 1970"), Some(0));

    assert!(parse_date("Thu Jan 1 1970 0:").is_none());
    assert!(parse_date("Thu Jan 1 1970 0:0").is_none());
    assert!(parse_date("Thu Jan 1 1970 0:0:").is_none());

    assert!(parse_date("Tue, 29 Feb 2000 00:00:00 GMT").is_some());
    assert!(parse_date("Thu, 29 Feb 2001 00:00:00 GMT").is_none());
}

#[test]
fn test_domain_match() {
    assert!(domain_match("localhost", "localhost"));
    assert!(domain_match("192.168.0.1", "192.168.0.1"));
    assert!(domain_match("www.example.org", "example.org"));
    assert!(!domain_match("192.168.0.1", "0.1"));
    assert!(!domain_match("example.org", "example.com"));
    assert!(!domain_match("example.org", "www.example.org"));
}

#[test]
fn test_path_match() {
    assert!(path_match("/", "/"));
    assert!(path_match("/foo/", "/foo"));
    assert!(!path_match("/bar/", "/foo"));
    assert!(!path_match("/foo", "/bar/foo"));
    assert!(path_match("/foo/bar", "/foo/"));
}

#[test]
fn test_parse() {
    let creation_date: i64 = 141;
    {
        let s = concat!(
            "ID=123456789; expires=Sun, 10-Jun-2007 11:00:00 GMT;",
            "path=/foo; domain=localhost; secure;httpOnly   "
        );
        let c = parse(s, "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_name(), "ID");
        assert_eq!(c.get_value(), "123456789");
        assert_eq!(c.get_expiry_time(), 1181473200);
        assert!(c.get_persistent());
        assert_eq!(c.get_domain(), "localhost");
        assert!(!c.get_host_only());
        assert_eq!(c.get_path(), "/foo");
        assert!(c.get_secure());
        assert!(c.get_http_only());
        assert_eq!(c.get_creation_time(), 141);
        assert_eq!(c.get_last_access_time(), 141);
    }
    {
        let c = parse("id=; Max-Age=0;", "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_name(), "id");
        assert_eq!(c.get_expiry_time(), 0);
        assert!(c.get_persistent());
        assert_eq!(c.get_domain(), "localhost");
        assert!(c.get_host_only());
        assert_eq!(c.get_path(), "/");
        assert!(!c.get_secure());
        assert!(!c.get_http_only());
    }
    {
        let c = parse("id=; Max-Age=-100;", "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_expiry_time(), 0);
        assert!(c.get_persistent());
    }
    {
        let c = parse("id=; Max-Age=100;", "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_expiry_time(), creation_date + 100);
        assert!(c.get_persistent());
    }
    {
        let c = parse(
            "id=; Max-Age=9223372036854775807;",
            "localhost",
            "/",
            creation_date,
        )
        .unwrap();
        assert_eq!(c.get_expiry_time(), i64::MAX);
        assert!(c.get_persistent());
    }
    assert!(parse("id=; Max-Age=X;", "localhost", "/", creation_date).is_none());
    assert!(parse("id=; Max-Age=100garbage;", "localhost", "/", creation_date).is_none());
    {
        let c = parse(
            "id=; Max-Age=100;expires=Sun, 10-Jun-2007 11:00:00 GMT;",
            "localhost",
            "/",
            creation_date,
        )
        .unwrap();
        assert_eq!(c.get_expiry_time(), creation_date + 100);
        assert!(c.get_persistent());
    }
    assert!(parse(
        "id=; expires=2007-10-01 11:00:00 GMT;",
        "localhost",
        "/",
        creation_date
    )
    .is_none());
    {
        let c = parse("id=;", "localhost", "/", creation_date).unwrap();
        assert!(!c.get_persistent());
    }
    {
        let c = parse("id=; path=abc", "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_path(), "/");
    }
    assert!(parse("id=; domain=.example.org", "www.example.org", "/", creation_date).is_some());
    assert!(parse("id=; domain=www.example.org", "example.org", "/", creation_date).is_none());
    assert!(parse("id=; domain=.", "localhost", "/", creation_date).is_none());
    assert!(parse("", "localhost", "/", creation_date).is_none());
    assert!(parse("=", "localhost", "/", creation_date).is_none());
    {
        let c = parse(
            "id=;domain=a.example.org;domain=.example.org",
            "b.example.org",
            "/",
            creation_date,
        )
        .unwrap();
        assert_eq!(c.get_domain(), "example.org");
    }
    {
        let c = parse("id=;", "192.168.0.1", "/", creation_date).unwrap();
        assert_eq!(c.get_domain(), "192.168.0.1");
        assert!(c.get_host_only());
    }
    {
        let c = parse("id=; domain=192.168.0.1", "192.168.0.1", "/", creation_date).unwrap();
        assert_eq!(c.get_domain(), "192.168.0.1");
        assert!(c.get_host_only());
    }
    {
        let c = parse("id=\"foo\";", "localhost", "/", creation_date).unwrap();
        assert_eq!(c.get_value(), "foo");
    }
    {
        let c = parse("id=;", "localhost", "/foo", creation_date).unwrap();
        assert_eq!(c.get_path(), "/foo");
    }
}

#[test]
fn test_reverse_domain_level() {
    assert_eq!(
        reverse_domain_level("aria2.sourceforge.net"),
        "net.sourceforge.aria2"
    );
    assert_eq!(reverse_domain_level("localhost"), "localhost");
    assert_eq!(reverse_domain_level(""), "");
    assert_eq!(reverse_domain_level("."), "");
    assert_eq!(reverse_domain_level(".foo"), "foo.");
    assert_eq!(reverse_domain_level("foo."), "foo");
}
