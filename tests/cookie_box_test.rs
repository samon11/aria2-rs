// Migrated from aria2 CookieBoxTest.cc

use aria2_rs::cookie::Cookie;
use aria2_rs::cookie_box::CookieBox;

fn session_cookie(name: &str, value: &str, path: &str, domain: &str, secure: bool) -> Cookie {
    Cookie::new(name, value, 0, false, domain, false, path, secure, false, 0)
}

fn persistent_cookie(
    name: &str,
    value: &str,
    expiry: i64,
    path: &str,
    domain: &str,
    secure: bool,
) -> Cookie {
    Cookie::new(name, value, expiry, true, domain, false, path, secure, false, 0)
}

#[test]
fn test_criteria_find() {
    let mut box_ = CookieBox::new();
    box_.add(persistent_cookie(
        "SESSIONID1",
        "1",
        1181473200,
        "/downloads",
        "rednoah.com",
        false,
    ));
    box_.add(persistent_cookie(
        "SESSIONID2",
        "2",
        1181473200,
        "/downloads",
        "rednoah.com",
        false,
    ));
    box_.add(session_cookie("USER", "user", "/home", "aria.rednoah.com", false));
    box_.add(session_cookie("PASS", "pass", "/downloads", "rednoah.com", true));

    let result = box_.criteria_find("rednoah.com", "/downloads", 1181473100, false);
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].to_string(), "SESSIONID1=1");
    assert_eq!(result[1].to_string(), "SESSIONID2=2");

    let result = box_.criteria_find("rednoah.com", "/downloads", 1181473100, true);
    assert_eq!(result.len(), 3);
    assert_eq!(result[0].to_string(), "SESSIONID1=1");
    assert_eq!(result[1].to_string(), "SESSIONID2=2");
    assert_eq!(result[2].to_string(), "PASS=pass");

    let result = box_.criteria_find("aria.rednoah.com", "/", 1181473100, false);
    assert_eq!(result.len(), 0);

    let result = box_.criteria_find("aria.rednoah.com", "/home", 1181473100, false);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].to_string(), "USER=user");

    let result = box_.criteria_find("rednoah.com", "/downloads", 1181473200, false);
    assert_eq!(result.len(), 0);
}
