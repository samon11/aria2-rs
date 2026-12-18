// Migrated from aria2 HttpRequestTest.cc
//
// All inputs are in-memory; no real sockets or files are used. The C++ tests
// share a single `Request` object between `HttpRequest` and the test body;
// the Rust port holds the request by value, so the local request is re-set
// on the `HttpRequest` after every mutation.

use aria2_rs::auth_config_factory::AuthConfigFactory;
use aria2_rs::cookie::Cookie;
use aria2_rs::cookie_storage::CookieStorage;
use aria2_rs::http::header::Range;
use aria2_rs::http::request::{DownloadRequest, FileEntryData, HttpRequest, SegmentData};
use aria2_rs::message_digest::MessageDigest;
use aria2_rs::option::Options;
use aria2_rs::option::{PREF_FTP_PASSWD, PREF_FTP_USER, PREF_HTTP_PASSWD, PREF_HTTP_USER};

const ONE_K: i64 = 1024;
const ONE_M: i64 = 1048576;
const ONE_G: i64 = 1073741824;

#[cfg(test)]
mod tests {
    use super::*;

    // CPPUNIT_TEST(testGetStartByte);
    #[test]
    fn test_get_start_byte() {
        let mut http_request = HttpRequest::new();

        assert_eq!(http_request.get_start_byte(), 0);

        // Piece(1, 1_k) -> PiecedSegment(1_k, p) has position 1 * 1_k.
        http_request.set_segment(SegmentData {
            position: ONE_K,
            length: ONE_K,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (10 * ONE_K) as u64,
        });

        assert_eq!(http_request.get_start_byte(), ONE_K);
    }

