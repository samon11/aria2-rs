//! HTTP response handling, migrated from aria2 `HttpResponse.h` /
//! `HttpResponse.cc`, including the supporting `Checksum` and
//! `MetalinkHttpEntry` models.

use super::header::{HdKey, HttpHeader};
use super::request::HttpRequest;
use crate::message_digest::MessageDigest;
use crate::option::Options;

/// Mirrors aria2's `Checksum` class (Checksum.h). The digest is the raw byte
/// array of the hash value, not ascii hexadecimal notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checksum {
    hash_type: String,
    digest: Vec<u8>,
}

impl Checksum {
    pub fn new(hash_type: &str, digest: Vec<u8>) -> Self {
        Self {
            hash_type: hash_type.to_string(),
            digest,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.digest.is_empty()
    }

    pub fn get_hash_type(&self) -> &str {
        &self.hash_type
    }

    pub fn get_digest(&self) -> &[u8] {
        &self.digest
    }
}

/// Mirrors aria2's `MetalinkHttpEntry` struct (MetalinkHttpEntry.h).
#[derive(Debug, Clone)]
pub struct MetalinkHttpEntry {
    pub uri: String,
    pub pri: i32,
    pub pref: bool,
    pub geo: String,
}

impl Default for MetalinkHttpEntry {
    fn default() -> Self {
        Self::new()
    }
}

impl MetalinkHttpEntry {
    pub fn new() -> Self {
        Self {
            uri: String::new(),
            pri: 999999,
            pref: false,
            geo: String::new(),
        }
    }
}

/// Strips the characters in `DEFAULT_STRIP_CHARSET` ("\r\n\t ") from both
/// ends of `bytes[start..end]`, returning the stripped index range. Mirrors
/// C++ `util::stripIter`.
fn strip_range(bytes: &[u8], start: usize, end: usize) -> (usize, usize) {
    const STRIP: &[u8] = b"\r\n\t ";
    let mut start = start;
    let mut end = end;
    while start < end && STRIP.contains(&bytes[start]) {
        start += 1;
    }
    while end > start && STRIP.contains(&bytes[end - 1]) {
        end -= 1;
    }
    (start, end)
}

fn strip_to_string(bytes: &[u8], start: usize, end: usize) -> String {
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

/// Parses the next parameter of the form `name=value` (or bare `name`) from
/// `s`, starting at byte offset `first`, using `delim` as the parameter
/// separator. Returns the offset to resume parsing at, and the parameter if
/// one was found. Mirrors C++ `util::nextParam`.
fn next_param(s: &str, first: usize, delim: u8) -> (usize, Option<(String, String)>) {
    let bytes = s.as_bytes();
    let end = s.len();
    let mut first = first;
    while first != end {
        let mut last = first;
        let mut parmname_first = first;
        let mut parmname_last = first;
        let mut eq_found = false;
        while last != end {
            if bytes[last] == delim {
                break;
            } else if !eq_found && bytes[last] == b'=' {
                eq_found = true;
                parmname_first = first;
                parmname_last = last;
            }
            last += 1;
        }
        let mut namep: Option<(usize, usize)> = None;
        let mut valuep: Option<(usize, usize)> = None;
        if parmname_first == parmname_last {
            if !eq_found {
                namep = Some(strip_range(bytes, first, last));
            }
        } else {
            first = parmname_last + 1;
            namep = Some(strip_range(bytes, parmname_first, parmname_last));
            valuep = Some(strip_range(bytes, first, last));
        }
        if last != end {
            last += 1;
        }
        if let Some((ns, ne)) = namep {
            if ns != ne {
                let name = strip_to_string(bytes, ns, ne);
                let value = match valuep {
                    Some((vs, ve)) => strip_to_string(bytes, vs, ve),
                    None => String::new(),
                };
                return (last, Some((name, value)));
            }
        }
        first = last;
    }
    (end, None)
}

/// Parses a Metalink/HTTP Link header field value. Mirrors the anonymous
/// namespace `parseMetalinkHttpLink` in `HttpResponse.cc`. Returns `true` if
/// the entry is a duplicate URI and should be kept.
fn parse_metalink_http_link(result: &mut MetalinkHttpEntry, s: &str) -> bool {
    let bytes = s.as_bytes();
    let first = match bytes.iter().position(|&b| b == b'<') {
        Some(p) => p,
        None => return false,
    };
    let last = match bytes[first..].iter().position(|&b| b == b'>') {
        Some(p) => first + p,
        None => return false,
    };

    let (us, ue) = strip_range(bytes, first + 1, last);
    if us == ue {
        return false;
    }
    result.uri = strip_to_string(bytes, us, ue);

    // Start parsing parameters after the first ';' following the '>'.
    let mut pos = match bytes[last..].iter().position(|&b| b == b';') {
        Some(p) => last + p + 1,
        None => bytes.len(),
    };

    let mut ok = false;
    loop {
        let (next, param) = next_param(s, pos, b';');
        pos = next;
        let (name, value) = match param {
            Some(p) => p,
            None => break,
        };

        if value.is_empty() {
            if name == "pref" {
                result.pref = true;
            }
            continue;
        }

        if name == "rel" {
            ok = value == "duplicate";
            continue;
        }

        if name == "pri" {
            if let Some(pri_value) = parse_int_no_throw(&value) {
                if (1..=999999).contains(&pri_value) {
                    result.pri = pri_value;
                }
            }
            continue;
        }

        if name == "geo" {
            result.geo = value.to_ascii_lowercase();
            continue;
        }
    }
    ok
}

/// Parses a decimal integer, returning `None` on failure. Mirrors C++
/// `util::parseIntNoThrow` (strtol semantics: optional sign, digits, then
/// only trailing whitespace allowed; overflow fails).
fn parse_int_no_throw(s: &str) -> Option<i32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i32 = 0;
    let mut found = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add((bytes[i] - b'0') as i32))?;
        i += 1;
        found = true;
    }
    if !found {
        return None;
    }
    // Trailing characters must be whitespace (strtol endptr semantics).
    for &b in &bytes[i..] {
        if !b.is_ascii_whitespace() {
            return None;
        }
    }
    Some(if neg { -value } else { value })
}

