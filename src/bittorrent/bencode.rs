// Minimal bencode encoder/decoder for BitTorrent.
//
// Migrated from aria2 bencode2.cc/bencode2.h. Provides a small subset of
// functionality: decoding to a `Bencode` value and encoding back to bytes.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Bencode {
    Integer(i64),
    ByteArray(Vec<u8>),
    List(Vec<Bencode>),
    Dict(BTreeMap<Vec<u8>, Bencode>),
}

impl Bencode {
    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Bencode::Integer(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Bencode::ByteArray(b) => Some(b.as_slice()),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<String> {
        self.as_bytes().map(|b| String::from_utf8_lossy(b).to_string())
    }

    pub fn as_list(&self) -> Option<&Vec<Bencode>> {
        match self {
            Bencode::List(l) => Some(l),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&BTreeMap<Vec<u8>, Bencode>> {
        match self {
            Bencode::Dict(d) => Some(d),
            _ => None,
        }
    }

    pub fn get(&self, key: &[u8]) -> Option<&Bencode> {
        self.as_dict().and_then(|d| d.get(key))
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        encode_into(self, &mut out);
        out
    }
}

pub fn decode(input: &[u8]) -> Result<Bencode, String> {
    let (value, _) = decode_at(input, 0)?;
    Ok(value)
}

fn decode_at(input: &[u8], pos: usize) -> Result<(Bencode, usize), String> {
    if pos >= input.len() {
        return Err("unexpected end of input".to_string());
    }
    match input[pos] {
        b'i' => decode_integer(input, pos),
        b'l' => decode_list(input, pos),
        b'd' => decode_dict(input, pos),
        b'0'..=b'9' => decode_bytes(input, pos),
        _ => Err(format!("invalid bencode token at {}", pos)),
    }
}

fn decode_integer(input: &[u8], start: usize) -> Result<(Bencode, usize), String> {
    let end = input[start..]
        .iter()
        .position(|&b| b == b'e')
        .ok_or_else(|| "unterminated integer".to_string())?
        + start;
    if end == start + 1 {
        return Err("empty integer".to_string());
    }
    let s = std::str::from_utf8(&input[start + 1..end])
        .map_err(|_| "non-utf8 integer".to_string())?;
    if s.len() > 1 && s.starts_with('0') {
        return Err("leading zero in integer".to_string());
    }
    if s == "-0" {
        return Err("negative zero".to_string());
    }
    let n: i64 = s.parse().map_err(|_| "invalid integer".to_string())?;
    Ok((Bencode::Integer(n), end + 1))
}

fn decode_bytes(input: &[u8], start: usize) -> Result<(Bencode, usize), String> {
    let colon = input[start..]
        .iter()
        .position(|&b| b == b':')
        .ok_or_else(|| "missing ':'".to_string())?
        + start;
    let s = std::str::from_utf8(&input[start..colon])
        .map_err(|_| "non-utf8 length".to_string())?;
    let len: usize = s.parse().map_err(|_| "invalid length".to_string())?;
    let data_start = colon + 1;
    let data_end = data_start + len;
    if data_end > input.len() {
        return Err("byte array extends beyond input".to_string());
    }
    Ok((Bencode::ByteArray(input[data_start..data_end].to_vec()), data_end))
}

fn decode_list(input: &[u8], start: usize) -> Result<(Bencode, usize), String> {
    let mut pos = start + 1;
    let mut items = Vec::new();
    while pos < input.len() && input[pos] != b'e' {
        let (item, next) = decode_at(input, pos)?;
        items.push(item);
        pos = next;
    }
    if pos >= input.len() {
        return Err("unterminated list".to_string());
    }
    Ok((Bencode::List(items), pos + 1))
}

fn decode_dict(input: &[u8], start: usize) -> Result<(Bencode, usize), String> {
    let mut pos = start + 1;
    let mut map = BTreeMap::new();
    while pos < input.len() && input[pos] != b'e' {
        let (key, next) = decode_bytes(input, pos)?;
        let key_bytes = match key {
            Bencode::ByteArray(b) => b,
            _ => return Err("dict key is not a byte string".to_string()),
        };
        // The C++ BencodeParser is lenient about key ordering: keys are simply
        // inserted into a std::map, which sorts them. Real-world torrent files
        // sometimes contain unsorted dict keys, so we do not enforce BEP 3
        // ordering here.
        let (val, next2) = decode_at(input, next)?;
        map.insert(key_bytes, val);
        pos = next2;
    }
    if pos >= input.len() {
        return Err("unterminated dict".to_string());
    }
    Ok((Bencode::Dict(map), pos + 1))
}

fn encode_into(value: &Bencode, out: &mut Vec<u8>) {
    match value {
        Bencode::Integer(n) => {
            out.push(b'i');
            out.extend_from_slice(n.to_string().as_bytes());
            out.push(b'e');
        }
        Bencode::ByteArray(b) => {
            out.extend_from_slice(b.len().to_string().as_bytes());
            out.push(b':');
            out.extend_from_slice(b);
        }
        Bencode::List(items) => {
            out.push(b'l');
            for item in items {
                encode_into(item, out);
            }
            out.push(b'e');
        }
        Bencode::Dict(map) => {
            out.push(b'd');
            for (k, v) in map {
                encode_into(&Bencode::ByteArray(k.clone()), out);
                encode_into(v, out);
            }
            out.push(b'e');
        }
    }
}