    // CPPUNIT_TEST(testGetEndByte);
    #[test]
    fn test_get_end_byte() {
        let index: i64 = 1;
        let length: i64 = ONE_M - ONE_K; // piece length of Piece(index, length)
        let segment_length: i64 = ONE_M;

        let mut http_request = HttpRequest::new();

        assert_eq!(http_request.get_end_byte(), 0);

        http_request.set_segment(SegmentData {
            position: index * length,
            length: segment_length,
            written_length: 0,
        });

        assert_eq!(http_request.get_end_byte(), 0);

        let mut request = DownloadRequest::new();
        request.set_supports_persistent_connection(true);
        request.set_pipelining_hint(true);

        http_request.set_request(request.clone());
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (segment_length * 10) as u64,
        });

        assert_eq!(
            http_request.get_end_byte(),
            segment_length * index + length - 1
        );

        // The end byte of FileEntry are placed inside segment
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (segment_length + 100) as u64,
        });

        assert_eq!(http_request.get_end_byte(), segment_length * index + 100 - 1);

        request.set_pipelining_hint(false);
        http_request.set_request(request.clone());

        assert_eq!(http_request.get_end_byte(), 0);
    }

    // CPPUNIT_TEST(testCreateRequest);
    #[test]
    fn test_create_request() {
        let mut option = Options::new();
        let mut factory = AuthConfigFactory::new();

        let mut request = DownloadRequest::new();
        request.set_supports_persistent_connection(true);
        assert!(request.set_uri("http://localhost:8080/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request.clone());
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_K,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (10 * ONE_M) as u64,
        });
        http_request.set_no_want_digest(true);

        // remove "Connection: close" and add end byte range
        request.set_pipelining_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Range: bytes=0-1023\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_pipelining_hint(false);
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // Piece(1, 1_m) -> position 1 * 1_m
        http_request.set_segment(SegmentData {
            position: ONE_M,
            length: ONE_M,
            written_length: 0,
        });

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Range: bytes=1048576-\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_pipelining_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Range: bytes=1048576-2097151\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // redirection set persistent connection flag to true
        assert!(request
            .redirect_uri("http://localhost:8080/archives/download/aria2-1.0.0.tar.bz2"));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/download/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Range: bytes=1048576-2097151\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_supports_persistent_connection(true);
        request.set_pipelining_hint(false);

        // this only removes "Connection: close".
        request.set_keep_alive_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/download/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Range: bytes=1048576-\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_keep_alive_hint(false);

        assert!(request.reset_uri());
        http_request.set_request(request.clone());

        // Piece(0, 1_m) -> position 0
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });

        // enable http auth
        option.put(PREF_HTTP_USER, "aria2user");
        option.put(PREF_HTTP_PASSWD, "aria2passwd");

        assert!(factory.activate_basic_cred("localhost", 8080, "/", &option));
        http_request.set_auth_config_factory(factory);
        http_request.set_option(option.clone());

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // enable http proxy auth
        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request
            .set_uri("http://aria2proxyuser:aria2proxypasswd@localhost:9000"));
        http_request.set_proxy_request(proxy_request.clone());

        let expected_text = concat!("GET http://localhost:8080/archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Proxy-Authorization: Basic YXJpYTJwcm94eXVzZXI6YXJpYTJwcm94eXBhc3N3ZA==\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_pipelining_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("GET http://localhost:8080/archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Range: bytes=0-1048575\r\n",
            "Connection: Keep-Alive\r\n",
            "Proxy-Authorization: Basic YXJpYTJwcm94eXVzZXI6YXJpYTJwcm94eXBhc3N3ZA==\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        request.set_pipelining_hint(false);
        http_request.set_request(request.clone());

        // turn off proxy auth
        assert!(proxy_request.set_uri("http://localhost:9000"));
        http_request.set_proxy_request(proxy_request.clone());

        let expected_text = concat!("GET http://localhost:8080/archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_ftp);
    #[test]
    fn test_create_request_ftp() {
        let mut option = Options::new();
        option.put(PREF_FTP_USER, "aria2user");
        option.put(PREF_FTP_PASSWD, "aria2passwd");

        let mut request = DownloadRequest::new();
        assert!(request.set_uri("ftp://localhost:8080/archives/aria2-1.0.0.tar.bz2"));

        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request.set_uri("http://localhost:9000"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (10 * ONE_M) as u64,
        });
        let factory = AuthConfigFactory::new();
        http_request.set_auth_config_factory(factory);
        http_request.set_option(option);
        http_request.set_proxy_request(proxy_request);
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET ftp://aria2user@localhost:8080/archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // test proxy authorization
        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request
            .set_uri("http://aria2proxyuser:aria2proxypasswd@localhost:9000"));
        http_request.set_proxy_request(proxy_request);

        let expected_text = concat!("GET ftp://aria2user@localhost:8080/archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Proxy-Authorization: Basic YXJpYTJwcm94eXVzZXI6YXJpYTJwcm94eXBhc3N3ZA==\r\n",
            "Authorization: Basic YXJpYTJ1c2VyOmFyaWEycGFzc3dk\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_with_cookie);
    #[test]
    fn test_create_request_with_cookie() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request.clone());
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (10 * ONE_M) as u64,
        });

        let mut st = CookieStorage::new();
        assert!(st.store(
            Cookie::new("name1", "value1", 0, false, "localhost", true, "/archives", false, false, 0),
            0
        ));
        assert!(st.store(
            Cookie::new(
                "name2",
                "value2",
                0,
                false,
                "localhost",
                true,
                "/archives/download",
                false,
                false,
                0
            ),
            0
        ));
        assert!(st.store(
            Cookie::new(
                "name3",
                "value3",
                0,
                false,
                "aria2.org",
                false,
                "/archives/download",
                false,
                false,
                0
            ),
            0
        ));
        assert!(st.store(
            Cookie::new(
                "name4",
                "value4",
                0,
                false,
                "aria2.org",
                false,
                "/archives/",
                true,
                false,
                0
            ),
            0
        ));
        assert!(st.store(
            Cookie::new("name5", "value5", 0, false, "example.org", false, "/", false, false, 0),
            0
        ));

        http_request.set_cookie_storage(st);
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name1=value1;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        assert!(request.set_uri("http://localhost/archives/download/aria2-1.0.0.tar.bz2"));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/download/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name2=value2;name1=value1;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        assert!(request
            .set_uri("http://www.aria2.org/archives/download/aria2-1.0.0.tar.bz2"));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/download/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: www.aria2.org\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name3=value3;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        assert!(request.set_uri(
            "https://www.aria2.org/archives/download/aria2-1.0.0.tar.bz2"
        ));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/download/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: www.aria2.org\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name3=value3;name4=value4;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // The path of cookie4 ends with '/'
        assert!(request.set_uri("https://www.aria2.org/archives/aria2-1.0.0.tar.bz2"));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: www.aria2.org\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name4=value4;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        assert!(request.set_uri("http://example.org/aria2-1.0.0.tar.bz2"));
        http_request.set_request(request.clone());

        let expected_text = concat!("GET /aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: example.org\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Cookie: name5=value5;\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_query);
    #[test]
    fn test_create_request_query() {
        let mut request = DownloadRequest::new();
        assert!(request
            .set_uri("http://localhost/wiki?id=9ad5109a-b8a5-4edf-9373-56a1c34ae138"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET /wiki?id=9ad5109a-b8a5-4edf-9373-56a1c34ae138 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_head);
    #[test]
    fn test_create_request_head() {
        let mut request = DownloadRequest::new();
        request.set_method("HEAD");
        assert!(request.set_uri("http://localhost/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.set_request(request);

        let result = http_request.create_request();
        let mut lines = result.lines();
        let first = lines.next().unwrap();
        assert_eq!(first.trim(), "HEAD /aria2-1.0.0.tar.bz2 HTTP/1.1");
    }

    // CPPUNIT_TEST(testCreateRequest_endOffsetOverride);
    #[test]
    fn test_create_request_end_offset_override() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/myfile"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.set_no_want_digest(true);
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });
        http_request.set_end_offset_override(ONE_G);
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (10 * ONE_G) as u64,
        });

        // End byte is passed if it is not 0
        let expected_text = concat!("GET /myfile HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Range: bytes=0-1073741823\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        // updateWrittenLength(1)
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 1,
        });

        let expected_text = concat!("GET /myfile HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Range: bytes=1-1073741823\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_wantDigest);
    #[test]
    fn test_create_request_want_digest() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/"));

        let mut http_request = HttpRequest::new();
        http_request.set_request(request);

        let mut want_digest = String::new();
        if MessageDigest::supports("sha-512") {
            want_digest.push_str("SHA-512;q=1, ");
        }
        if MessageDigest::supports("sha-256") {
            want_digest.push_str("SHA-256;q=1, ");
        }
        if MessageDigest::supports("sha-1") {
            want_digest.push_str("SHA;q=0.1, ");
        }
        if !want_digest.is_empty() {
            want_digest.truncate(want_digest.len() - 2);
        }

        let expected_text = concat!("GET / HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "Want-Digest: ")
                .to_string()
                + want_digest.as_str()
                + "\r\n"
                + "\r\n";
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateProxyRequest);
    #[test]
    fn test_create_proxy_request() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2"));

        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request.set_uri("http://localhost:9000"));

        let mut http_request = HttpRequest::new();
        http_request.set_request(request.clone());
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });
        http_request.set_proxy_request(proxy_request.clone());

        request.set_supports_persistent_connection(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("CONNECT localhost:80 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Host: localhost:80\r\n",
            "\r\n");
        assert_eq!(http_request.create_proxy_request(), expected_text);

        // adds Keep-Alive header.
        request.set_keep_alive_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("CONNECT localhost:80 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Host: localhost:80\r\n",
            "\r\n");
        assert_eq!(http_request.create_proxy_request(), expected_text);

        request.set_keep_alive_hint(false);
        // pipelining also adds Keep-Alive header.
        request.set_pipelining_hint(true);
        http_request.set_request(request.clone());

        let expected_text = concat!("CONNECT localhost:80 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Host: localhost:80\r\n",
            "\r\n");
        assert_eq!(http_request.create_proxy_request(), expected_text);

        // test proxy authorization
        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request
            .set_uri("http://aria2proxyuser:aria2proxypasswd@localhost:9000"));
        http_request.set_proxy_request(proxy_request);

        let expected_text = concat!("CONNECT localhost:80 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Host: localhost:80\r\n",
            "Proxy-Authorization: Basic YXJpYTJwcm94eXVzZXI6YXJpYTJwcm94eXBhc3N3ZA==\r\n",
            "\r\n");
        assert_eq!(http_request.create_proxy_request(), expected_text);
    }

    // CPPUNIT_TEST(testIsRangeSatisfied);
    #[test]
    fn test_is_range_satisfied() {
        let mut request = DownloadRequest::new();
        request.set_supports_persistent_connection(true);
        assert!(request.set_uri("http://localhost:8080/archives/aria2-1.0.0.tar.bz2"));
        request.set_pipelining_hint(false); // default: false

        let mut http_request = HttpRequest::new();
        http_request.set_request(request.clone());
        http_request.set_segment(SegmentData {
            position: 0,
            length: ONE_M,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: 0,
        });

        let range = Range::default();
        assert!(http_request.is_range_satisfied(&range));

        // Piece(1, 1_m) -> position 1 * 1_m
        http_request.set_segment(SegmentData {
            position: ONE_M,
            length: ONE_M,
            written_length: 0,
        });

        assert!(!http_request.is_range_satisfied(&range));

        let entity_length: i64 = ONE_M * 10;

        let range = Range::new(ONE_M, 0, entity_length);
        assert!(http_request.is_range_satisfied(&range));

        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: (entity_length - 1) as u64,
        });
        assert!(!http_request.is_range_satisfied(&range));

        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: entity_length as u64,
        });
        assert!(http_request.is_range_satisfied(&range));

        request.set_pipelining_hint(true);
        http_request.set_request(request.clone());
        assert!(!http_request.is_range_satisfied(&range));

        let range = Range::new(ONE_M, ONE_M + ONE_M - 1, entity_length);
        assert!(http_request.is_range_satisfied(&range));

        let range = Range::new(ONE_M, ONE_M + ONE_M - 1, 0);
        assert!(!http_request.is_range_satisfied(&range));

        let range = Range::new(0, ONE_M + ONE_M - 1, entity_length);
        assert!(!http_request.is_range_satisfied(&range));
    }

    // CPPUNIT_TEST(testUserAgent);
    #[test]
    fn test_user_agent() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost:8080/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.set_user_agent("aria2 (Linux)");
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2 (Linux)\r\n",
            "Accept: */*\r\n",
            "Host: localhost:8080\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);

        let mut proxy_request = DownloadRequest::new();
        assert!(proxy_request.set_uri("http://localhost:9000"));
        http_request.set_proxy_request(proxy_request);

        let expected_text_for_proxy = concat!("CONNECT localhost:8080 HTTP/1.1\r\n",
            "User-Agent: aria2 (Linux)\r\n",
            "Host: localhost:8080\r\n",
            "\r\n");
        assert_eq!(http_request.create_proxy_request(), expected_text_for_proxy);
    }

    // CPPUNIT_TEST(testAddHeader);
    #[test]
    fn test_add_header() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.add_header("X-ARIA2: v0.13\nX-ARIA2-DISTRIBUTE: enabled\n");
        http_request.add_header("Accept: text/html");
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "X-ARIA2: v0.13\r\n",
            "X-ARIA2-DISTRIBUTE: enabled\r\n",
            "Accept: text/html\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testAcceptMetalink);
    #[test]
    fn test_accept_metalink() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);
        http_request.set_accept_metalink(true);
        http_request.set_no_want_digest(true);

        let expected_text = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*,application/metalink4+xml,application/metalink+xml\r\n",
            "Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "\r\n");
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testEnableAcceptEncoding);
    #[test]
    fn test_enable_accept_encoding() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2"));

        let mut http_request = HttpRequest::new();
        http_request.set_request(request);
        http_request.set_no_want_digest(true);

        // The Rust crate always has zlib support available.
        let accept_encodings = "deflate, gzip";

        let expected_text_head = concat!("GET /archives/aria2-1.0.0.tar.bz2 HTTP/1.1\r\n",
            "User-Agent: aria2\r\n",
            "Accept: */*\r\n");
        let expected_text_tail = concat!("Host: localhost\r\n",
            "Pragma: no-cache\r\n",
            "Cache-Control: no-cache\r\n",
            "Connection: close\r\n",
            "\r\n");

        let mut expected_text = expected_text_head.to_string();
        expected_text.push_str(expected_text_tail);
        assert_eq!(http_request.create_request(), expected_text);

        expected_text = expected_text_head.to_string();
        if !accept_encodings.is_empty() {
            expected_text.push_str("Accept-Encoding: ");
            expected_text.push_str(accept_encodings);
            expected_text.push_str("\r\n");
        }
        expected_text.push_str(expected_text_tail);

        http_request.enable_accept_gzip();
        assert_eq!(http_request.create_request(), expected_text);
    }

    // CPPUNIT_TEST(testCreateRequest_ipv6LiteralAddr);
    #[test]
    fn test_create_request_ipv6_literal_addr() {
        let mut request = DownloadRequest::new();
        assert!(request.set_uri("http://[::1]/path"));

        let mut http_request = HttpRequest::new();
        http_request.disable_content_encoding();
        http_request.set_request(request);

        assert!(http_request.create_request().contains("Host: [::1]"));

        let mut proxy = DownloadRequest::new();
        assert!(proxy.set_uri("http://proxy"));
        http_request.set_proxy_request(proxy);
        let proxy_request = http_request.create_proxy_request();
        assert!(proxy_request.contains("Host: [::1]:80"));
        assert!(proxy_request.contains("CONNECT [::1]:80 "));
    }

    // CPPUNIT_TEST(testConditionalRequest);
    #[test]
    fn test_conditional_request() {
        let mut http_request = HttpRequest::new();
        assert!(!http_request.conditional_request());
        http_request.set_if_modified_since_header("dummy");
        assert!(http_request.conditional_request());
        http_request.set_if_modified_since_header("");
        assert!(!http_request.conditional_request());
        http_request.add_header("If-None-Match: *");
        assert!(http_request.conditional_request());
        http_request.clear_header();
        http_request.add_header("If-Modified-Since: dummy");
        assert!(http_request.conditional_request());
    }
}