/// Mirrors aria2's `HttpResponse` class.
#[derive(Default)]
pub struct HttpResponse {
    cuid: i64,
    http_request: Option<HttpRequest>,
    http_header: Option<HttpHeader>,
}

impl HttpResponse {
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates the response status code and headers.
    /// Returns `Ok(())` for valid responses, `Err(String)` for errors.
    /// Mirrors C++ `HttpResponse::validateResponse`.
    pub fn validate_response(&self) -> Result<(), String> {
        let header = self.http_header.as_ref().ok_or("No header")?;
        let status_code = header.get_status_code();
        match status_code {
            200 | 206 => {
                if !header.defined(HdKey::TransferEncoding as i32) {
                    // compare the received range against the requested range
                    if let Some(ref req) = self.http_request {
                        let response_range = header.get_range()?;
                        if !req.is_range_satisfied(&response_range) {
                            return Err(format!(
                                "Invalid range header: request [{}, {}] entity-length={}, \
                                 response [{}, {}] entity-length={}",
                                req.get_start_byte(),
                                req.get_end_byte(),
                                req.get_entity_length(),
                                response_range.start_byte,
                                response_range.end_byte,
                                response_range.entity_length
                            ));
                        }
                    }
                }
                return Ok(());
            }
            304 => {
                if let Some(ref req) = self.http_request {
                    if !req.conditional_request() {
                        return Err(
                            "Got 304 without If-Modified-Since or If-None-Match".to_string()
                        );
                    }
                }
                return Ok(());
            }
            300 | 301 | 302 | 303 | 307 | 308 => {
                if !header.defined(HdKey::Location as i32) {
                    return Err(format!(
                        "Location header must be specified for status code {}",
                        status_code
                    ));
                }
                return Ok(());
            }
            _ => {}
        }
        if status_code >= 400 {
            return Ok(());
        }
        Err(format!("Unexpected status {}", status_code))
    }

    /// Returns the filename from Content-Disposition or the request URI.
    /// Mirrors C++ `HttpResponse::determineFilename`.
    pub fn determine_filename(&self, _content_disposition_utf8: bool) -> String {
        let header = match &self.http_header {
            Some(h) => h,
            None => return String::new(),
        };
        let content_disposition = header.find(HdKey::ContentDisposition as i32);
        let filename = extract_content_disposition_filename(content_disposition);
        if filename.is_empty() {
            if let Some(ref req) = self.http_request {
                let file = percent_decode(req.get_file());
                if file.is_empty() {
                    return "download".to_string(); // Request::DEFAULT_FILE
                }
                return file;
            }
            return String::new();
        }
        filename
    }

