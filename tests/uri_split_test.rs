// Migrated from aria2 UriSplitTest.cc

use aria2_rs::uri_split::{uri_split, UriField, UriSplitResult, USF_IPV6ADDR};

#[cfg(test)]
mod tests {
    use super::*;

    fn check_field_set(res: &UriSplitResult, expected: u16) {
        for i in 0..UriField::MAX {
            let mask = 1u16 << i;
            if expected & mask != 0 {
                assert!(
                    res.field_set & mask != 0,
                    "Field {} should be set",
                    i
                );
            } else {
                assert!(
                    res.field_set & mask == 0,
                    "Field {} should not be set",
                    i
                );
            }
        }
    }

    fn mkstr<'a>(res: &UriSplitResult, field: UriField, uri: &'a str) -> &'a str {
        res.field_str(field, uri)
    }

    #[test]
    fn test_uri_split() {
        // Basic scheme + host + path
        let uri = "http://aria2.sf.net/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Path as u16));
        assert_eq!(mkstr(&res, UriField::Scheme, uri), "http");
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2.sf.net");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/path/");

        // With user
        let uri = "http://user@aria2.sf.net/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Path as u16) |
                         (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2.sf.net");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/path/");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");

        // With user:pass
        let uri = "http://user:pass@aria2.sf.net/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Path as u16) |
                         (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16) | (1 << UriField::Passwd as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2.sf.net");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/path/");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user:pass");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");
        assert_eq!(mkstr(&res, UriField::Passwd, uri), "pass");

        // @ in username
        let uri = "http://user@foo.com:pass@aria2.sf.net/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Path as u16) |
                         (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16) | (1 << UriField::Passwd as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2.sf.net");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/path/");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user@foo.com:pass");
        assert_eq!(mkstr(&res, UriField::User, uri), "user@foo.com");
        assert_eq!(mkstr(&res, UriField::Passwd, uri), "pass");

        // Port
        let uri = "https://aria2.sf.net:443/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Port as u16) |
                         (1 << UriField::Path as u16));
        assert_eq!(mkstr(&res, UriField::Scheme, uri), "https");
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2.sf.net");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/path/");
        assert_eq!(res.port, 443);

        // Port with user:pass
        let uri = "https://user:pass@aria2.sf.net:443/path/";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Port as u16) |
                         (1 << UriField::Path as u16) | (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16) |
                         (1 << UriField::Passwd as u16));
        assert_eq!(res.port, 443);

        // Port with user only
        let uri = "https://user@aria2.sf.net:443/path/";
        let res = uri_split(uri).unwrap();
        assert_eq!(res.port, 443);

        // Host only (no path)
        let uri = "http://aria2";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");

        // Host with port
        let uri = "http://aria2:8080";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Port as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(res.port, 8080);

        // User with no path
        let uri = "http://user@aria2";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) |
                         (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");

        // User with empty password
        let uri = "http://user:@aria2";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) |
                         (1 << UriField::Userinfo as u16) | (1 << UriField::User as u16) | (1 << UriField::Passwd as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user:");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");
        assert_eq!(mkstr(&res, UriField::Passwd, uri), "");

        // Query and fragment
        let uri = "http://aria2/?foo#bar";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Path as u16) |
                         (1 << UriField::Query as u16) | (1 << UriField::Fragment as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/");
        assert_eq!(mkstr(&res, UriField::Query, uri), "foo");
        assert_eq!(mkstr(&res, UriField::Fragment, uri), "bar");

        // Query without path
        let uri = "http://aria2?foo";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Query as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(mkstr(&res, UriField::Query, uri), "foo");

        // Fragment without path
        let uri = "http://aria2#bar";
        let res = uri_split(uri).unwrap();
        check_field_set(&res, (1 << UriField::Scheme as u16) | (1 << UriField::Host as u16) | (1 << UriField::Fragment as u16));
        assert_eq!(mkstr(&res, UriField::Host, uri), "aria2");
        assert_eq!(mkstr(&res, UriField::Fragment, uri), "bar");

        // Port with query
        let uri = "https://aria2:443?foo";
        let res = uri_split(uri).unwrap();
        assert_eq!(res.port, 443);
        assert_eq!(mkstr(&res, UriField::Query, uri), "foo");

        // Port with fragment
        let uri = "https://aria2:443#bar";
        let res = uri_split(uri).unwrap();
        assert_eq!(res.port, 443);
        assert_eq!(mkstr(&res, UriField::Fragment, uri), "bar");

        // Port with user:pass and query
        let uri = "https://user:pass@aria2:443?foo";
        let res = uri_split(uri).unwrap();
        assert_eq!(res.port, 443);
        assert_eq!(mkstr(&res, UriField::User, uri), "user");
        assert_eq!(mkstr(&res, UriField::Passwd, uri), "pass");
        assert_eq!(mkstr(&res, UriField::Query, uri), "foo");

        // Empty query
        let uri = "http://aria2/?";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Query, uri), "");

        // Empty fragment
        let uri = "http://aria2/#";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Fragment, uri), "");

        // Empty query and fragment
        let uri = "http://aria2/?#";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Query, uri), "");
        assert_eq!(mkstr(&res, UriField::Fragment, uri), "");

        // IPv6
        let uri = "http://[::1]";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Host, uri), "::1");
        assert!(res.flags & USF_IPV6ADDR != 0);

        let uri = "https://[::1]:443";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Host, uri), "::1");
        assert_eq!(res.port, 443);
        assert!(res.flags & USF_IPV6ADDR != 0);

        // IPv6 with user
        let uri = "https://user@[::1]";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Host, uri), "::1");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");
        assert!(res.flags & USF_IPV6ADDR != 0);

        // IPv6 with user:pass
        let uri = "https://user:pass@[::1]";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Host, uri), "::1");
        assert_eq!(mkstr(&res, UriField::User, uri), "user");
        assert_eq!(mkstr(&res, UriField::Passwd, uri), "pass");
        assert!(res.flags & USF_IPV6ADDR != 0);

        // Basename
        let uri = "http://aria2/f";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Path, uri), "/f");
        assert_eq!(mkstr(&res, UriField::Basename, uri), "f");

        let uri = "http://[::1]/f";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Path, uri), "/f");
        assert_eq!(mkstr(&res, UriField::Basename, uri), "f");

        let uri = "http://[::1]:8080/f";
        let res = uri_split(uri).unwrap();
        assert_eq!(res.port, 8080);
        assert_eq!(mkstr(&res, UriField::Path, uri), "/f");
        assert_eq!(mkstr(&res, UriField::Basename, uri), "f");

        let uri = "https://user:pass@host/f";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Host, uri), "host");
        assert_eq!(mkstr(&res, UriField::Userinfo, uri), "user:pass");
        assert_eq!(mkstr(&res, UriField::Path, uri), "/f");
        assert_eq!(mkstr(&res, UriField::Basename, uri), "f");

        let uri = "http://aria2/index.html?foo";
        let res = uri_split(uri).unwrap();
        assert_eq!(mkstr(&res, UriField::Path, uri), "/index.html");
        assert_eq!(mkstr(&res, UriField::Basename, uri), "index.html");
        assert_eq!(mkstr(&res, UriField::Query, uri), "foo");
    }

    #[test]
    fn test_uri_split_fail() {
        assert!(uri_split("").is_err());
        assert!(uri_split("h").is_err());
        assert!(uri_split("http:").is_err());
        assert!(uri_split("http:a").is_err());
        assert!(uri_split("http:/").is_err());
        assert!(uri_split("http://").is_err());
        assert!(uri_split("http:/a").is_err());
        assert!(uri_split("http://:host").is_err());
        assert!(uri_split("http://@user@host").is_err());
        assert!(uri_split("http://user:").is_err());
        assert!(uri_split("http://user:pass").is_err());
        assert!(uri_split("http://user:65536").is_err());
        assert!(uri_split("http://user:pass?").is_err());
        assert!(uri_split("http://user:pass@host:65536").is_err());
        assert!(uri_split("http://user:pass@host:x").is_err());
        assert!(uri_split("http://user:pass@host:80x").is_err());
        assert!(uri_split("http://user@").is_err());
        assert!(uri_split("http://[]").is_err());
        assert!(uri_split("http://[::").is_err());
        assert!(uri_split("http://user[::1]").is_err());
        assert!(uri_split("http://user[::1]x").is_err());
        assert!(uri_split("http://user:pass[::1]").is_err());
    }
}