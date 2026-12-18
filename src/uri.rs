// Migrated from aria2 uri.h/uri.cc.
//
// URI parsing/construction built on top of the uri_split state machine:
// UriStruct holds the parsed components, parse() fills it, construct()
// reassembles a URI, and join_uri()/join_path() resolve relative URIs
// against a base URI.

use crate::uri_split::{uri_split, UriField, USF_IPV6ADDR};

/// Parsed URI components. Mirrors the C++ `aria2::uri::UriStruct`.
#[derive(Debug, Clone)]
pub struct UriStruct {
    pub protocol: String,
    pub host: String,
    pub dir: String,
    pub file: String,
    pub query: String,
    pub username: String,
    pub password: String,
    pub port: u16,
    pub has_password: bool,
    pub ipv6_literal_address: bool,
}

impl UriStruct {
    pub fn new() -> Self {
        UriStruct {
            protocol: String::new(),
            host: String::new(),
            dir: String::new(),
            file: String::new(),
            query: String::new(),
            username: String::new(),
            password: String::new(),
            port: 0,
            has_password: false,
            ipv6_literal_address: false,
        }
    }

    /// Swaps the contents of two UriStructs, mirroring C++ `UriStruct::swap`.
    pub fn swap(&mut self, other: &mut UriStruct) {
        if std::ptr::eq(self, other) {
            return;
        }
        std::mem::swap(self, other);
    }
}

impl Default for UriStruct {
    fn default() -> Self {
        UriStruct::new()
    }
}

/// Returns the default port for the given protocol scheme.
///
/// Mirrors C++ `getDefaultPort` (FeatureConfig.cc): http -> 80, https -> 443,
/// ftp -> 21, sftp -> 22, unknown -> 0.
pub fn get_default_port(protocol: &str) -> u16 {
    match protocol {
        "http" => 80,
        "https" => 443,
        "ftp" => 21,
        "sftp" => 22,
        _ => 0,
    }
}

fn is_alpha(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

fn is_digit(b: u8) -> bool {
    b.is_ascii_digit()
}

/// Mirrors C++ `util::inRFC3986UnreservedChars`: alphanumeric plus `-._~`.
fn in_rfc3986_unreserved_chars(b: u8) -> bool {
    is_alpha(b) || is_digit(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// Mirrors C++ `util::percentEncode(const std::string&)`: percent-encodes
/// every byte that is not an RFC 3986 unreserved character as `%XX` (upper
/// case hex).
pub fn percent_encode(input: &str) -> String {
    let mut dest = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if in_rfc3986_unreserved_chars(b) {
            dest.push(b as char);
        } else {
            dest.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            dest.push(HEX[(b >> 4) as usize] as char);
            dest.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    dest
}

/// Mirrors C++ `util::percentDecode`: decodes `%XX` sequences (XX being hex
/// digits) into the corresponding byte; a `%` not followed by two hex digits
/// is kept literally.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut result: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(d1), Some(d2)) = (h1, h2) {
                result.push((d1 * 16 + d2) as u8);
                i += 3;
                continue;
            }
        }
        result.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&result).into_owned()
}

/// Splits the URI into components and stores them into `result`.
/// Returns true on success; on failure returns false and leaves `result`
/// untouched (C++ leaves it undefined).
pub fn parse(result: &mut UriStruct, uri: &str) -> bool {
    let res = match uri_split(uri) {
        Ok(res) => res,
        Err(()) => return false,
    };

    result.protocol = res.field_str(UriField::Scheme, uri).to_string();
    result.host = res.field_str(UriField::Host, uri).to_string();
    if res.port == 0 {
        let def_port = get_default_port(&result.protocol);
        if def_port == 0 {
            return false;
        }
        result.port = def_port;
    } else {
        result.port = res.port;
    }

    if res.has_field(UriField::Path) {
        if res.has_field(UriField::Basename) {
            let path = res.field_str(UriField::Path, uri);
            let basename = res.field_str(UriField::Basename, uri);
            result.dir = path[..path.len() - basename.len()].to_string();
            result.file = basename.to_string();
        } else {
            result.dir = res.field_str(UriField::Path, uri).to_string();
            result.file = String::new();
        }
    } else {
        result.dir = "/".to_string();
        result.file = String::new();
    }

    if res.has_field(UriField::Query) {
        result.query = format!("?{}", res.field_str(UriField::Query, uri));
    } else {
        result.query = String::new();
    }

    if res.has_field(UriField::User) {
        result.username = percent_decode(res.field_str(UriField::User, uri));
    } else {
        result.username = String::new();
    }

    if res.has_field(UriField::Passwd) {
        result.has_password = true;
        result.password = percent_decode(res.field_str(UriField::Passwd, uri));
    } else {
        result.has_password = false;
        result.password = String::new();
    }

    result.ipv6_literal_address = res.flags & USF_IPV6ADDR != 0;
    true
}

/// Reassembles a URI from the given components. Mirrors C++ `construct`.
pub fn construct(us: &UriStruct) -> String {
    let mut res = String::new();
    res.push_str(&us.protocol);
    res.push_str("://");
    if !us.username.is_empty() {
        res.push_str(&percent_encode(&us.username));
        if us.has_password {
            res.push(':');
            res.push_str(&percent_encode(&us.password));
        }
        res.push('@');
    }
    if us.ipv6_literal_address {
        res.push('[');
        res.push_str(&us.host);
        res.push(']');
    } else {
        res.push_str(&us.host);
    }

    let def_port = get_default_port(&us.protocol);
    if us.port != 0 && def_port != us.port {
        res.push(':');
        res.push_str(&us.port.to_string());
    }

    res.push_str(&us.dir);
    if us.dir.is_empty() || !us.dir.ends_with('/') {
        res.push('/');
    }

    res.push_str(&us.file);
    res.push_str(&us.query);
    res
}