    /// Processes a redirect response. Mirrors C++
    /// `HttpResponse::processRedirect`; a failed redirect is reported as
    /// `Err` (C++ throws `DlRetryEx`).
    pub fn process_redirect(&mut self) -> Result<String, String> {
        let redirect_uri = self.get_redirect_uri();
        let encoded = percent_encode_mini(&redirect_uri);
        let req = self.http_request.as_mut().ok_or("No request set")?;
        let inner = req.request.as_mut().ok_or("No request set")?;
        if !inner.redirect_uri(&encoded) {
            return Err(format!(
                "CUID#{} - Redirect to {} failed. It may not be a valid URI.",
                self.cuid,
                inner.get_current_uri()
            ));
        }
        Ok(encoded)
    }

    /// Returns the redirect URI from the Location header.
    pub fn get_redirect_uri(&self) -> String {
        self.http_header
            .as_ref()
            .map(|h| h.find(HdKey::Location as i32).to_string())
            .unwrap_or_default()
    }

    /// Returns `true` if the response indicates a redirect. Mirrors C++
    /// `HttpResponse::isRedirect`.
    pub fn is_redirect(&self) -> bool {
        let header = match &self.http_header {
            Some(h) => h,
            None => return false,
        };
        match header.get_status_code() {
            300 | 301 | 302 | 303 | 307 | 308 => {
                header.defined(HdKey::Location as i32)
            }
            _ => false,
        }
    }

    /// Returns `true` if Transfer-Encoding header is specified.
    pub fn is_transfer_encoding_specified(&self) -> bool {
        self.http_header
            .as_ref()
            .map(|h| h.defined(HdKey::TransferEncoding as i32))
            .unwrap_or(false)
    }

    /// Returns the Transfer-Encoding header value.
    pub fn get_transfer_encoding(&self) -> String {
        self.http_header
            .as_ref()
            .map(|h| h.find(HdKey::TransferEncoding as i32).to_string())
            .unwrap_or_default()
    }

