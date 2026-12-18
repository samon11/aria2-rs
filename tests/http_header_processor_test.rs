// Migrated from aria2 HttpHeaderProcessorTest.cc
//
// Tests use in-memory byte slices instead of real sockets, mirroring the
// C++ mock-stream injection: the processor is fed raw bytes incrementally
// and must report completion exactly when the blank line is consumed.

use aria2_rs::http::header::HdKey;
use aria2_rs::http::header_processor::{HttpHeaderProcessor, ParserKind};

#[cfg(test)]
mod tests {
    use super::*;

    // CPPUNIT_TEST(testParse1);
    #[test]
    fn test_parse1() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd1 = "HTTP/1.1 200 OK\r\n";
        assert!(!proc.parse_str(hd1).unwrap());
        assert!(proc.parse_str("\r\n").unwrap());
    }

    // CPPUNIT_TEST(testParse2);
    #[test]
    fn test_parse2() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd1 = "HTTP/1.1 200 OK\n";
        assert!(!proc.parse_str(hd1).unwrap());
        assert!(proc.parse_str("\n").unwrap());
    }

    // CPPUNIT_TEST(testParse3);
    #[test]
    fn test_parse3() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ServerParser);
        let s = concat!("GET / HTTP/1.1\r\n",
            "Host: aria2.sourceforge.net\r\n",
            "Connection: close \r\n", // trailing white space (BWS)
            "Accept-Encoding: text1\r\n", // Multi-line header
            "  text2\r\n",
            "  text3\r\n",
            "Authorization: foo\r\n",
            "Authorization: bar\r\n",
            "Content-Type:\r\n",
            "\r\n");
        assert!(proc.parse_str(s).unwrap());
        let h = proc.get_result();
        assert_eq!(h.find(HdKey::Connection as i32), "close");
        assert_eq!(
            h.find(HdKey::AcceptEncoding as i32),
            "text1 text2 text3"
        );
        assert_eq!(
            h.find_all(HdKey::Authorization as i32),
            vec!["foo".to_string(), "bar".to_string()]
        );
        assert_eq!(h.find(HdKey::ContentType as i32), "");
        assert!(h.defined(HdKey::ContentType as i32));
    }

    // CPPUNIT_TEST(testGetLastBytesProcessed);
    #[test]
    fn test_get_last_bytes_processed() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd1 = "HTTP/1.1 200 OK\r\n\r\nputbackme";
        assert!(proc.parse_str(hd1).unwrap());
        assert_eq!(proc.get_last_bytes_processed(), 19);
        proc.clear();
        let hd2 = "HTTP/1.1 200 OK\n\nputbackme";
        assert!(proc.parse_str(hd2).unwrap());
        assert_eq!(proc.get_last_bytes_processed(), 17);
    }

    // CPPUNIT_TEST(testGetLastBytesProcessed_nullChar);
    #[test]
    fn test_get_last_bytes_processed_null_char() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        // Input contains an embedded NUL byte between headers.
        let hd1: Vec<u8> = b"HTTP/1.1 200 OK\r\nfoo: foo\0bar\r\n\r\nputbackme".to_vec();
        assert!(proc.parse(&hd1).unwrap());
        assert_eq!(proc.get_last_bytes_processed(), 33);
    }

    // CPPUNIT_TEST(testGetHttpResponseHeader);
    #[test]
    fn test_get_http_response_header() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd = concat!("HTTP/1.1 404 Not Found\r\n",
            "Date: Mon, 25 Jun 2007 16:04:59 GMT\r\n",
            "Server: Apache/2.2.3 (Debian)\r\n",
            "Last-Modified: Tue, 12 Jun 2007 14:28:43 GMT\r\n",
            "ETag: \"594065-23e3-50825cc0\"\r\n",
            "Accept-Ranges: bytes\r\n",
            "Content-Length: 9187\r\n",
            "Connection: close\r\n",
            "Content-Type: text/html; charset=UTF-8\r\n",
            "\r\n",
            "Content-Encoding: body");
        assert!(proc.parse_str(hd).unwrap());
        let header = proc.get_result();
        assert_eq!(header.get_status_code(), 404);
        assert_eq!(header.get_reason_phrase(), "Not Found");
        assert_eq!(header.get_version(), "HTTP/1.1");
        assert_eq!(header.find(HdKey::ContentLength as i32), "9187");
        assert_eq!(
            header.find(HdKey::ContentType as i32),
            "text/html; charset=UTF-8"
        );
        // The body after the blank line must not be parsed.
        assert!(!header.defined(HdKey::ContentEncoding as i32));
    }

    // CPPUNIT_TEST(testGetHttpResponseHeader_statusOnly);
    #[test]
    fn test_get_http_response_header_status_only() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        assert!(proc.parse_str("HTTP/1.1 200\r\n\r\n").unwrap());
        let header = proc.get_result();
        assert_eq!(header.get_status_code(), 200);
    }

    // CPPUNIT_TEST(testGetHttpResponseHeader_insufficientStatusLength);
    #[test]
    fn test_get_http_response_header_insufficient_status_length() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        // "HTTP/1.1 20\r\n\r\n" has a status code of insufficient length;
        // C++ throws DlAbortEx.
        let result = proc.parse_str("HTTP/1.1 20\r\n\r\n");
        assert!(result.is_err());
    }

    // CPPUNIT_TEST(testGetHttpResponseHeader_nameStartsWs);
    #[test]
    fn test_get_http_response_header_name_starts_ws() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        // Header name starting with whitespace must abort (C++ throws DlAbortEx).
        assert!(proc.parse_str("HTTP/1.1 200\r\n foo:bar\r\n\r\n").is_err());
        proc.clear();
        // Header name starting with ':' must abort.
        assert!(proc.parse_str("HTTP/1.1 200\r\n:foo:bar\r\n\r\n").is_err());
        proc.clear();
        // Header name consisting only of ':' must abort.
        assert!(proc.parse_str("HTTP/1.1 200\r\n:foo\r\n\r\n").is_err());
    }

    // CPPUNIT_TEST(testGetHttpResponseHeader_teAndCl);
    #[test]
    fn test_get_http_response_header_te_and_cl() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd = concat!("HTTP/1.1 200\r\n",
            "Content-Length: 200\r\n",
            "Transfer-Encoding: chunked\r\n",
            "Content-Range: 1-200/300\r\n",
            "\r\n");
        assert!(proc.parse_str(hd).unwrap());
        let http_header = proc.get_result();
        // When Transfer-Encoding: chunked is present, Content-Length and
        // Content-Range must be discarded.
        assert_eq!(
            http_header.find(HdKey::TransferEncoding as i32),
            "chunked"
        );
        assert!(!http_header.defined(HdKey::ContentLength as i32));
        assert!(!http_header.defined(HdKey::ContentRange as i32));
    }

    // CPPUNIT_TEST(testBeyondLimit);
    #[test]
    fn test_beyond_limit() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd1 = "HTTP/1.1 200 OK\r\n";
        let hd2 = "A".repeat(1025); // exceeds 1024-byte line limit
        assert!(!proc.parse_str(hd1).unwrap());
        assert!(proc.parse_str(&hd2).is_err()); // C++ throws DlAbortEx
    }

    // CPPUNIT_TEST(testGetHeaderString);
    #[test]
    fn test_get_header_string() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ClientParser);
        let hd = concat!("HTTP/1.1 200 OK\r\n",
            "Date: Mon, 25 Jun 2007 16:04:59 GMT\r\n",
            "Server: Apache/2.2.3 (Debian)\r\n",
            "Last-Modified: Tue, 12 Jun 2007 14:28:43 GMT\r\n",
            "ETag: \"594065-23e3-50825cc0\"\r\n",
            "Accept-Ranges: bytes\r\n",
            "Content-Length: 9187\r\n",
            "Connection: close\r\n",
            "Content-Type: text/html; charset=UTF-8\r\n",
            "\r\nputbackme");
        assert!(proc.parse_str(hd).unwrap());
        // getHeaderString() returns the header including the trailing
        // blank line but excluding the unread body ("putbackme").
        assert_eq!(
            proc.get_header_string(),
            concat!("HTTP/1.1 200 OK\r\n",
                "Date: Mon, 25 Jun 2007 16:04:59 GMT\r\n",
                "Server: Apache/2.2.3 (Debian)\r\n",
                "Last-Modified: Tue, 12 Jun 2007 14:28:43 GMT\r\n",
                "ETag: \"594065-23e3-50825cc0\"\r\n",
                "Accept-Ranges: bytes\r\n",
                "Content-Length: 9187\r\n",
                "Connection: close\r\n",
                "Content-Type: text/html; charset=UTF-8\r\n",
                "\r\n")
        );
    }

    // CPPUNIT_TEST(testGetHttpRequestHeader);
    #[test]
    fn test_get_http_request_header() {
        let mut proc = HttpHeaderProcessor::new(ParserKind::ServerParser);
        let request = concat!("GET /index.html HTTP/1.1\r\n",
            "Host: host\r\n",
            "Connection: close\r\n",
            "\r\n",
            "Content-Encoding: body");
        assert!(proc.parse_str(request).unwrap());
        let http_header = proc.get_result();
        assert_eq!(http_header.get_method(), "GET");
        assert_eq!(http_header.get_request_path(), "/index.html");
        assert_eq!(http_header.get_version(), "HTTP/1.1");
        assert_eq!(
            http_header.find(HdKey::Connection as i32),
            "close"
        );
        assert!(!http_header.defined(HdKey::ContentEncoding as i32));
    }
}