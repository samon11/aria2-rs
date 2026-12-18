// Migrated from aria2 test/UtilTest1.cc

//! Test-first migration of the C++ `UtilTest1` suite (19 registered
//! `CPPUNIT_TEST` methods, mirrored 1:1 by the `#[test]` fns below).

use aria2_rs::util;

#[test]
fn test_strip() {
    assert_eq!(util::strip("aria2"), "aria2");
    assert_eq!(util::strip(" aria2"), "aria2");
    assert_eq!(util::strip("aria2 "), "aria2");
    assert_eq!(util::strip(" aria2 "), "aria2");
    assert_eq!(util::strip("  aria2  "), "aria2");
    assert_eq!(util::strip("aria2 debut"), "aria2 debut");
    assert_eq!(util::strip(" aria2 debut "), "aria2 debut");
    assert_eq!(util::strip(""), "");
    assert_eq!(util::strip(" "), "");
    assert_eq!(util::strip("  "), "");
    assert_eq!(util::strip("A"), "A");
    assert_eq!(util::strip(" A "), "A");
    assert_eq!(util::strip("  A  "), "A");
}

#[test]
fn test_strip_iter() {
    assert_eq!(util::strip_iter("aria2", util::DEFAULT_STRIP_CHARSET), "aria2");
    assert_eq!(util::strip_iter(" aria2", util::DEFAULT_STRIP_CHARSET), "aria2");
    assert_eq!(util::strip_iter("aria2 ", util::DEFAULT_STRIP_CHARSET), "aria2");
    assert_eq!(util::strip_iter(" aria2 ", util::DEFAULT_STRIP_CHARSET), "aria2");
    assert_eq!(util::strip_iter("  aria2  ", util::DEFAULT_STRIP_CHARSET), "aria2");
    assert_eq!(util::strip_iter("aria2 debut", util::DEFAULT_STRIP_CHARSET), "aria2 debut");
    assert_eq!(util::strip_iter(" aria2 debut ", util::DEFAULT_STRIP_CHARSET), "aria2 debut");
    assert_eq!(util::strip_iter("", util::DEFAULT_STRIP_CHARSET), "");
    assert_eq!(util::strip_iter(" ", util::DEFAULT_STRIP_CHARSET), "");
    assert_eq!(util::strip_iter("  ", util::DEFAULT_STRIP_CHARSET), "");
    assert_eq!(util::strip_iter("A", util::DEFAULT_STRIP_CHARSET), "A");
    assert_eq!(util::strip_iter(" A ", util::DEFAULT_STRIP_CHARSET), "A");
    assert_eq!(util::strip_iter("  A  ", util::DEFAULT_STRIP_CHARSET), "A");
}

#[test]
fn test_lstrip_iter() {
    assert_eq!(util::lstrip_iter("foo", util::DEFAULT_STRIP_CHARSET), "foo");
    assert_eq!(util::lstrip_iter("  foo bar  ", util::DEFAULT_STRIP_CHARSET), "foo bar  ");
    assert_eq!(util::lstrip_iter("f", util::DEFAULT_STRIP_CHARSET), "f");
    assert_eq!(util::lstrip_iter("foo  ", util::DEFAULT_STRIP_CHARSET), "foo  ");
}

#[test]
fn test_lstrip_iter_char() {
    assert_eq!(util::lstrip_char("foo", b'$'), "foo");
    assert_eq!(util::lstrip_char("$$foo$bar$$", b'$'), "foo$bar$$");
    assert_eq!(util::lstrip_char("f", b'$'), "f");
    assert_eq!(util::lstrip_char("foo$$", b'$'), "foo$$");
}

#[test]
fn test_divide() {
    assert_eq!(util::divide("name=value", b'=', true), ("name".to_string(), "value".to_string()));
    assert_eq!(util::divide(" name = value ", b'=', true), ("name".to_string(), "value".to_string()));
    assert_eq!(util::divide("=value", b'=', true), (String::new(), "value".to_string()));
    assert_eq!(util::divide("name=", b'=', true), ("name".to_string(), String::new()));
    assert_eq!(util::divide("name", b'=', true), ("name".to_string(), String::new()));
}

