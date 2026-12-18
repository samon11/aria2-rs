// Migrated from aria2 UriTest.cc

#[cfg(test)]
mod tests {
    use aria2_rs::uri::{construct, join_path, join_uri, parse, UriStruct};

    #[test]
    fn test_set_uri1() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 80);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "");
        assert_eq!(us.query, "");
        assert_eq!(us.username, "");
        assert_eq!(us.password, "");
        assert!(!us.ipv6_literal_address);
    }

    #[test]
    fn test_set_uri2() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com:8080/index.html");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 8080);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "index.html");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri3() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/aria2/index.html");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 80);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/aria2/");
        assert_eq!(us.file, "index.html");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri4() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/aria2/aria3/index.html");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 80);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/aria2/aria3/");
        assert_eq!(us.file, "index.html");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri5() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/aria2/aria3/");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 80);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/aria2/aria3/");
        assert_eq!(us.file, "");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri6() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/aria2/aria3");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.port, 80);
        assert_eq!(us.host, "aria.rednoah.com");
        assert_eq!(us.dir, "/aria2/");
        assert_eq!(us.file, "aria3");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri7() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://");
        assert!(!v);
    }

    #[test]
    fn test_set_uri8() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http:/aria.rednoah.com");
        assert!(!v);
    }

    #[test]
    fn test_set_uri9() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "h");
        assert!(!v);
    }

    #[test]
    fn test_set_uri10() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "");
        assert!(!v);
    }

    #[test]
    fn test_set_uri11() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://host?query/");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "");
        assert_eq!(us.query, "?query/");
    }

    #[test]
    fn test_set_uri12() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://host?query");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "");
        assert_eq!(us.query, "?query");
    }

    #[test]
    fn test_set_uri13() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://host/?query");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "");
        assert_eq!(us.query, "?query");
    }

    #[test]
    fn test_set_uri14() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://host:8080/abc?query");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.port, 8080);
        assert_eq!(us.dir, "/");
        assert_eq!(us.file, "abc");
        assert_eq!(us.query, "?query");
    }

    #[test]
    fn test_set_uri15() {
        let mut us = UriStruct::new();
        // 2 slashes after host name and dir
        let v = parse(&mut us, "http://host//dir1/dir2//file");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.dir, "//dir1/dir2//");
        assert_eq!(us.file, "file");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri16() {
        let mut us = UriStruct::new();
        // 2 slashes before file
        let v = parse(&mut us, "http://host//file");
        assert!(v);
        assert_eq!(us.protocol, "http");
        assert_eq!(us.host, "host");
        assert_eq!(us.dir, "//");
        assert_eq!(us.file, "file");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_set_uri18() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://1/");
        assert!(v);
    }

    #[test]
    fn test_set_uri19() {
        let mut us = UriStruct::new();
        // No host
        let v = parse(&mut us, "http://user@");
        assert!(!v);
    }

    #[test]
    fn test_set_uri20() {
        let mut us = UriStruct::new();
        // Invalid port
        let v = parse(&mut us, "http://localhost:65536");
        assert!(!v);
        let v = parse(&mut us, "http://localhost:65535");
        assert!(v);
        let v = parse(&mut us, "http://localhost:-80");
        assert!(!v);
    }

    #[test]
    fn test_set_uri_username() {
        let mut us = UriStruct::new();
        assert!(parse(
            &mut us,
            "ftp://aria2@user@localhost/download/aria2-1.0.0.tar.bz2"
        ));
        assert_eq!(us.protocol, "ftp");
        assert_eq!(us.port, 21);
        assert_eq!(us.host, "localhost");
        assert_eq!(us.dir, "/download/");
        assert_eq!(us.file, "aria2-1.0.0.tar.bz2");
        assert_eq!(us.username, "aria2@user");
        assert_eq!(us.password, "");
    }

    #[test]
    fn test_set_uri_username_password() {
        let mut us = UriStruct::new();
        assert!(parse(
            &mut us,
            "ftp://aria2@user%40:aria2@pass%40@localhost/download/aria2-1.0.0.tar.bz2"
        ));
        assert_eq!(us.protocol, "ftp");
        assert_eq!(us.port, 21);
        assert_eq!(us.host, "pass%40@localhost");
        assert_eq!(us.dir, "/download/");
        assert_eq!(us.file, "aria2-1.0.0.tar.bz2");
        assert_eq!(us.username, "aria2@user@");
        assert_eq!(us.password, "aria2");

        // make sure that after new uri is set, username and password are updated.
        assert!(parse(&mut us, "ftp://localhost/download/aria2-1.0.0.tar.bz2"));
        assert_eq!(us.username, "");
        assert_eq!(us.password, "");
    }

    #[test]
    fn test_set_uri_zero_username() {
        let mut us = UriStruct::new();
        assert!(!parse(
            &mut us,
            "ftp://@localhost/download/aria2-1.0.0.tar.bz2"
        ));

        assert!(!parse(
            &mut us,
            "ftp://:@localhost/download/aria2-1.0.0.tar.bz2"
        ));

        assert!(!parse(
            &mut us,
            "ftp://:pass@localhost/download/aria2-1.0.0.tar.bz2"
        ));
    }

    #[test]
    fn test_set_uri_ipv6() {
        let mut us = UriStruct::new();
        assert!(!parse(&mut us, "http://[::1"));
        assert!(parse(&mut us, "http://[::1]"));
        assert_eq!(us.host, "::1");

        assert!(parse(&mut us, "http://[::1]:8000/dir/file"));
        assert_eq!(us.host, "::1");
        assert_eq!(us.port, 8000);
        assert_eq!(us.dir, "/dir/");
        assert_eq!(us.file, "file");
        assert!(us.ipv6_literal_address);
    }

    #[test]
    fn test_inner_link() {
        let mut us = UriStruct::new();
        let v = parse(&mut us, "http://aria.rednoah.com/index.html#download");
        assert!(v);
        assert_eq!(us.file, "index.html");
        assert_eq!(us.query, "");
    }

    #[test]
    fn test_construct() {
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host/dir/file?q=abc#foo"));
            assert_eq!(construct(&us), "http://host/dir/file?q=abc");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host/dir/file"));
            assert_eq!(construct(&us), "http://host/dir/file");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host/dir/"));
            assert_eq!(construct(&us), "http://host/dir/");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host/dir"));
            assert_eq!(construct(&us), "http://host/dir");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host/"));
            assert_eq!(construct(&us), "http://host/");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host"));
            assert_eq!(construct(&us), "http://host/");
        }
        {
            let mut us = UriStruct::new();
            us.protocol = "http".to_string();
            us.host = "host".to_string();
            us.file = "foo.xml".to_string();
            assert_eq!(construct(&us), "http://host/foo.xml");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host:80"));
            assert_eq!(construct(&us), "http://host/");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://host:8080"));
            assert_eq!(construct(&us), "http://host:8080/");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "http://[::1]:8000/dir/file"));
            assert_eq!(construct(&us), "http://[::1]:8000/dir/file");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "ftp://user%40@host/dir/file"));
            assert_eq!(construct(&us), "ftp://user%40@host/dir/file");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "ftp://user:@host/dir/file"));
            assert_eq!(construct(&us), "ftp://user:@host/dir/file");
        }
        {
            let mut us = UriStruct::new();
            assert!(parse(&mut us, "ftp://user:passwd%40@host/dir/file"));
            assert_eq!(construct(&us), "ftp://user:passwd%40@host/dir/file");
        }
    }

    #[test]
    fn test_swap() {
        let mut us1 = UriStruct::new();
        assert!(parse(&mut us1, "http://u1:p1@[::1]/dir1/file1?k1=v1"));
        let mut us2 = UriStruct::new();
        assert!(parse(&mut us2, "ftp://host2/dir2/file2?k2=v2"));
        us1.swap(&mut us2);
        assert_eq!(construct(&us1), "ftp://host2/dir2/file2?k2=v2");
        assert_eq!(construct(&us2), "http://u1:p1@[::1]/dir1/file1?k1=v1");
    }

    #[test]
    fn test_join_uri() {
        assert_eq!(
            join_uri("http://base/d/f", "http://host/dir/file"),
            "http://host/dir/file"
        );

        assert_eq!(
            join_uri("http://base/d/f", "/dir/file"),
            "http://base/dir/file"
        );

        assert_eq!(
            join_uri("http://base/d/f", "dir/file"),
            "http://base/d/dir/file"
        );

        assert_eq!(join_uri("http://base/d/f", ""), "http://base/d/");

        assert_eq!(
            join_uri("http://base/d/f", "dir/file?q=k"),
            "http://base/d/dir/file?q=k"
        );

        assert_eq!(join_uri("baduri", "dir/file"), "dir/file");

        assert_eq!(
            join_uri("http://base/a/b/c/x", "../d/file"),
            "http://base/a/b/d/file"
        );

        assert_eq!(
            join_uri("http://base/c/x", "../../a/b/file"),
            "http://base/a/b/file"
        );

        assert_eq!(join_uri("http://base/c/x", "../.."), "http://base/");

        assert_eq!(join_uri("http://base/c/x", ".."), "http://base/");

        assert_eq!(
            join_uri("http://base/b/c/x", "/a/x/../file"),
            "http://base/a/file"
        );

        assert_eq!(
            join_uri("http://base/f/?q=k", "/file"),
            "http://base/file"
        );

        assert_eq!(
            join_uri("http://base/", "/file?q=/"),
            "http://base/file?q=/"
        );

        assert_eq!(
            join_uri("http://base/", "/file?q=v#a?q=x"),
            "http://base/file?q=v"
        );

        assert_eq!(
            join_uri("http://base/", "/file#a?q=x"),
            "http://base/file"
        );
    }

    #[test]
    fn test_join_path() {
        assert_eq!(join_path("/a", "/b"), "/b");
        assert_eq!(join_path("/alpha", "bravo"), "/alpha/bravo");
        assert_eq!(join_path("/a", "/alpha/../bravo"), "/bravo");
        assert_eq!(join_path("/a", "/alpha/bravo/../charlie/"), "/alpha/charlie/");
        assert_eq!(join_path("/a", "/alpha////bravo//"), "/alpha/bravo/");
        assert_eq!(join_path("/a", "/alpha/././bravo/"), "/alpha/bravo/");
        assert_eq!(join_path("/a", "/alpha/bravo/./"), "/alpha/bravo/");
        assert_eq!(join_path("/a", "/alpha/bravo/."), "/alpha/bravo/");
        assert_eq!(join_path("/a", "/alpha/bravo/.."), "/alpha/");
        assert_eq!(join_path("/", "../alpha/"), "/alpha/");
        assert_eq!(join_path("/alpha", "../bravo/"), "/bravo/");
        assert_eq!(join_path("/alpha", "../../bravo/"), "/bravo/");
        // If neither paths do not start with '/', the resulting path also
        // does not start with '/'.
        assert_eq!(join_path("alpha", "bravo"), "alpha/bravo");
        assert_eq!(join_path("alpha", "../../bravo/"), "bravo/");
    }
}