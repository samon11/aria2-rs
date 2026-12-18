// Migrated from aria2 NsCookieParserTest.cc

use aria2_rs::ns_cookie_parser::NsCookieParser;

fn test_file(filename: &str) -> String {
    format!(
        "{}/../aria2-src/test/{}",
        env!("CARGO_MANIFEST_DIR"),
        filename
    )
}

#[test]
fn test_parse() {
    let parser = NsCookieParser::new();
    let cookies = parser.parse(&test_file("nscookietest.txt"), 0).unwrap();
    assert_eq!(cookies.len(), 5);

    let c = &cookies[0];
    assert_eq!(c.get_name(), "JSESSIONID");
    assert_eq!(c.get_value(), "123456789");
    assert_eq!(c.get_expiry_time(), 2147483647);
    assert!(c.get_persistent());
    assert_eq!(c.get_domain(), "localhost");
    assert!(c.get_host_only());
    assert_eq!(c.get_path(), "/");
    assert!(c.get_secure());

    let c = &cookies[1];
    assert_eq!(c.get_name(), "user");
    assert_eq!(c.get_value(), "me");
    assert_eq!(c.get_expiry_time(), 1000);
    assert!(c.get_persistent());
    assert_eq!(c.get_domain(), "expired");
    assert!(c.get_host_only());
    assert_eq!(c.get_path(), "/");
    assert!(!c.get_secure());

    let c = &cookies[2];
    assert_eq!(c.get_name(), "passwd");
    assert_eq!(c.get_value(), "secret");
    assert_eq!(c.get_expiry_time(), i64::MAX);
    assert!(!c.get_persistent());
    assert_eq!(c.get_domain(), "192.168.0.1");
    assert!(c.get_host_only());
    assert_eq!(c.get_path(), "/cgi-bin");
    assert!(!c.get_secure());

    let c = &cookies[3];
    assert_eq!(c.get_name(), "TAX");
    assert_eq!(c.get_value(), "1000");
    assert_eq!(c.get_expiry_time(), 1463304912);
    assert!(c.get_persistent());
    assert_eq!(c.get_domain(), "something");
    assert!(c.get_host_only());
    assert_eq!(c.get_path(), "/");
    assert!(!c.get_secure());

    let c = &cookies[4];
    assert_eq!(c.get_name(), "novalue");
    assert_eq!(c.get_value(), "");
    assert_eq!(c.get_expiry_time(), 2147483647);
    assert!(c.get_persistent());
    assert_eq!(c.get_domain(), "example.org");
    assert!(!c.get_host_only());
    assert_eq!(c.get_path(), "/");
    assert!(!c.get_secure());
}

#[test]
fn test_parse_file_not_found() {
    let parser = NsCookieParser::new();
    assert!(parser.parse(&test_file("fileNotFound"), 0).is_err());
}