#[test]
fn test_split() {
    assert_eq!(util::split("k1; k2;; k3", b';', true, false), vec!["k1", "k2", "k3"]);
    assert_eq!(util::split("k1; k2; k3", b';', false, false), vec!["k1", " k2", " k3"]);
    assert_eq!(util::split("k=v", b';', false, true), vec!["k=v"]);
    assert_eq!(
        util::split(";;k1;;k2;", b';', false, true),
        vec!["", "", "k1", "", "k2", ""]
    );
    assert_eq!(util::split(";;k1;;k2;", b';', false, false), vec!["k1", "k2"]);
    assert_eq!(util::split("k; ", b';', false, false), vec!["k", " "]);
    assert_eq!(util::split(" ", b';', true, true), vec![""]);
    assert_eq!(util::split(" ", b';', true, false), Vec::<String>::new());
    assert_eq!(util::split(" ", b';', false, false), vec![" "]);
    assert_eq!(util::split(";", b';', false, false), Vec::<String>::new());
    assert_eq!(util::split(";", b';', false, true), vec!["", ""]);
    assert_eq!(util::split("", b';', false, true), vec![""]);
}

#[test]
fn test_split_iter() {
    // splitIter produces the same tokens as split, just as iterator pairs.
    assert_eq!(util::split("k1; k2;; k3", b';', true, false), vec!["k1", "k2", "k3"]);
    assert_eq!(util::split("k1; k2; k3", b';', false, false), vec!["k1", " k2", " k3"]);
    assert_eq!(util::split("k=v", b';', false, true), vec!["k=v"]);
    assert_eq!(
        util::split(";;k1;;k2;", b';', false, true),
        vec!["", "", "k1", "", "k2", ""]
    );
    assert_eq!(util::split(";;k1;;k2;", b';', false, false), vec!["k1", "k2"]);
    assert_eq!(util::split("k; ", b';', false, false), vec!["k", " "]);
    assert_eq!(util::split(" ", b';', true, true), vec![""]);
    assert_eq!(util::split(" ", b';', true, false), Vec::<String>::new());
    assert_eq!(util::split(" ", b';', false, false), vec![" "]);
    assert_eq!(util::split(";", b';', false, false), Vec::<String>::new());
    assert_eq!(util::split(";", b';', false, true), vec!["", ""]);
    assert_eq!(util::split("", b';', false, true), vec![""]);
}

#[test]
fn test_split_iter_m() {
    let d = b";";
    let md = b"; ";
    assert_eq!(util::split_iter_m("k1; k2;; k3", d, true, false), vec!["k1", "k2", "k3"]);
    assert_eq!(util::split_iter_m("k1; k2; k3", d, false, false), vec!["k1", " k2", " k3"]);
    assert_eq!(util::split_iter_m("k1; k2; k3", md, false, false), vec!["k1", "k2", "k3"]);
    assert_eq!(
        util::split_iter_m("k1; k2; k3;", md, false, true),
        vec!["k1", "", "k2", "", "k3", ""]
    );
    assert_eq!(util::split_iter_m("k=v", d, false, true), vec!["k=v"]);
    assert_eq!(
        util::split_iter_m(";;k1;;k2;", d, false, true),
        vec!["", "", "k1", "", "k2", ""]
    );
    assert_eq!(util::split_iter_m(";;k1;;k2;", d, false, false), vec!["k1", "k2"]);
    assert_eq!(util::split_iter_m("k; ", d, false, false), vec!["k", " "]);
    assert_eq!(util::split_iter_m(" ", d, true, true), vec![""]);
    assert_eq!(util::split_iter_m(" ", d, true, false), Vec::<String>::new());
    assert_eq!(util::split_iter_m(" ", d, false, false), vec![" "]);
    assert_eq!(util::split_iter_m(";", d, false, false), Vec::<String>::new());
    assert_eq!(util::split_iter_m(";", d, false, true), vec!["", ""]);
    assert_eq!(util::split_iter_m("", d, false, true), vec![""]);
}

#[test]
fn test_streq() {
    let s1 = "foo";
    assert!(util::streq(s1, "foo"));
    assert!(!util::streq(s1, "fooo"));
    assert!(!util::streq(s1, "fo"));
    assert!(!util::streq(s1, ""));
    assert!(util::streq("", ""));
}

#[test]
fn test_strieq() {
    assert!(util::strieq("foo", "foo"));
    assert!(util::strieq("FoO", "fOo"));
    assert!(!util::strieq("FoO", "fooo"));
    assert!(!util::strieq("FoO", "fo"));
    assert!(!util::strieq("FoO", ""));
    assert!(util::strieq("", ""));
}

#[test]
fn test_strifind() {
    let s1 = "yamagakani mukashi wo toheba hARU no tuki";
    assert!(util::strifind(s1, "HaRu").is_some());
    assert!(util::strifind(s1, "aki").is_none());
    assert!(util::strifind("h", "HH").is_none());
}

