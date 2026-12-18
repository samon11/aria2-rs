// Migrated from aria2 CookieStorageTest.cc

use aria2_rs::cookie::Cookie;
use aria2_rs::cookie_storage::{CookieStorage, MAX_COOKIE_PER_DOMAIN};
use std::fs;
use std::path::PathBuf;

fn test_dir(filename: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("aria2-src")
        .join("test")
        .join(filename)
}

fn output_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("aria2-rs-cookie-storage-tests");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn create_session_cookie(
    name: &str,
    value: &str,
    domain: &str,
    host_only: bool,
    path: &str,
    secure: bool,
) -> Cookie {
    Cookie::new(name, value, 0, false, domain, host_only, path, secure, false, 0)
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
fn test_store() {
    let mut storage = CookieStorage::new();
    let now = 999;
    let good_cookie = || {
        let mut cookie = create_session_cookie("k", "v", "localhost", true, "/", false);
        cookie.set_creation_time(now);
        cookie
    };

    assert!(storage.store(good_cookie(), now));
    assert_eq!(storage.size(), 1);
    assert!(storage.contains(&good_cookie()));

    let another_cookie = || create_session_cookie("k", "v", "mirror", true, "/", true);
    assert!(storage.store(another_cookie(), now));
    assert_eq!(storage.size(), 2);
    assert!(storage.contains(&another_cookie()));
    assert!(storage.contains(&good_cookie()));

    let now = 1000;
    let update_good_cookie = || {
        let mut cookie = create_session_cookie("k", "v2", "localhost", true, "/", false);
        cookie.set_creation_time(now);
        cookie
    };
    assert!(storage.store(update_good_cookie(), now));
    assert_eq!(storage.size(), 2);
    assert!(storage.contains(&update_good_cookie()));
    assert!(storage.contains(&another_cookie()));
    let cookies = storage.criteria_find("localhost", "/", now, false);
    assert_eq!(cookies.len(), 1);
    assert_eq!(cookies[0].get_value(), "v2");
    assert_eq!(cookies[0].get_creation_time(), 999);

    let expire_good_cookie = || create_cookie("k", "v3", 0, "localhost", true, "/", false);
    assert!(!storage.store(expire_good_cookie(), now));
    assert_eq!(storage.size(), 1);
    assert!(storage.contains(&another_cookie()));

    let from_numeric_host = || create_session_cookie("k", "v", "192.168.1.1", true, "/", false);
    assert!(storage.store(from_numeric_host(), now));
    assert_eq!(storage.size(), 2);
    assert!(storage.contains(&from_numeric_host()));
}

#[test]
fn test_parse_and_store() {
    let mut storage = CookieStorage::new();
    let now = 1000;
    let localhost_cookie_str = "k=v; expires=Fri, 01 Jan 2038 00:00:00 GMT; path=/; domain=localhost;";
    assert!(storage.parse_and_store(
        localhost_cookie_str,
        "localhost",
        "/downloads",
        now
    ));
    assert!(!storage.parse_and_store(
        localhost_cookie_str,
        "mirror",
        "/downloads",
        now
    ));
    assert!(!storage.parse_and_store(
        localhost_cookie_str,
        "127.0.0.1",
        "/downloads",
        now
    ));

    let numeric_host_cookie_str =
        "k=v; expires=Fri, 01 Jan 2038 00:00:00 GMT; path=/; domain=192.168.1.1;";
    assert!(storage.parse_and_store(
        numeric_host_cookie_str,
        "192.168.1.1",
        "/",
        now
    ));

    assert!(storage.parse_and_store("k=v", "aria2.sf.net", "/downloads", now));
}

#[test]
fn test_criteria_find() {
    let mut storage = CookieStorage::new();
    let now = 1000;
    assert!(storage.store(
        create_session_cookie("alpha", "ALPHA", "aria2.org", false, "/", false),
        now
    ));
    assert!(storage.store(
        create_cookie("bravo", "BRAVO", 1060, "aria2.org", false, "/foo", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("charlie", "CHARLIE", "aria2.org", false, "/", true),
        now
    ));
    assert!(storage.store(
        create_session_cookie("delta", "DELTA", "aria2.org", false, "/foo/bar", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("echo", "ECHO", "www.dl.aria2.org", false, "/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("foxtrot", "FOXTROT", "sf.net", false, "/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("golf", "GOLF", "192.168.1.1", true, "/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("hotel", "HOTEL1", "samename.x", false, "/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("hotel", "HOTEL2", "samename.x", false, "/hotel", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("hotel", "HOTEL3", "samename.x", false, "/bar/wine", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("hotel", "HOTEL4", "samename.x", false, "/bar/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("india", "INDIA1", "default.domain", true, "/foo", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("india", "INDIA2", "default.domain", false, "/", false),
        now
    ));
    assert!(storage.store(
        create_session_cookie("juliet", "JULIET1", "localhost", true, "/foo", false),
        now
    ));

    let aria2_slash = storage.criteria_find("www.dl.aria2.org", "/", 0, false);
    assert_eq!(aria2_slash.len(), 2);
    assert_eq!(aria2_slash[0].get_name(), "alpha");
    assert_eq!(aria2_slash[1].get_name(), "echo");

    let aria2_slash_foo = storage.criteria_find("www.dl.aria2.org", "/foo", 0, false);
    assert_eq!(aria2_slash_foo.len(), 3);
    assert_eq!(aria2_slash_foo[0].get_name(), "bravo");
    assert_eq!(aria2_slash_foo[1].get_name(), "alpha");
    assert_eq!(aria2_slash_foo[2].get_name(), "echo");

    let aria2_expires = storage.criteria_find("www.dl.aria2.org", "/foo", 1120, false);
    assert_eq!(aria2_expires.len(), 2);
    assert_eq!(aria2_expires[0].get_name(), "alpha");
    assert_eq!(aria2_expires[1].get_name(), "echo");

    let dl_aria2 = storage.criteria_find("dl.aria2.org", "/", 0, false);
    assert_eq!(dl_aria2.len(), 1);
    assert_eq!(dl_aria2[0].get_name(), "alpha");

    assert!(storage
        .criteria_find("myaria2.org", "/", 0, false)
        .is_empty());

    let numeric_host_cookies = storage.criteria_find("192.168.1.1", "/", 0, false);
    assert_eq!(numeric_host_cookies.len(), 1);
    assert_eq!(numeric_host_cookies[0].get_name(), "golf");

    let same_name_cookies = storage.criteria_find("samename.x", "/bar/wine", 0, false);
    assert_eq!(same_name_cookies.len(), 3);
    assert_eq!(same_name_cookies[0].get_value(), "HOTEL3");
    assert_eq!(same_name_cookies[1].get_value(), "HOTEL4");
    assert_eq!(same_name_cookies[2].get_value(), "HOTEL1");

    let default_domain_cookies = storage.criteria_find("default.domain", "/foo", 0, false);
    assert_eq!(default_domain_cookies.len(), 2);
    assert_eq!(default_domain_cookies[0].get_value(), "INDIA1");
    assert_eq!(default_domain_cookies[1].get_value(), "INDIA2");
    let default_domain_cookies = storage.criteria_find("sub.default.domain", "/foo", 0, false);
    assert_eq!(default_domain_cookies.len(), 1);
    assert_eq!(default_domain_cookies[0].get_value(), "INDIA2");

    let local_domain_cookies = storage.criteria_find("localhost", "/foo", 0, false);
    assert_eq!(local_domain_cookies.len(), 1);
    assert_eq!(local_domain_cookies[0].get_value(), "JULIET1");
}

#[test]
fn test_criteria_find_cookie_order() {
    let mut storage = CookieStorage::new();
    let mut a = create_session_cookie("a", "0", "host", true, "/", false);
    a.set_creation_time(1000);
    let mut b = create_session_cookie("b", "0", "host", true, "/foo", false);
    b.set_creation_time(5000);
    let mut c = create_session_cookie("c", "0", "host", true, "/foo", false);
    c.set_creation_time(4000);
    let mut d = create_session_cookie("d", "0", "host", true, "/foo/bar", false);
    d.set_creation_time(6000);

    assert!(storage.store(a, 0));
    assert!(storage.store(b, 0));
    assert!(storage.store(c, 0));
    assert!(storage.store(d, 0));

    let cookies = storage.criteria_find("host", "/foo/bar", 0, false);
    assert_eq!(cookies.len(), 4);
    assert_eq!(cookies[0].get_name(), "d");
    assert_eq!(cookies[1].get_name(), "c");
    assert_eq!(cookies[2].get_name(), "b");
    assert_eq!(cookies[3].get_name(), "a");
}

#[test]
fn test_load() {
    let mut storage = CookieStorage::new();
    assert!(storage.load(
        test_dir("nscookietest.txt").to_str().unwrap(),
        1001
    ));
    assert_eq!(storage.size(), 4);

    let cookies = storage.dump_cookie();
    assert_eq!(cookies.len(), 4);
    assert_eq!(cookies[0].get_name(), "passwd");
    assert_eq!(cookies[0].get_value(), "secret");
    assert_eq!(cookies[0].get_expiry_time(), i64::MAX);
    assert!(!cookies[0].get_persistent());
    assert_eq!(cookies[0].get_path(), "/cgi-bin");
    assert_eq!(cookies[0].get_domain(), "192.168.0.1");
    assert!(cookies[0].get_host_only());
    assert!(!cookies[0].get_secure());

    assert_eq!(cookies[1].get_name(), "novalue");
    assert_eq!(cookies[1].get_value(), "");
    assert_eq!(cookies[1].get_expiry_time(), 2147483647);
    assert!(cookies[1].get_persistent());
    assert_eq!(cookies[1].get_path(), "/");
    assert_eq!(cookies[1].get_domain(), "example.org");
    assert!(!cookies[1].get_host_only());
    assert!(!cookies[1].get_secure());

    assert_eq!(cookies[2].get_name(), "JSESSIONID");
    assert_eq!(cookies[2].get_value(), "123456789");
    assert_eq!(cookies[2].get_expiry_time(), 2147483647);
    assert_eq!(cookies[2].get_path(), "/");
    assert_eq!(cookies[2].get_domain(), "localhost");
    assert!(cookies[2].get_host_only());
    assert!(cookies[2].get_secure());

    assert_eq!(cookies[3].get_name(), "TAX");
    assert_eq!(cookies[3].get_value(), "1000");
    assert_eq!(cookies[3].get_expiry_time(), 1463304912);
    assert!(cookies[3].get_persistent());
    assert_eq!(cookies[3].get_path(), "/");
    assert_eq!(cookies[3].get_domain(), "something");
    assert!(!cookies[3].get_secure());
}

#[test]
fn test_load_sqlite3() {
    let mut storage = CookieStorage::new();
    // This build has no SQLite3 support, so the C++ !HAVE_SQLITE3 branch
    // applies: loading the database must fail cleanly.
    assert!(!storage.load(
        test_dir("cookies.sqlite").to_str().unwrap(),
        1000
    ));
}

#[test]
fn test_load_file_notfound() {
    let mut storage = CookieStorage::new();
    assert!(!storage.load(
        output_dir()
            .join("aria2_CookieStorageTest_testLoad_fileNotfound")
            .to_str()
            .unwrap(),
        0
    ));
}

#[test]
fn test_save_ns_format() {
    let filename = output_dir().join("aria2_CookieStorageTest_testSaveNsFormat");
    let _ = fs::remove_file(&filename);
    let _ = fs::remove_file(format!("{}__temp", filename.display()));
    let mut storage = CookieStorage::new();
    let now = 1000;
    assert!(storage.store(
        create_session_cookie("favorite", "classic", "domain.org", false, "/config", true),
        now
    ));
    assert!(storage.store(
        create_cookie("uid", "tujikawa", now, "domain.org", true, "/", false),
        now
    ));
    assert!(storage.save_ns_format(filename.to_str().unwrap()));

    let mut loaded = CookieStorage::new();
    assert!(loaded.load(filename.to_str().unwrap(), now));
    assert_eq!(loaded.size(), 2);
    let cookies = loaded.dump_cookie();
    assert_eq!(cookies.len(), 2);
    assert_eq!(cookies[0].get_name(), "favorite");
    assert_eq!(cookies[1].get_name(), "uid");
}

#[test]
fn test_save_ns_format_fail() {
    let filename = output_dir().join("aria2_CookieStorageTest_testSaveNsFormat_fail");
    let _ = fs::remove_file(&filename);
    let _ = fs::remove_dir(&filename);
    fs::create_dir_all(&filename).unwrap();
    assert!(filename.is_dir());
    let storage = CookieStorage::new();
    assert!(!storage.save_ns_format(filename.to_str().unwrap()));
}

#[test]
fn test_cookie_is_full() {
    let mut storage = CookieStorage::new();
    for i in 0..=MAX_COOKIE_PER_DOMAIN {
        assert!(storage.store(
            create_session_cookie(
                &format!("k{}", i),
                "v",
                "aria2.org",
                false,
                "/",
                false
            ),
            0
        ));
    }
    assert_eq!(storage.size(), MAX_COOKIE_PER_DOMAIN);
}

#[test]
fn test_domain_is_full() {
    let mut storage = CookieStorage::new();
    for i in 0..2001 {
        assert!(storage.store(
            create_session_cookie("k", "v", &format!("domain{}", i), true, "/", false),
            0
        ));
    }
    assert_eq!(storage.size(), 1801);
}

#[test]
fn test_eviction() {
    let mut storage = CookieStorage::new();
    assert!(storage.store(
        create_session_cookie("a", "alpha", "aria2.sf.net", false, "/", false),
        0
    ));
    assert_eq!(storage.get_lru_tracker_size(), 1);
    assert!(storage.store(
        create_session_cookie("b", "bravo", "d.aria2.sf.net", false, "/", false),
        1
    ));
    assert_eq!(storage.get_lru_tracker_size(), 2);
    assert!(storage.store(
        create_session_cookie("c", "charlie", "a2.github.com", false, "/", false),
        2
    ));
    assert_eq!(storage.get_lru_tracker_size(), 3);
    assert!(storage.store(
        create_session_cookie("d", "delta", "aria2.sf.net", false, "/", false),
        0
    ));
    assert_eq!(storage.get_lru_tracker_size(), 3);

    storage.evict_node(1);
    assert_eq!(storage.get_lru_tracker_size(), 2);
    assert!(!storage.contains(&create_session_cookie(
        "a", "alpha", "aria2.sf.net", false, "/", false
    )));
    assert!(storage.contains(&create_session_cookie(
        "b", "bravo", "d.aria2.sf.net", false, "/", false
    )));
    assert!(storage.contains(&create_session_cookie(
        "c", "charlie", "a2.github.com", false, "/", false
    )));
    assert!(!storage.contains(&create_session_cookie(
        "d", "delta", "aria2.sf.net", false, "/", false
    )));

    storage.evict_node(1);
    assert_eq!(storage.get_lru_tracker_size(), 1);
    assert!(!storage.contains(&create_session_cookie(
        "b", "bravo", "d.aria2.sf.net", false, "/", false
    )));
    assert!(storage.contains(&create_session_cookie(
        "c", "charlie", "a2.github.com", false, "/", false
    )));

    storage.evict_node(1);
    assert_eq!(storage.get_lru_tracker_size(), 0);
    assert!(!storage.contains(&create_session_cookie(
        "c", "charlie", "a2.github.com", false, "/", false
    )));
    assert_eq!(storage.size(), 0);
    assert!(!storage.get_root_node().has_next());
}
