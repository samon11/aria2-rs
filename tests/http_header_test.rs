// Migrated from aria2 HttpHeaderTest.cc
// Tests require HttpHeader and Range modules.

use aria2_rs::http::header::{HttpHeader, HdKey, Range};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_range() {
        // Test 1: Large range values
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "9223372036854775800-9223372036854775801/9223372036854775807");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 9223372036854775800);
            assert_eq!(range.end_byte, 9223372036854775801);
            assert_eq!(range.entity_length, 9223372036854775807);
        }
        
        // Test 2: bytes */1024
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes */1024");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 0);
            assert_eq!(range.entity_length, 0);
        }
        
        // Test 3: bytes 0-9/*
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes 0-9/*");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 0);
            assert_eq!(range.entity_length, 0);
        }
        
        // Test 4: bytes */*
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes */*");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 0);
            assert_eq!(range.entity_length, 0);
        }
        
        // Test 5: bytes 0 (no slash)
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes 0");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 0);
            assert_eq!(range.entity_length, 0);
        }
        
        // Test 6: bytes 0/ (empty after slash)
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes 0/");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 0);
            assert_eq!(range.entity_length, 0);
        }
        
        // Test 7: Non-compliant bytes=0-1023/1024
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes=0-1023/1024");
            let range = h.get_range().unwrap();
            assert_eq!(range.start_byte, 0);
            assert_eq!(range.end_byte, 1023);
            assert_eq!(range.entity_length, 1024);
        }
        
        // Test 8: bytes 0-/3 (invalid, should error)
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes 0-/3");
            assert!(h.get_range().is_err());
        }
        
        // Test 9: bytes -0/3 (invalid, should error)
        {
            let mut h = HttpHeader::new();
            h.put(HdKey::ContentRange as i32, "bytes -0/3");
            assert!(h.get_range().is_err());
        }
    }

    #[test]
    fn test_find_all() {
        let mut h = HttpHeader::new();
        h.put(HdKey::Link as i32, "100");
        h.put(HdKey::Link as i32, "101");
        h.put(HdKey::Connection as i32, "200");

        let results = h.find_all(HdKey::Link as i32);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0], "100");
        assert_eq!(results[1], "101");
    }

    #[test]
    fn test_clear_field() {
        let mut h = HttpHeader::new();
        h.set_status_code(200);
        h.set_version("HTTP/1.1");
        h.put(HdKey::Link as i32, "Bar");

        assert_eq!(h.find(HdKey::Link as i32), "Bar");

        h.clear_field();

        assert_eq!(h.find(HdKey::Link as i32), "");
        assert_eq!(h.get_status_code(), 200);
        assert_eq!(h.get_version(), "HTTP/1.1");
    }

    #[test]
    fn test_field_contains() {
        let mut h = HttpHeader::new();
        h.put(HdKey::Connection as i32, "Keep-Alive, Upgrade");
        h.put(HdKey::Upgrade as i32, "WebSocket");
        h.put(HdKey::SecWebSocketVersion as i32, "13");
        h.put(HdKey::SecWebSocketVersion as i32, "8, 7");
        
        assert!(h.field_contains(HdKey::Connection as i32, "upgrade"));
        assert!(h.field_contains(HdKey::Connection as i32, "keep-alive"));
        assert!(!h.field_contains(HdKey::Connection as i32, "close"));
        assert!(h.field_contains(HdKey::Upgrade as i32, "websocket"));
        assert!(!h.field_contains(HdKey::Upgrade as i32, "spdy"));
        assert!(h.field_contains(HdKey::SecWebSocketVersion as i32, "13"));
        assert!(h.field_contains(HdKey::SecWebSocketVersion as i32, "8"));
        assert!(!h.field_contains(HdKey::SecWebSocketVersion as i32, "6"));
    }

    #[test]
    fn test_remove() {
        let mut h = HttpHeader::new();
        h.put(HdKey::Connection as i32, "close");
        h.put(HdKey::TransferEncoding as i32, "chunked");
        h.put(HdKey::TransferEncoding as i32, "gzip");

        h.remove(HdKey::TransferEncoding as i32);

        assert!(!h.defined(HdKey::TransferEncoding as i32));
        assert!(h.defined(HdKey::Connection as i32));
    }
}