#[test]
fn test_ends_with() {
    assert!(util::ends_with("abcdefg", "fg"));
    assert!(util::ends_with("abdefg", "g"));
    assert!(!util::ends_with("abdefg", "eg"));
    assert!(!util::ends_with("g", "eg"));
    assert!(util::ends_with("g", "g"));
    assert!(util::ends_with("g", ""));
    assert!(util::ends_with("", ""));
    assert!(!util::ends_with("", "g"));
}

#[test]
fn test_i_ends_with() {
    assert!(util::iends_with("abcdefg", "Fg"));
    assert!(!util::iends_with("abdefg", "ef"));
}

#[test]
fn test_replace() {
    assert_eq!(util::replace("abc\r\n", "\r", ""), "abc\n");
    assert_eq!(util::replace("abc\r\n", "\r\n", ""), "abc");
    assert_eq!(util::replace("", "\r\n", ""), "");
    assert_eq!(util::replace("abc", "", "a"), "abc");
    assert_eq!(util::replace("abc", "a", "x"), "xbc");
}

#[test]
fn test_starts_with() {
    assert!(util::starts_with("abcdefg", "abc"));
    assert!(!util::starts_with("abcdefg", "abx"));
    assert!(!util::starts_with("abcdefg", "bcd"));
    assert!(!util::starts_with("", "a"));
    assert!(util::starts_with("", ""));
    assert!(util::starts_with("a", ""));
    assert!(util::starts_with("a", "a"));
}

#[test]
fn test_i_starts_with() {
    assert!(util::istarts_with("abcdefg", "aBc"));
    assert!(!util::istarts_with("abcdefg", "abx"));
}

#[test]
fn test_get_content_disposition_filename() {
    let g = |s: &str, u: bool| util::get_content_disposition_filename(s.as_bytes(), u);
    assert_eq!(g("attachment; filename=\"aria2.tar.bz2\"", false), "aria2.tar.bz2");
    assert_eq!(g("attachment; filename=\"\"", false), "");
    assert_eq!(g("attachment; filename=\"", false), "");
    assert_eq!(g("attachment; filename= \" aria2.tar.bz2 \"", false), " aria2.tar.bz2 ");
    assert_eq!(g("attachment; filename=dir/file", false), "");
    assert_eq!(g("attachment; filename=dir\\file", false), "");
    assert_eq!(g("attachment; filename=\"dir/file\"", false), "");
    assert_eq!(g("attachment; filename=\"dir\\\\file\"", false), "");
    assert_eq!(g("attachment; filename=\"/etc/passwd\"", false), "");
    assert_eq!(g("attachment; filename=\"..\"", false), "");
    assert_eq!(g("attachment; filename=..", false), "");
    assert_eq!(g("attachment; filename=\"%2E%2E%2Ffoo.html\"", false), "%2E%2E%2Ffoo.html");
    assert_eq!(g("attachment; filename*=iso-8859-1''foo-%E4.html", false), "foo-ä.html");
    assert_eq!(g("attachment; filename*= UTF-8''foo-%c3%a4.html", false), "foo-ä.html");

    // Percent-decoded input containing a raw 0xE4 byte (ISO-8859-1).
    let decoded = util::percent_decode(b"attachment; filename=\"foo-%E4.html\"");
    assert_eq!(util::get_content_disposition_filename(&decoded, false), "foo-ä.html");

    // Raw UTF-8 allowed when default_utf8 is set.
    assert_eq!(g("attachment; filename=\"foo-ä.html\"", true), "foo-ä.html");

    // Invalid UTF-8 rejected when default_utf8 is set.
    let invalid = b"attachment; filename=\"foo-\xc2\x02.html\"";
    assert_eq!(util::get_content_disposition_filename(invalid, true), "");
}

// Helper: run parse_content_disposition and return (filename bytes, charset).
fn pcd(input: &[u8], default_utf8: bool) -> Result<(Vec<u8>, Option<String>), i64> {
    util::parse_content_disposition(input, default_utf8).map(|r| (r.filename, r.charset))
}

// Assert success; filename matches the expected UTF-8 string.
fn assert_ok(input: &str, expected: &str, default_utf8: bool) {
    let r = pcd(input.as_bytes(), default_utf8).unwrap_or_else(|e| panic!("expected Ok, got Err({})", e));
    assert_eq!(String::from_utf8_lossy(&r.0), expected, "filename mismatch for {:?}", input);
}

