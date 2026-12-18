// Migrated from aria2 HttpResponseTest.cc
//
// All inputs are in-memory; no real sockets or files are used. The C++
// exceptions (DlAbortEx / DlRetryEx) map to Err(...) results.

use aria2_rs::cookie_storage::CookieStorage;
use aria2_rs::http::header::{HdKey, HttpHeader};
use aria2_rs::http::request::{DownloadRequest, FileEntryData, HttpRequest, SegmentData};
use aria2_rs::http::response::{Checksum, HttpResponse, MetalinkHttpEntry};
use aria2_rs::option::Options;

#[cfg(test)]
mod tests {
    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02x}", b)).collect()
    }

    /// Builds an HttpResponse with the given status code pre-set.
    fn response_with_status(status_code: i32) -> HttpResponse {
        let mut header = HttpHeader::new();
        header.set_status_code(status_code);
        let mut resp = HttpResponse::new();
        resp.set_http_header(header);
        resp
    }

    // CPPUNIT_TEST(testGetContentLength_null);
    #[test]
    fn test_get_content_length_null() {
        let resp = HttpResponse::new();
        assert_eq!(resp.get_content_length(), 0);
    }

    // CPPUNIT_TEST(testGetContentLength_contentLength);
    #[test]
    fn test_get_content_length_content_length() {
        let mut header = HttpHeader::new();
        header.put(HdKey::ContentLength as i32, "4294967296");
        let mut resp = HttpResponse::new();
        resp.set_http_header(header);
        assert_eq!(resp.get_content_length(), 4294967296);
    }

    // CPPUNIT_TEST(testGetEntityLength);
    #[test]
    fn test_get_entity_length() {
        let mut header = HttpHeader::new();
        header.put(HdKey::ContentLength as i32, "4294967296");
        let mut resp = HttpResponse::new();
        resp.set_http_header(header);
        assert_eq!(resp.get_entity_length(), 4294967296);

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentRange as i32, "bytes 1-4294967296/4294967297");
        assert_eq!(resp.get_entity_length(), 4294967297);
    }

    // CPPUNIT_TEST(testGetContentType);
    #[test]
    fn test_get_content_type() {
        let mut header = HttpHeader::new();
        header.put(
            HdKey::ContentType as i32,
            "application/metalink+xml; charset=UTF-8",
        );
        let mut resp = HttpResponse::new();
        resp.set_http_header(header);
        // See parameter is ignored.
        assert_eq!(resp.get_content_type(), "application/metalink+xml");
    }

    // CPPUNIT_TEST(testDetermineFilename_without_ContentDisposition);
    #[test]
    fn test_determine_filename_without_content_disposition() {
        let mut resp = HttpResponse::new();
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        let mut http_request = HttpRequest::new();
        http_request.set_request(request);

        resp.set_http_header(HttpHeader::new());
        resp.set_http_request(http_request);

        assert_eq!(resp.determine_filename(false), "aria2-1.0.0.tar.bz2");
    }

    // CPPUNIT_TEST(testDetermineFilename_with_ContentDisposition_zero_length);
    #[test]
    fn test_determine_filename_with_content_disposition_zero_length() {
        let mut resp = HttpResponse::new();
        let mut header = HttpHeader::new();
        header.put(HdKey::ContentDisposition as i32, "attachment; filename=\"\"");
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        let mut http_request = HttpRequest::new();
        http_request.set_request(request);

        resp.set_http_header(header);
        resp.set_http_request(http_request);

        assert_eq!(resp.determine_filename(false), "aria2-1.0.0.tar.bz2");
    }

    // CPPUNIT_TEST(testDetermineFilename_with_ContentDisposition);
    #[test]
    fn test_determine_filename_with_content_disposition() {
        let mut resp = HttpResponse::new();
        let mut header = HttpHeader::new();
        header.put(
            HdKey::ContentDisposition as i32,
            "attachment; filename=\"aria2-current.tar.bz2\"",
        );
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        let mut http_request = HttpRequest::new();
        http_request.set_request(request);

        resp.set_http_header(header);
        resp.set_http_request(http_request);

        assert_eq!(resp.determine_filename(false), "aria2-current.tar.bz2");
    }

    // CPPUNIT_TEST(testGetRedirectURI_without_Location);
    #[test]
    fn test_get_redirect_uri_without_location() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert_eq!(resp.get_redirect_uri(), "");
    }

    // CPPUNIT_TEST(testGetRedirectURI_with_Location);
    #[test]
    fn test_get_redirect_uri_with_location() {
        let mut header = HttpHeader::new();
        header.put(
            HdKey::Location as i32,
            "http://localhost/download/aria2-1.0.0.tar.bz2",
        );
        let mut resp = HttpResponse::new();
        resp.set_http_header(header);
        assert_eq!(
            resp.get_redirect_uri(),
            "http://localhost/download/aria2-1.0.0.tar.bz2"
        );
    }

    // CPPUNIT_TEST(testIsRedirect);
    #[test]
    fn test_is_redirect() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());

        resp.get_http_header_mut().unwrap().set_status_code(301);
        assert!(!resp.is_redirect());

        resp.get_http_header_mut().unwrap().set_status_code(200);
        assert!(!resp.is_redirect());

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Location as i32, "http://localhost/download/aria2-1.0.0.tar.bz2");

        assert!(!resp.is_redirect());

        for code in [300, 301, 302, 303] {
            resp.get_http_header_mut().unwrap().set_status_code(code);
            assert!(resp.is_redirect(), "status {} should be redirect", code);
        }

        resp.get_http_header_mut().unwrap().set_status_code(304);
        assert!(!resp.is_redirect());

        resp.get_http_header_mut().unwrap().set_status_code(305);
        assert!(!resp.is_redirect());

        resp.get_http_header_mut().unwrap().set_status_code(306);
        assert!(!resp.is_redirect());

        for code in [307, 308] {
            resp.get_http_header_mut().unwrap().set_status_code(code);
            assert!(resp.is_redirect(), "status {} should be redirect", code);
        }

        resp.get_http_header_mut().unwrap().set_status_code(309);
        assert!(!resp.is_redirect());
    }

    // CPPUNIT_TEST(testIsTransferEncodingSpecified);
    #[test]
    fn test_is_transfer_encoding_specified() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert!(!resp.is_transfer_encoding_specified());

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::TransferEncoding as i32, "chunked");
        assert!(resp.is_transfer_encoding_specified());
    }

    // CPPUNIT_TEST(testGetTransferEncoding);
    #[test]
    fn test_get_transfer_encoding() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert_eq!(resp.get_transfer_encoding(), "");

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::TransferEncoding as i32, "chunked");
        assert_eq!(resp.get_transfer_encoding(), "chunked");
    }

    // CPPUNIT_TEST(testGetTransferEncodingStreamFilter);
    #[test]
    fn test_get_transfer_encoding_stream_filter() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert!(resp.get_transfer_encoding_stream_filter().is_none());

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::TransferEncoding as i32, "chunked");
        assert_eq!(
            resp.get_transfer_encoding_stream_filter(),
            Some("ChunkedDecodingStreamFilter")
        );
    }

    // CPPUNIT_TEST(testIsContentEncodingSpecified);
    #[test]
    fn test_is_content_encoding_specified() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert!(!resp.is_content_encoding_specified());

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentEncoding as i32, "gzip");
        assert!(resp.is_content_encoding_specified());
    }

    // CPPUNIT_TEST(testGetContentEncoding);
    #[test]
    fn test_get_content_encoding() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert_eq!(resp.get_content_encoding(), "");

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentEncoding as i32, "gzip");
        assert_eq!(resp.get_content_encoding(), "gzip");
    }

    // CPPUNIT_TEST(testGetContentEncodingStreamFilter);
    #[test]
    fn test_get_content_encoding_stream_filter() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        assert!(resp.get_content_encoding_stream_filter().is_none());

        // The Rust crate always has zlib support available.
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentEncoding as i32, "gzip");
        assert_eq!(
            resp.get_content_encoding_stream_filter(),
            Some("GZipDecodingStreamFilter")
        );
        resp.set_http_header(HttpHeader::new());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentEncoding as i32, "deflate");
        assert_eq!(
            resp.get_content_encoding_stream_filter(),
            Some("GZipDecodingStreamFilter")
        );
        resp.set_http_header(HttpHeader::new());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentEncoding as i32, "bzip2");
        assert!(resp.get_content_encoding_stream_filter().is_none());
    }

    // CPPUNIT_TEST(testValidateResponse);
    #[test]
    fn test_validate_response() {
        let mut resp = response_with_status(301);
        assert!(resp.validate_response().is_err());

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Location as i32, "http://a/b");
        assert!(resp.validate_response().is_ok());

        resp.get_http_header_mut().unwrap().set_status_code(201);
        assert!(resp.validate_response().is_err());
    }

    // CPPUNIT_TEST(testValidateResponse_good_range);
    #[test]
    fn test_validate_response_good_range() {
        let mut resp = response_with_status(206);
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentRange as i32, "bytes 1048576-10485760/10485760");

        // Piece(1, 1_m) -> segment position = 1 * 1048576 = 1048576,
        // segment length = 1_m; FileEntry("file", 10_m, 0).
        let mut http_request = HttpRequest::new();
        http_request.set_segment(SegmentData {
            position: 1048576,
            length: 1048576,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: 10485760,
        });
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        http_request.set_request(request);
        resp.set_http_request(http_request);

        assert!(resp.validate_response().is_ok());
    }

    // CPPUNIT_TEST(testValidateResponse_bad_range);
    #[test]
    fn test_validate_response_bad_range() {
        let mut resp = response_with_status(206);
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentRange as i32, "bytes 0-10485760/10485761");

        let mut http_request = HttpRequest::new();
        http_request.set_segment(SegmentData {
            position: 1048576,
            length: 1048576,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: 10485760,
        });
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        http_request.set_request(request);
        resp.set_http_request(http_request);

        assert!(resp.validate_response().is_err());
    }

    // CPPUNIT_TEST(testValidateResponse_chunked);
    #[test]
    fn test_validate_response_chunked() {
        let mut resp = response_with_status(206);
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::ContentRange as i32, "bytes 0-10485760/10485761");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::TransferEncoding as i32, "chunked");

        let mut http_request = HttpRequest::new();
        http_request.set_segment(SegmentData {
            position: 1048576,
            length: 1048576,
            written_length: 0,
        });
        http_request.set_file_entry(FileEntryData {
            path: "file".to_string(),
            length: 10485760,
        });
        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        http_request.set_request(request);
        resp.set_http_request(http_request);

        // if transfer-encoding is specified, then range validation is skipped.
        assert!(resp.validate_response().is_ok());
    }

    // CPPUNIT_TEST(testValidateResponse_withIfModifiedSince);
    #[test]
    fn test_validate_response_with_if_modified_since() {
        let mut resp = response_with_status(304);
        resp.set_http_request(HttpRequest::new());
        assert!(resp.validate_response().is_err());

        let mut http_request = HttpRequest::new();
        http_request.set_if_modified_since_header("Fri, 16 Jul 2010 12:56:59 GMT");
        resp.set_http_request(http_request);
        assert!(resp.validate_response().is_ok());
    }

    // CPPUNIT_TEST(testProcessRedirect);
    #[test]
    fn test_process_redirect() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());

        let mut request = DownloadRequest::new();
        request.set_uri("http://localhost/archives/aria2-1.0.0.tar.bz2");
        let mut http_request = HttpRequest::new();
        http_request.set_request(request);
        resp.set_http_request(http_request);

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Location as i32, "http://mirror/aria2-1.0.0.tar.bz2");
        assert!(resp.process_redirect().is_ok());

        resp.get_http_header_mut().unwrap().clear_field();

        // Test for percent-encode
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Location as i32, "http://example.org/white space#aria2");
        assert!(resp.process_redirect().is_ok());
        let current_uri = resp
            .get_http_request()
            .unwrap()
            .request
            .as_ref()
            .unwrap()
            .get_current_uri()
            .to_string();
        assert_eq!(current_uri, "http://example.org/white%20space");

        resp.get_http_header_mut().unwrap().clear_field();

        // Give unsupported scheme
        resp.get_http_header_mut()
            .unwrap()
            .put(
                HdKey::Location as i32,
                "unsupported://mirror/aria2-1.0.0.tar.bz2",
            );
        // C++ throws DlRetryEx.
        assert!(resp.process_redirect().is_err());
    }

    // CPPUNIT_TEST(testRetrieveCookie);
    #[test]
    fn test_retrieve_cookie() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());

        let mut request = DownloadRequest::new();
        request.set_uri("http://www.aria2.org/archives/aria2-1.0.0.tar.bz2");
        let mut http_request = HttpRequest::new();
        http_request.set_request(request);
        http_request.set_cookie_storage(CookieStorage::new());
        resp.set_http_request(http_request);

        {
            let h = resp.get_http_header_mut().unwrap();
            h.put(
                HdKey::SetCookie as i32,
                "k1=v1; expires=Sun, 10-Jun-2007 11:00:00 GMT;path=/; domain=.aria2.org;",
            );
            h.put(
                HdKey::SetCookie as i32,
                "k2=v2; expires=Sun, 01-Jan-38 00:00:00 GMT;path=/; domain=.aria2.org;",
            );
            h.put(HdKey::SetCookie as i32, "k3=v3;");
        }

        resp.retrieve_cookie();

        let st = resp
            .get_http_request()
            .unwrap()
            .cookie_storage
            .as_ref()
            .unwrap();
        assert_eq!(st.size(), 2);

        let cookies = st.dump_cookie();
        assert_eq!(cookies[0].to_string(), "k2=v2");
        assert_eq!(cookies[1].to_string(), "k3=v3");
    }

    // CPPUNIT_TEST(testSupportsPersistentConnection);
    #[test]
    fn test_supports_persistent_connection() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        resp.set_http_request(HttpRequest::new());

        resp.get_http_header_mut().unwrap().set_version("HTTP/1.1");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "close");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "keep-alive");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();

        resp.get_http_header_mut().unwrap().set_version("HTTP/1.0");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "close");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "keep-alive");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();

        // test proxy connection
        let mut http_request = HttpRequest::new();
        http_request.set_proxy_request(DownloadRequest::new());
        resp.set_http_request(http_request);

        resp.get_http_header_mut().unwrap().set_version("HTTP/1.1");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "close");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "keep-alive");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();

        resp.get_http_header_mut().unwrap().set_version("HTTP/1.0");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "close");
        assert!(!resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Connection as i32, "keep-alive");
        assert!(resp.supports_persistent_connection());
        resp.get_http_header_mut().unwrap().clear_field();
    }

    // CPPUNIT_TEST(testGetMetalinKHttpEntries);
    #[test]
    fn test_get_metalink_http_entries() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        let option = Options::new();

        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<http://uri1/>; rel=duplicate; pri=1; pref; geo=JP");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<http://uri2/>; rel=duplicate");
        resp.get_http_header_mut()
            .unwrap()
            .put(
                HdKey::Link as i32,
                "<http://uri3/>;;;;;;;;rel=duplicate;;;;;pri=2;;;;;",
            );
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<http://uri4/>;rel=duplicate;=pri=1;pref");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<http://describedby>; rel=describedby");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<http://norel/>");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Link as i32, "<baduri>; rel=duplicate; pri=-1;");

        let mut result: Vec<MetalinkHttpEntry> = Vec::new();
        resp.get_metalink_http_entries(&mut result, &option);
        assert_eq!(result.len(), 5);

        let e = &result[0];
        assert_eq!(e.uri, "http://uri1/");
        assert_eq!(e.pri, 1);
        assert!(e.pref);
        assert_eq!(e.geo, "jp");

        let e = &result[1];
        assert_eq!(e.uri, "http://uri4/");
        assert_eq!(e.pri, 999999);
        assert!(e.pref);
        assert!(e.geo.is_empty());

        let e = &result[2];
        assert_eq!(e.uri, "http://uri3/");
        assert_eq!(e.pri, 2);
        assert!(!e.pref);
        assert!(e.geo.is_empty());

        let e = &result[3];
        assert_eq!(e.uri, "http://uri2/");
        assert_eq!(e.pri, 999999);
        assert!(!e.pref);
        assert!(e.geo.is_empty());

        let e = &result[4];
        assert_eq!(e.uri, "baduri");
        assert_eq!(e.pri, 999999);
        assert!(!e.pref);
        assert!(e.geo.is_empty());
    }

    // CPPUNIT_TEST(testGetDigest);
    #[test]
    fn test_get_digest() {
        let mut resp = HttpResponse::new();
        resp.set_http_header(HttpHeader::new());
        // Python binascii.hexlify(base64.b64decode(B64ED_HASH)) is handy to
        // retrieve ascii hex hash string.
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Digest as i32, "SHA-1=82AD8itGL/oYQ5BTPFANiYnp9oE=");
        resp.get_http_header_mut()
            .unwrap()
            .put(HdKey::Digest as i32, "NOT_SUPPORTED");
        resp.get_http_header_mut()
            .unwrap()
            .put(
                HdKey::Digest as i32,
                "SHA-224=rQdowoLHQJTMVZ3rF7vmYOIzUXlu7F+FcMbPnA==",
            );
        resp.get_http_header_mut()
            .unwrap()
            .put(
                HdKey::Digest as i32,
                "SHA-224=6Ik6LNZ1iPy6cbmlKO4NHfvxzaiurmHilMyhGA==",
            );
        resp.get_http_header_mut().unwrap().put(
            HdKey::Digest as i32,
            "SHA-256=+D8nGudz3G/kpkVKQeDrI3xD57v0UeQmzGCZOk03nsU=,MD5=LJDK2+9ClF8Nz/K5WZd/+A==",
        );

        let mut result: Vec<Checksum> = Vec::new();
        resp.get_digest(&mut result);
        assert_eq!(result.len(), 3);

        assert_eq!(result[0].get_hash_type(), "sha-256");
        assert_eq!(
            to_hex(result[0].get_digest()),
            "f83f271ae773dc6fe4a6454a41e0eb237c43e7bbf451e426cc60993a4d379ec5"
        );

        assert_eq!(result[1].get_hash_type(), "sha-1");
        assert_eq!(
            to_hex(result[1].get_digest()),
            "f36003f22b462ffa184390533c500d8989e9f681"
        );
    }
}