// States for normalize_path, mirroring the C++ NPATH_* enum.
const NPATH_START: u8 = 0;
const NPATH_SLASH: u8 = 1;
const NPATH_SDOT: u8 = 2;
const NPATH_DDOT: u8 = 3;
const NPATH_PATHCOMP: u8 = 4;

/// Normalizes a path so that: 1) it does not contain successive `/` and
/// 2) path components `.` and `..` are resolved. If there is not enough path
/// component to resolve `..`, those `..` are discarded. The resulting path
/// starts with `/` only if the input path starts with `/`.
///
/// Mirrors C++ `normalizePath`.
pub fn normalize_path(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut state = NPATH_START;
    let mut start_with_slash = false;
    let mut range: Vec<usize> = Vec::with_capacity(32);

    for (i, &c) in bytes.iter().enumerate() {
        match state {
            NPATH_START => match c {
                b'.' => {
                    state = NPATH_SDOT;
                    range.push(i);
                }
                b'/' => {
                    start_with_slash = true;
                    state = NPATH_SLASH;
                }
                _ => {
                    state = NPATH_PATHCOMP;
                    range.push(i);
                }
            },
            NPATH_SLASH => match c {
                b'.' => {
                    state = NPATH_SDOT;
                    range.push(i);
                }
                b'/' => {
                    // drop duplicate '/'
                }
                _ => {
                    state = NPATH_PATHCOMP;
                    range.push(i);
                }
            },
            NPATH_SDOT => match c {
                b'.' => state = NPATH_DDOT,
                b'/' => {
                    // drop path component '.'
                    state = NPATH_SLASH;
                    range.pop();
                }
                _ => state = NPATH_PATHCOMP,
            },
            NPATH_DDOT => match c {
                b'/' => {
                    // drop previous path component before '..'
                    for _ in 0..3 {
                        if range.is_empty() {
                            break;
                        }
                        range.pop();
                    }
                    state = NPATH_SLASH;
                }
                _ => state = NPATH_PATHCOMP,
            },
            NPATH_PATHCOMP => {
                if c == b'/' {
                    range.push(i + 1);
                    state = NPATH_SLASH;
                }
            }
            _ => {}
        }
    }

    match state {
        NPATH_SDOT => {
            range.pop();
        }
        NPATH_DDOT => {
            for _ in 0..3 {
                if range.is_empty() {
                    break;
                }
                range.pop();
            }
        }
        NPATH_PATHCOMP => {
            range.push(path.len());
        }
        _ => {}
    }

    // Compact the kept ranges in place.
    let mut out = 0usize;
    if start_with_slash {
        out += 1;
    }
    let mut result = Vec::with_capacity(path.len());
    result.extend_from_slice(&bytes[..out.min(bytes.len())]);
    let mut chunk = 0;
    while chunk + 1 < range.len() {
        let a = range[chunk];
        let b = range[chunk + 1];
        result.extend_from_slice(&bytes[a..b]);
        chunk += 2;
    }
    String::from_utf8_lossy(&result).into_owned()
}

/// Joins a relative path onto a base path, mirroring C++ `joinPath`.
pub fn join_path(base_path: &str, new_path: &str) -> String {
    if new_path.is_empty() {
        return base_path.to_string();
    }

    if base_path.is_empty() || new_path.starts_with('/') {
        return normalize_path(new_path);
    }

    if base_path.ends_with('/') {
        let mut joined = String::with_capacity(base_path.len() + new_path.len());
        joined.push_str(base_path);
        joined.push_str(new_path);
        return normalize_path(&joined);
    }

    let mut joined =
        String::with_capacity(base_path.len() + 1 + new_path.len());
    joined.push_str(base_path);
    joined.push('/');
    joined.push_str(new_path);
    normalize_path(&joined)
}

/// Resolves `uri` against `base_uri`. If `uri` is an absolute URI (parses on
/// its own), it is returned unchanged. Mirrors C++ `joinUri`.
pub fn join_uri(base_uri: &str, uri: &str) -> String {
    let mut us = UriStruct::new();
    if parse(&mut us, uri) {
        return uri.to_string();
    }

    let mut bus = UriStruct::new();
    if !parse(&mut bus, base_uri) {
        return uri.to_string();
    }

    // qend: first '#' in uri, or end of uri.
    let qend = uri.find('#').unwrap_or(uri.len());
    // end: first '?' before qend, or qend.
    let end = uri[..qend].find('?').map_or(qend, |p| p);

    let newpath = join_path(&bus.dir, &uri[..end]);
    bus.dir.clear();
    bus.file.clear();
    bus.query.clear();
    let mut res = construct(&bus);
    if !newpath.is_empty() {
        // res always ends with '/'. Since bus.dir also starts with '/',
        // regardless of uri, newpath always starts with '/'.
        res.push_str(&newpath[1..]);
    }
    res.push_str(&uri[end..qend]);
    res
}