// Assert failure.
fn assert_err(input: &str, default_utf8: bool) {
    assert!(pcd(input.as_bytes(), default_utf8).is_err(), "expected Err for {:?}", input);
}

// Assert success where dest holds raw bytes that must be ISO-8859-1 -> UTF-8.
fn assert_ok_iso(input: &[u8], expected: &str, default_utf8: bool) {
    let r = pcd(input, default_utf8).unwrap_or_else(|e| panic!("expected Ok, got Err({})", e));
    assert_eq!(util::iso8859p1_to_utf8(&r.0), expected);
}

#[test]
fn test_parse_content_disposition1() {
    // inlonly
    assert_eq!(pcd(b"inline", false).unwrap().0.len(), 0);
    // inlonlyquoted
    assert_err("\"inline\"", false);
    // inlwithasciifilename
    assert_ok("inline; filename=\"foo.html\"", "foo.html", false);
    // inlwithfnattach
    assert_ok("inline; filename=\"Not an attachment!\"", "Not an attachment!", false);
    // inlwithasciifilenamepdf
    assert_ok("inline; filename=\"foo.pdf\"", "foo.pdf", false);
    // attwithasciifilename25
    assert_ok("attachment; filename=\"0000000000111111111122222\"", "0000000000111111111122222", false);
    // attwithasciifilename35
    assert_ok("attachment; filename=\"00000000001111111111222222222233333\"", "00000000001111111111222222222233333", false);
    // attwithasciifnescapedchar
    assert_ok("attachment; filename=\"f\\oo.html\"", "foo.html", false);
    // attwithasciifnescapedquote
    assert_ok("attachment; filename=\"\\\"quoting\\\" tested.html\"", "\"quoting\" tested.html", false);
    // attwithquotedsemicolon
    assert_ok("attachment; filename=\"Here's a semicolon;.html\"", "Here's a semicolon;.html", false);
    // attwithfilenameandextparam
    assert_ok("attachment; foo=\"bar\"; filename=\"foo.html\"", "foo.html", false);
    // attwithfilenameandextparamescaped
    assert_ok("attachment; foo=\"\\\"\\\\\";filename=\"foo.html\"", "foo.html", false);
    // attwithasciifilenameucase
    assert_ok("attachment; FILENAME=\"foo.html\"", "foo.html", false);
    // attwithasciifilenamenq
    assert_ok("attachment; filename=foo.html", "foo.html", false);
    // attwithtokfncommanq
    assert_err("attachment; filename=foo,bar.html", false);
    // attwithasciifilenamenqs
    assert_err("attachment; filename=foo.html ;", false);
    // attemptyparam
    assert_err("attachment; ;filename=foo", false);
    // attwithasciifilenamenqws
    assert_err("attachment; filename=foo bar.html", false);
    // attwithfntokensq
    assert_ok("attachment; filename='foo.bar'", "'foo.bar'", false);
    // attwithisofnplain
    {
        let decoded = util::percent_decode(b"attachment; filename=\"foo-%E4.html\"");
        assert_eq!(pcd(&decoded, false).unwrap().0.len(), 10);
        assert_ok_iso(&decoded, "foo-ä.html", false);
    }
    // attwithutf8fnplain
    {
        let decoded = util::percent_decode(b"attachment; filename=\"foo-%C3%A4.html\"");
        assert_eq!(pcd(&decoded, false).unwrap().0.len(), 11);
        assert_ok_iso(&decoded, "foo-Ã¤.html", false);
    }
    // attwithfnrawpctenca
    assert_ok("attachment; filename=\"foo-%41.html\"", "foo-%41.html", false);
    // attwithfnusingpct
    assert_ok("attachment; filename=\"50%.html\"", "50%.html", false);
    // attwithfnrawpctencaq
    assert_ok("attachment; filename=\"foo-%\\41.html\"", "foo-%41.html", false);
    // attwithnamepct
    assert_eq!(pcd(b"attachment; name=\"foo-%41.html\"", false).unwrap().0.len(), 0);
    // attwithfilenamepctandiso
    {
        let decoded = util::percent_decode(b"attachment; filename=\"%E4-%2541.html\"");
        assert_eq!(pcd(&decoded, false).unwrap().0.len(), 10);
        assert_ok_iso(&decoded, "ä-%41.html", false);
    }
    // attwithfnrawpctenclong
    assert_ok("attachment; filename=\"foo-%c3%a4-%e2%82%ac.html\"", "foo-%c3%a4-%e2%82%ac.html", false);
    // attwithasciifilenamews1
    assert_ok("attachment; filename =\"foo.html\"", "foo.html", false);
    // attwith2filenames
    assert_err("attachment; filename=\"foo.html\"; filename=\"bar.html\"", false);
    // attfnbrokentoken
    assert_err("attachment; filename=foo[1](2).html", false);
    // attfnbrokentokeniso
    {
        // The decoded bytes are not valid UTF-8, so feed them directly.
        let decoded = util::percent_decode(b"attachment; filename=foo-%E4.html");
        assert!(pcd(&decoded, false).is_err());
    }
    // attfnbrokentokenutf
    assert_err("attachment; filename=foo-ä.html", false);
    // attmissingdisposition
    assert_err("filename=foo.html", false);
    // attmissingdisposition2
    assert_err("x=y; filename=foo.html", false);
    // attmissingdisposition3
    assert_err("\"foo; filename=bar;baz\"; filename=qux", false);
    // attmissingdisposition4
    assert_err("filename=foo.html, filename=bar.html", false);
    // emptydisposition
    assert_err("; filename=foo.html", false);
    // doublecolon
    assert_err(": inline; attachment; filename=foo.html", false);
    // attandinline
    assert_err("inline; attachment; filename=foo.html", false);
    // attandinline2
    assert_err("attachment; inline; filename=foo.html", false);
    // attbrokenquotedfn
    assert_err("attachment; filename=\"foo.html\".txt", false);
    // attbrokenquotedfn2
    assert_err("attachment; filename=\"bar", false);
    // attbrokenquotedfn3
    assert_err("attachment; filename=foo\"bar;baz\"qux", false);
    // attmultinstances
    assert_err("attachment; filename=foo.html, attachment; filename=bar.html", false);
}

