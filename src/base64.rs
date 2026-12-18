// Migrated from aria2 base64.h

/// Encode bytes to base64 string
pub fn encode(input: &[u8]) -> String {
    const CHAR_TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    
    if input.is_empty() {
        return String::new();
    }
    
    let mut result = String::new();
    let len = input.len();
    let r = len % 3;
    
    let mut i = 0;
    while i < len - r {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8) | (input[i + 2] as u32);
        result.push(CHAR_TABLE[(n >> 18) as usize] as char);
        result.push(CHAR_TABLE[((n >> 12) & 0x3f) as usize] as char);
        result.push(CHAR_TABLE[((n >> 6) & 0x3f) as usize] as char);
        result.push(CHAR_TABLE[(n & 0x3f) as usize] as char);
        i += 3;
    }
    
    if r == 2 {
        let n = ((input[i] as u32) << 16) | ((input[i + 1] as u32) << 8);
        result.push(CHAR_TABLE[(n >> 18) as usize] as char);
        result.push(CHAR_TABLE[((n >> 12) & 0x3f) as usize] as char);
        result.push(CHAR_TABLE[((n >> 6) & 0x3f) as usize] as char);
        result.push('=');
    } else if r == 1 {
        let n = (input[i] as u32) << 16;
        result.push(CHAR_TABLE[(n >> 18) as usize] as char);
        result.push(CHAR_TABLE[((n >> 12) & 0x3f) as usize] as char);
        result.push('=');
        result.push('=');
    }
    
    result
}

/// Decode base64 string to bytes
/// Returns None if invalid base64 input
pub fn decode(input: &str) -> Option<Vec<u8>> {
    const INDEX_TABLE: [i8; 128] = {
        let mut table = [-1i8; 128];
        // A-Z
        let mut i = 0;
        while i < 26 {
            table[b'A' as usize + i] = i as i8;
            i += 1;
        }
        // a-z
        let mut i = 0;
        while i < 26 {
            table[b'a' as usize + i] = (i + 26) as i8;
            i += 1;
        }
        // 0-9
        let mut i = 0;
        while i < 10 {
            table[b'0' as usize + i] = (i + 52) as i8;
            i += 1;
        }
        table[b'+' as usize] = 62;
        table[b'/' as usize] = 63;
        table
    };
    
    let mut result = Vec::new();
    let bytes = input.as_bytes();
    let mut pos = 0;
    let mut has_seen_padding = false;
    
    // Process groups of 4 characters
    while pos < bytes.len() {
        let mut group = [0u8; 4];
        let mut group_size = 0;
        let mut padding_pos = 0; // Position of first '=' (1-4), 0 if none
        
        // Collect 4 valid characters (skipping whitespace and invalid chars)
        while group_size < 4 && pos < bytes.len() {
            let b = bytes[pos];
            pos += 1;
            
            // Skip whitespace
            if b == b'\n' || b == b'\r' || b == b' ' || b == b'\t' {
                continue;
            }
            
            if b == b'=' {
                group[group_size] = b;
                group_size += 1;
                if padding_pos == 0 {
                    padding_pos = group_size;
                }
                has_seen_padding = true;
            } else if (b as usize) < 128 && INDEX_TABLE[b as usize] != -1 {
                group[group_size] = b;
                group_size += 1;
            }
            // Skip invalid characters
        }
        
        // If we found padding but don't have a complete group, it's invalid
        if padding_pos > 0 && group_size < 4 {
            return None;
        }

        // End of input mid-collection. C++ distinguishes (getNext hitting
        // `last`):
        // - i == 1 (group_size == 0 here): only whitespace/invalid chars
        //   remain - trailing garbage after a complete group. C++ returns
        //   the partial result untouched (e.g. "TWFu\n" -> "Man").
        // - i > 1: incomplete group without padding. C++ clears the result
        //   and returns "" (e.g. "SGVsbG8\ngV2*9ybGQ" -> ""), which maps
        //   to None in Rust.
        if group_size < 4 {
            if group_size == 0 {
                break;
            }
            return None;
        }
        
        // If we found padding, process this group and stop
        if padding_pos > 0 {
            // Invalid: padding at position 1 or 2
            if padding_pos <= 2 {
                return None;
            }
            
            // All characters from padding_pos onwards must be '='
            for i in padding_pos..4 {
                if group[i] != b'=' {
                    return None;
                }
            }
            
            let eq_count = 4 - padding_pos + 1; // Number of '=' characters
            
            if eq_count == 2 {
                // "AB==" - decode 1 byte
                let n = ((INDEX_TABLE[group[0] as usize] as u32) << 18) |
                        ((INDEX_TABLE[group[1] as usize] as u32) << 12);
                result.push((n >> 16) as u8);
            } else if eq_count == 1 {
                // "ABC=" - decode 2 bytes
                let n = ((INDEX_TABLE[group[0] as usize] as u32) << 18) |
                        ((INDEX_TABLE[group[1] as usize] as u32) << 12) |
                        ((INDEX_TABLE[group[2] as usize] as u32) << 6);
                result.push((n >> 16) as u8);
                result.push(((n >> 8) & 0xff) as u8);
            }
            
            break;
        }
        
        // Decode normal group
        let n = ((INDEX_TABLE[group[0] as usize] as u32) << 18) |
                ((INDEX_TABLE[group[1] as usize] as u32) << 12) |
                ((INDEX_TABLE[group[2] as usize] as u32) << 6) |
                (INDEX_TABLE[group[3] as usize] as u32);
        
        result.push((n >> 16) as u8);
        result.push(((n >> 8) & 0xff) as u8);
        result.push((n & 0xff) as u8);
    }
    
    // If we've seen padding but didn't process a complete padded group, it's invalid
    if has_seen_padding && result.is_empty() {
        return None;
    }
    
    Some(result)
}