    /// Returns the name of the stream filter that should decode the transfer
    /// encoding, or `None` if no decoding is required. Mirrors C++
    /// `HttpResponse::getTransferEncodingStreamFilter` (which returns a
    /// `ChunkedDecodingStreamFilter` for "chunked").
    pub fn get_transfer_encoding_stream_filter(&self) -> Option<&'static str> {
        // TODO Transfer-Encoding header field can contains multiple tokens. We
        // should parse the field and retrieve each token.
        if self.is_transfer_encoding_specified()
            && self.get_transfer_encoding().eq_ignore_ascii_case("chunked")
        {
            return Some("ChunkedDecodingStreamFilter");
        }
        None
    }

    /// Returns `true` if Content-Encoding header is specified.
    pub fn is_content_encoding_specified(&self) -> bool {
        self.http_header
            .as_ref()
            .map(|h| h.defined(HdKey::ContentEncoding as i32))
            .unwrap_or(false)
    }

    /// Returns the Content-Encoding header value.
    pub fn get_content_encoding(&self) -> String {
        self.http_header
            .as_ref()
            .map(|h| h.find(HdKey::ContentEncoding as i32).to_string())
            .unwrap_or_default()
    }

    /// Returns the name of the stream filter that should decode the content
    /// encoding, or `None` if no decoding is required. Mirrors C++
    /// `HttpResponse::getContentEncodingStreamFilter` (which returns a
    /// `GZipDecodingStreamFilter` for "gzip"/"deflate" when zlib support is
    /// available; the Rust crate always has it).
    pub fn get_content_encoding_stream_filter(&self) -> Option<&'static str> {
        let ce = self.get_content_encoding();
        if ce.eq_ignore_ascii_case("gzip") || ce.eq_ignore_ascii_case("deflate") {
            return Some("GZipDecodingStreamFilter");
        }
        None
    }

    /// Returns the content length from the range.
    pub fn get_content_length(&self) -> i64 {
        match &self.http_header {
            Some(h) => h.get_range().map(|r| r.get_content_length()).unwrap_or(0),
            None => 0,
        }
    }

    /// Returns the entity length from the range.
    pub fn get_entity_length(&self) -> i64 {
        match &self.http_header {
            Some(h) => h.get_range().map(|r| r.entity_length).unwrap_or(0),
            None => 0,
        }
    }

    /// Returns the content type (type/subtype, parameter stripped).
    pub fn get_content_type(&self) -> String {
        match &self.http_header {
            Some(h) => {
                let ctype = h.find(HdKey::ContentType as i32);
                match ctype.find(';') {
                    Some(pos) => ctype[..pos]
                        .trim_matches(|c: char| c == '\r' || c == '\n' || c == '\t' || c == ' ')
                        .to_string(),
                    None => ctype
                        .trim_matches(|c: char| c == '\r' || c == '\n' || c == '\t' || c == ' ')
                        .to_string(),
                }
            }
            None => String::new(),
        }
    }

    /// Returns `true` if the response supports persistent connections.
    pub fn supports_persistent_connection(&self) -> bool {
        self.http_header
            .as_ref()
            .map(|h| h.is_keep_alive())
            .unwrap_or(false)
    }

    /// Retrieves cookies from Set-Cookie headers.
    /// Returns the number of cookies stored. Mirrors C++
    /// `HttpResponse::retrieveCookie`.
    pub fn retrieve_cookie(&mut self) -> usize {
        let header = match &self.http_header {
            Some(h) => h,
            None => return 0,
        };
        let cookies: Vec<String> = header.equal_range(HdKey::SetCookie as i32).to_vec();
        let mut count = 0;
        if let Some(ref mut req) = self.http_request {
            // Get host and dir first to avoid borrow conflict
            let host = req.request.as_ref().map(|r| r.get_host().to_string()).unwrap_or_default();
            let dir = req.request.as_ref().map(|r| r.get_dir().to_string()).unwrap_or_default();
            let now = current_epoch_seconds();
            if let Some(ref mut cs) = req.cookie_storage {
                for cookie_str in &cookies {
                    if cs.parse_and_store(cookie_str, &host, &dir, now) {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// Parses the Digest header field and collects the valid checksums.
    /// Mirrors C++ `HttpResponse::getDigest`. Digest header field is defined
    /// by http://tools.ietf.org/html/rfc3230.
    pub fn get_digest(&self, result: &mut Vec<Checksum>) {
        let header = match &self.http_header {
            Some(h) => h,
            None => return,
        };
        for value in header.equal_range(HdKey::Digest as i32) {
            let mut itr = 0;
            loop {
                let (next, param) = next_param(value, itr, b',');
                itr = next;
                let (hash_type, digest) = match param {
                    Some(p) => p,
                    None => break,
                };

                let hash_type = hash_type.to_ascii_lowercase();
                let digest_bytes = match crate::base64::decode(&digest) {
                    Some(d) => d,
                    None => continue,
                };
                if !MessageDigest::supports(&hash_type)
                    || MessageDigest::get_digest_length(&hash_type) != digest_bytes.len()
                {
                    continue;
                }

                result.push(Checksum::new(&hash_type, digest_bytes));
            }
        }

        // Sort with HashTypeStronger: stronger hash types first.
        result.sort_by(|a, b| {
            if MessageDigest::is_stronger(a.get_hash_type(), b.get_hash_type()) {
                std::cmp::Ordering::Less
            } else if MessageDigest::is_stronger(b.get_hash_type(), a.get_hash_type()) {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        });
        // Drop groups of same-type checksums whose digests are not all equal.
        let mut temp = Vec::new();
        let mut i = 0;
        while i < result.len() {
            let mut ok = true;
            let mut j = i + 1;
            while j < result.len() {
                if result[i].get_hash_type() != result[j].get_hash_type() {
                    break;
                }
                if result[i].get_digest() != result[j].get_digest() {
                    ok = false;
                }
                j += 1;
            }
            if ok {
                temp.push(result[i].clone());
            }
            i = j;
        }
        *result = temp;
    }

    /// Parses the Link header field and collects the Metalink/HTTP entries.
    /// Mirrors C++ `HttpResponse::getMetalinKHttpEntries`. Metalink/HTTP is
    /// defined by http://tools.ietf.org/html/rfc6249 and the Link header
    /// field by http://tools.ietf.org/html/rfc5988.
    pub fn get_metalink_http_entries(
        &self,
        result: &mut Vec<MetalinkHttpEntry>,
        option: &Options,
    ) {
        let header = match &self.http_header {
            Some(h) => h,
            None => return,
        };
        for value in header.equal_range(HdKey::Link as i32) {
            let mut e = MetalinkHttpEntry::new();
            if parse_metalink_http_link(&mut e, value) {
                result.push(e);
            }
        }

        if !result.is_empty() {
            let mut locs: Vec<String> = Vec::new();
            if option.defined("metalink-location") {
                let loc = option.get_str("metalink-location");
                for part in loc.split(',') {
                    let trimmed = part
                        .trim_matches(|c: char| c == '\r' || c == '\n' || c == '\t' || c == ' ');
                    if !trimmed.is_empty() {
                        locs.push(trimmed.to_ascii_lowercase());
                    }
                }
            }
            for r in result.iter_mut() {
                if locs.iter().any(|l| *l == r.geo) {
                    r.pri -= 999999;
                }
            }
        }

        // std::sort with MetalinkHttpEntry::operator<: entries with pref=true
        // come first, then ascending pri. Rust's sort is stable, matching the
        // insertion-sort behavior of libstdc++ for equal elements.
        result.sort_by(|a, b| {
            if a.pref != b.pref {
                if a.pref {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                }
            } else {
                a.pri.cmp(&b.pri)
            }
        });
    }

    // --- Accessors ---

    pub fn get_status_code(&self) -> i32 {
        self.http_header
            .as_ref()
            .map(|h| h.get_status_code())
            .unwrap_or(0)
    }

    pub fn set_http_header(&mut self, header: HttpHeader) {
        self.http_header = Some(header);
    }

    pub fn get_http_header(&self) -> Option<&HttpHeader> {
        self.http_header.as_ref()
    }

    pub fn get_http_header_mut(&mut self) -> Option<&mut HttpHeader> {
        self.http_header.as_mut()
    }

    pub fn set_http_request(&mut self, request: HttpRequest) {
        self.http_request = Some(request);
    }

    pub fn get_http_request(&self) -> Option<&HttpRequest> {
        self.http_request.as_ref()
    }

    pub fn get_http_request_mut(&mut self) -> Option<&mut HttpRequest> {
        self.http_request.as_mut()
    }

    pub fn set_cuid(&mut self, cuid: i64) {
        self.cuid = cuid;
    }
}

/// Returns the current time in seconds since the Unix epoch. Mirrors C++
/// `Time::getTimeFromEpoch`.
fn current_epoch_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Extracts the filename from a Content-Disposition header value.
/// Mirrors `util::getContentDispositionFilename`.
fn extract_content_disposition_filename(header_value: &str) -> String {
    if header_value.is_empty() {
        return String::new();
    }

    // Look for filename= or filename*=
    let mut parts = header_value.split(';');
    // Skip the first part (the disposition type)
    parts.next();

    for part in parts {
        let part = part.trim_matches(|c: char| c == '\r' || c == '\n' || c == '\t' || c == ' ');
        if part.is_empty() {
            continue;
        }

        // Check for filename*= (RFC 2231)
        if let Some(val) = part.strip_prefix("filename*=") {
            let val = val.trim();
            // Format: charset'language'value
            if let Some(apos) = val.find('\'') {
                if let Some(apos2) = val[apos + 1..].find('\'') {
                    let encoded = &val[apos2 + 1 + apos + 1..];
                    return percent_decode(encoded);
                }
            }
            return val.to_string();
        }

        // Check for filename=
        if let Some(val) = part.strip_prefix("filename=") {
            let val = val.trim();
            // Remove surrounding quotes if present
            if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') {
                return val[1..val.len() - 1].to_string();
            }
            return val.to_string();
        }
    }

    String::new()
}

/// Minimal percent-decoder for ASCII subset.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                result.push(h << 4 | l);
                i += 3;
                continue;
            }
        }
        result.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&result).into_owned()
}

/// Percent-encodes control characters, non-ASCII bytes, and the characters
/// `"`, `<`, `>`. Mirrors C++ `util::percentEncodeMini`.
fn percent_encode_mini(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b <= 0x20 || b >= 0x7f || b == b'"' || b == b'<' || b == b'>' {
            result.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            result.push(HEX[(b >> 4) as usize] as char);
            result.push(HEX[(b & 0x0f) as usize] as char);
        } else {
            result.push(b as char);
        }
    }
    result
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}