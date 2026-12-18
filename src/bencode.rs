/// Bencode encoding/decoding utilities
pub fn encode_value(value: &BencodeValue) -> Vec<u8> {
    match value {
        BencodeValue::Integer(i) => format!("i{}e", i).into_bytes(),
        BencodeValue::String(s) => {
            format!("{}:{}", s.len(), s).into_bytes()
        }
        BencodeValue::List(items) => {
            let mut result = vec![b'l'];
            for item in items {
                result.extend(encode_value(item));
            }
            result.push(b'e');
            result
        }
        BencodeValue::Dict(pairs) => {
            let mut result = vec![b'd'];
            // The bencode format requires dictionary keys to be sorted
            // in byte order (aria2's C++ Dict achieves this via std::map).
            let mut sorted: Vec<&(String, BencodeValue)> = pairs.iter().collect();
            sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            for (k, v) in sorted {
                result.extend(encode_value(&BencodeValue::String(k.clone())));
                result.extend(encode_value(v));
            }
            result.push(b'e');
            result
        }
    }
}

/// Encode a BencodeValue to string
pub fn encode(value: &BencodeValue) -> String {
    String::from_utf8(encode_value(value)).unwrap()
}

/// Decode a bencode string to BencodeValue
pub fn decode(input: &str) -> Result<BencodeValue, String> {
    // Simple decoder implementation
    let bytes = input.as_bytes();
    let mut pos = 0;
    decode_value(bytes, &mut pos)
}

fn decode_value(bytes: &[u8], pos: &mut usize) -> Result<BencodeValue, String> {
    if *pos >= bytes.len() {
        return Err("Unexpected end of input".to_string());
    }
    
    match bytes[*pos] {
        b'i' => {
            *pos += 1;
            let start = *pos;
            while *pos < bytes.len() && bytes[*pos] != b'e' {
                *pos += 1;
            }
            if *pos >= bytes.len() {
                return Err("Invalid integer".to_string());
            }
            let num_str = std::str::from_utf8(&bytes[start..*pos]).unwrap();
            *pos += 1;
            num_str.parse::<i64>()
                .map(BencodeValue::Integer)
                .map_err(|e| e.to_string())
        }
        b'l' => {
            *pos += 1;
            let mut items = Vec::new();
            while *pos < bytes.len() && bytes[*pos] != b'e' {
                items.push(decode_value(bytes, pos)?);
            }
            if *pos >= bytes.len() {
                return Err("Invalid list".to_string());
            }
            *pos += 1;
            Ok(BencodeValue::List(items))
        }
        b'd' => {
            *pos += 1;
            let mut pairs = Vec::new();
            while *pos < bytes.len() && bytes[*pos] != b'e' {
                let key = match decode_value(bytes, pos)? {
                    BencodeValue::String(s) => s,
                    _ => return Err("Dictionary key must be string".to_string()),
                };
                let value = decode_value(bytes, pos)?;
                pairs.push((key, value));
            }
            if *pos >= bytes.len() {
                return Err("Invalid dictionary".to_string());
            }
            *pos += 1;
            Ok(BencodeValue::Dict(pairs))
        }
        b'0'..=b'9' => {
            let start = *pos;
            while *pos < bytes.len() && bytes[*pos] != b':' {
                *pos += 1;
            }
            if *pos >= bytes.len() {
                return Err("Invalid string".to_string());
            }
            let len_str = std::str::from_utf8(&bytes[start..*pos]).unwrap();
            let len = len_str.parse::<usize>().map_err(|e| e.to_string())?;
            *pos += 1;
            if *pos + len > bytes.len() {
                return Err("String length exceeds input".to_string());
            }
            let s = std::str::from_utf8(&bytes[*pos..*pos + len]).unwrap().to_string();
            *pos += len;
            Ok(BencodeValue::String(s))
        }
        _ => Err("Invalid bencode value".to_string()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BencodeValue {
    Integer(i64),
    String(String),
    List(Vec<BencodeValue>),
    Dict(Vec<(String, BencodeValue)>),
}

/// Alias for BencodeValue to match test expectations
pub type ValueBase = BencodeValue;