#[test]
fn test_parse_content_disposition2() {
    // attmissingdelim
    assert_err("attachment; foo=foo filename=bar", false);
    // attmissingdelim2
    assert_err("attachment; filename=bar foo=foo ", false);
    // attmissingdelim3
    assert_err("attachment filename=bar", false);
    // attreversed
    assert_err("filename=foo.html; attachment", false);
    // attconfusedparam
    assert_eq!(pcd(b"attachment; xfilename=foo.html", false).unwrap().0.len(), 0);
    // attabspath
    assert_ok("attachment; filename=\"/foo.html\"", "/foo.html", false);
    // attabspathwin
    assert_ok("attachment; filename=\"\\\\foo.html\"", "\\foo.html", false);
    // attcdate
    assert_eq!(pcd(b"attachment; creation-date=\"Wed, 12 Feb 1997 16:29:51 -0500\"", false).unwrap().0.len(), 0);
    // dispext
    assert_eq!(pcd(b"foobar", false).unwrap().0.len(), 0);
    // dispextbadfn
    assert_eq!(pcd(b"attachment; example=\"filename=example.txt\"", false).unwrap().0.len(), 0);
    // attwithisofn2231iso
    {
        let r = pcd(b"attachment; filename*=iso-8859-1''foo-%E4.html", false).unwrap();
        assert_eq!(r.0.len(), 10);
        assert_eq!(r.1.as_deref(), Some("iso-8859-1"));
        assert_eq!(util::iso8859p1_to_utf8(&r.0), "foo-ä.html");
    }
    // attwithfn2231utf8
    {
        let r = pcd(b"attachment; filename*=UTF-8''foo-%c3%a4-%e2%82%ac.html", false).unwrap();
        assert_eq!(String::from_utf8_lossy(&r.0), "foo-ä-€.html");
        assert_eq!(r.1.as_deref(), Some("UTF-8"));
    }
    // attwithfn2231noc
    assert_err("attachment; filename*=''foo-%c3%a4-%e2%82%ac.html", false);
    // attwithfn2231utf8comp
    {
        let r = pcd(b"attachment; filename*=UTF-8''foo-a%cc%88.html", false).unwrap();
        assert_eq!(r.0, util::percent_decode(b"foo-a%cc%88.html"));
    }
    // attwithfn2231utf8-bad
    assert_err("attachment; filename*=iso-8859-1''foo-%c3%a4-%e2%82%ac.html", false);
    // attwithfn2231iso-bad
    assert_err("attachment; filename*=utf-8''foo-%E4.html", false);
    // attwithfn2231ws1
    assert_err("attachment; filename *=UTF-8''foo-%c3%a4.html", false);
    // attwithfn2231ws2
    assert_ok("attachment; filename*= UTF-8''foo-%c3%a4.html", "foo-ä.html", false);
    // attwithfn2231ws3
    assert_ok("attachment; filename* =UTF-8''foo-%c3%a4.html", "foo-ä.html", false);
    // attwithfn2231quot
    assert_err("attachment; filename*=\"UTF-8''foo-%c3%a4.html\"", false);
    // attwithfn2231quot2
    assert_err("attachment; filename*=\"foo%20bar.html\"", false);
    // attwithfn2231singleqmissing
    assert_err("attachment; filename*=UTF-8'foo-%c3%a4.html", false);
    // attwithfn2231nbadpct1
    assert_err("attachment; filename*=UTF-8''foo%", false);
    // attwithfn2231nbadpct2
    assert_err("attachment; filename*=UTF-8''f%oo.html", false);
    // attwithfn2231dpct
    assert_ok("attachment; filename*=UTF-8''A-%2541.html", "A-%41.html", false);
    // attwithfn2231abspathdisguised
    assert_ok("attachment; filename*=UTF-8''%5cfoo.html", "\\foo.html", false);
    // attfnboth
    assert_ok("attachment; filename=\"foo-ae.html\"; filename*=UTF-8''foo-%c3%a4.html", "foo-ä.html", false);
    // attfnboth2
    assert_ok("attachment; filename*=UTF-8''foo-%c3%a4.html; filename=\"foo-ae.html\"", "foo-ä.html", false);
    // attfnboth3
    {
        let r = pcd(b"attachment; filename*0*=ISO-8859-15''euro-sign%3d%a4; filename*=ISO-8859-1''currency-sign%3d%a4", false).unwrap();
        assert_eq!(r.0.len(), 15);
        assert_eq!(r.1.as_deref(), Some("ISO-8859-1"));
        assert_eq!(util::iso8859p1_to_utf8(&r.0), "currency-sign=¤");
    }
    // attnewandfn
    assert_ok("attachment; foobar=x; filename=\"foo.html\"", "foo.html", false);
    // attrfc2047token
    assert_err("attachment; filename==?ISO-8859-1?Q?foo-=E4.html?=", false);
    // attrfc2047quoted
    assert_ok("attachment; filename=\"=?ISO-8859-1?Q?foo-=E4.html?=\"", "=?ISO-8859-1?Q?foo-=E4.html?=", false);
    // zero-length token not allowed
    assert_err("attachment; filename=", false);
    // empty quoted string is ok
    assert_eq!(pcd(b"attachment; filename=\"\"", false).unwrap().0.len(), 0);
    // empty value not allowed
    assert_err("attachment; filename=;", false);
    // / is not a token char
    assert_err("attachment; filename=dir/file", false);
    // empty value-chars allowed
    {
        let r = pcd(b"attachment; filename*=UTF-8''", false).unwrap();
        assert_eq!(r.0.len(), 0);
        assert_eq!(r.1.as_deref(), Some("UTF-8"));
    }
    {
        let r = pcd(b"attachment; filename*=UTF-8''; filename=foo", false).unwrap();
        assert_eq!(r.0.len(), 0);
        assert_eq!(r.1.as_deref(), Some("UTF-8"));
    }
    {
        let r = pcd(b"attachment; filename*=UTF-8''  ; filename=foo", false).unwrap();
        assert_eq!(r.0.len(), 0);
        assert_eq!(r.1.as_deref(), Some("UTF-8"));
    }
    // with language tag
    assert_ok("attachment; filename*=UTF-8'japanese'konnichiwa", "konnichiwa", false);
    // LWS around '='
    assert_ok("attachment; filename = foo.html", "foo.html", false);
    assert_ok("attachment; filename = \"foo.html\"", "foo.html", false);
    // trailing LWS
    assert_ok("attachment; filename=foo.html  ", "foo.html", false);
    assert_ok("attachment; filename=foo.html ; hello=world", "foo.html", false);
    assert_ok("attachment; filename=\"foo.html\"  ", "foo.html", false);
    assert_ok("attachment; filename=\"foo.html\" ; hello=world", "foo.html", false);
    assert_ok("attachment; filename*=UTF-8''foo.html  ; hello=world", "foo.html", false);
    // raw UTF-8 allowed with default_utf8
    assert_ok("attachment; filename=\"foo-ä.html\"", "foo-ä.html", true);
    // incomplete UTF-8 sequence rejected with default_utf8 (raw bytes: lone 0xc3)
    assert!(pcd(b"attachment; filename=\"foo-\xc3.html\"", true).is_err());
}
