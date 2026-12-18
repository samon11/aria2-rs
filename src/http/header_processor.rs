//! HTTP header processor (state-machine parser), migrated from aria2
//! `HttpHeaderProcessor.h` / `HttpHeaderProcessor.cc`.

use super::header::{id_interesting_header, HdKey, HttpHeader};

/// Parser mode: client parses HTTP responses, server parses HTTP requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserKind {
    ClientParser,
    ServerParser,
}

/// Internal parser states, mirroring the C++ anonymous enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum State {
    PrevMethod = 0,
    Method = 1,
    PrevPath = 2,
    Path = 3,
    PrevReqVersion = 4,
    ReqVersion = 5,
    PrevResVersion = 6,
    ResVersion = 7,
    PrevStatusCode = 8,
    StatusCode = 9,
    PrevReasonPhrase = 10,
    ReasonPhrase = 11,
    PrevEol = 12,
    PrevFieldName = 13,
    FieldName = 14,
    PrevFieldValue = 15,
    FieldValue = 16,
    PrevEoh = 17,
    HeadersComplete = 18,
}

/// Incremental HTTP header parser. Mirrors aria2's `HttpHeaderProcessor`.
#[derive(Debug)]
pub struct HttpHeaderProcessor {
    mode: ParserKind,
    state: State,
    last_bytes_processed: usize,
    buf: Vec<u8>,
    last_field_name: Vec<u8>,
    last_field_hd_key: i32,
    result: HttpHeader,
    headers: Vec<u8>,
}

impl HttpHeaderProcessor {
    pub fn new(mode: ParserKind) -> Self {
        let state = if mode == ParserKind::ClientParser {
            State::PrevResVersion
        } else {
            State::PrevMethod
        };
        Self {
            mode,
            state,
            last_bytes_processed: 0,
            buf: Vec::new(),
            last_field_name: Vec::new(),
            last_field_hd_key: HdKey::MAX,
            result: HttpHeader::new(),
            headers: Vec::new(),
        }
    }

    /// Parses incoming data. Returns `true` if the end of the header is
    /// reached. Mirrors C++ `HttpHeaderProcessor::parse`.
    pub fn parse(&mut self, data: &[u8]) -> Result<bool, String> {
        self.last_bytes_processed = 0;
        let length = data.len();
        let mut i = 0;

        while i < length {
            let c = data[i];
            match self.state {
                State::PrevMethod => {
                    if is_lws(c) || is_crlf(c) {
                        return Err("Bad Request-Line: missing method".to_string());
                    }
                    i = get_token(&mut self.buf, data, i);
                    self.state = State::Method;
                }
                State::Method => {
                    if is_lws(c) {
                        let s = String::from_utf8_lossy(&self.buf).into_owned();
                        self.result.set_method(&s);
                        self.buf.clear();
                        self.state = State::PrevPath;
                        i += 1;
                        continue;
                    }
                    if is_crlf(c) {
                        return Err("Bad Request-Line: missing request-target".to_string());
                    }
                    i = get_token(&mut self.buf, data, i);
                }
                State::PrevPath => {
                    if is_crlf(c) {
                        return Err("Bad Request-Line: missing request-target".to_string());
                    }
                    if is_lws(c) {
                        i += 1;
                        continue;
                    }
                    i = get_token(&mut self.buf, data, i);
                    self.state = State::Path;
                }
                State::Path => {
                    if is_lws(c) {
                        let s = String::from_utf8_lossy(&self.buf).into_owned();
                        self.result.set_request_path(&s);
                        self.buf.clear();
                        self.state = State::PrevReqVersion;
                        i += 1;
                        continue;
                    }
                    if is_crlf(c) {
                        return Err("Bad Request-Line: missing HTTP-version".to_string());
                    }
                    i = get_token(&mut self.buf, data, i);
                }
                State::PrevReqVersion => {
                    if is_crlf(c) {
                        return Err("Bad Request-Line: missing HTTP-version".to_string());
                    }
                    if is_lws(c) {
                        i += 1;
                        continue;
                    }
                    i = get_token(&mut self.buf, data, i);
                    self.state = State::ReqVersion;
                }
                State::ReqVersion => {
                    if is_crlf(c) {
                        let s = String::from_utf8_lossy(&self.buf).into_owned();
                        self.result.set_version(&s);
                        self.buf.clear();
                        self.state = if c == b'\n' {
                            State::PrevFieldName
                        } else {
                            State::PrevEol
                        };
                        i += 1;
                        continue;
                    }
                    if is_lws(c) {
                        return Err("Bad Request-Line: LWS after HTTP-version".to_string());
                    }
                    i = get_token(&mut self.buf, data, i);
                }
                State::PrevResVersion => {
                    if is_lws(c) || is_crlf(c) {
                        return Err("Bad Status-Line: missing HTTP-version".to_string());
                    }
                    i = get_token(&mut self.buf, data, i);
                    self.state = State::ResVersion;
                }
                State::ResVersion => {
                    if is_lws(c) {
                        let s = String::from_utf8_lossy(&self.buf).into_owned();
                        self.result.set_version(&s);
                        self.buf.clear();
                        self.state = State::PrevStatusCode;
                        i += 1;
                        continue;
                    }
                    if is_crlf(c) {
                        return Err("Bad Status-Line: missing status-code".to_string());
                    }
                    // accumulate token
                    i += 1;
                }
                State::PrevStatusCode => {
                    if is_crlf(c) {
                        return Err("Bad Status-Line: missing status-code".to_string());
                    }
                    if !is_lws(c) {
                        self.state = State::StatusCode;
                        i = get_token(&mut self.buf, data, i);
                    } else {
                        i += 1;
                    }
                }
                State::StatusCode => {
                    if !is_lws(c) && !is_crlf(c) {
                        i = get_token(&mut self.buf, data, i);
                        continue;
                    }
                    // Process the status code
                    let status_code = if self.buf.len() == 3
                        && self.buf.iter().all(|b| b.is_ascii_digit())
                    {
                        let s = String::from_utf8_lossy(&self.buf);
                        s.parse::<i32>().unwrap_or(-1)
                    } else {
                        -1
                    };
                    if status_code < 100 {
                        return Err("Bad status code: bad status-code".to_string());
                    }
                    self.result.set_status_code(status_code);
                    self.buf.clear();
                    if c == b'\r' {
                        self.state = State::PrevEol;
                    } else if c == b'\n' {
                        self.state = State::PrevFieldName;
                    } else {
                        self.state = State::PrevReasonPhrase;
                    }
                    i += 1;
                }
                State::PrevReasonPhrase => {
                    if is_crlf(c) {
                        self.state = if c == b'\n' {
                            State::PrevFieldName
                        } else {
                            State::PrevEol
                        };
                        i += 1;
                        continue;
                    }
                    if is_lws(c) {
                        i += 1;
                        continue;
                    }
                    self.state = State::ReasonPhrase;
                    i = get_text(&mut self.buf, data, i);
                }
                State::ReasonPhrase => {
                    if is_crlf(c) {
                        let s = String::from_utf8_lossy(&self.buf).into_owned();
                        self.result.set_reason_phrase(&s);
                        self.buf.clear();
                        self.state = if c == b'\n' {
                            State::PrevFieldName
                        } else {
                            State::PrevEol
                        };
                        i += 1;
                        continue;
                    }
                    i = get_text(&mut self.buf, data, i);
                }
                State::PrevEol => {
                    if c != b'\n' {
                        return Err("Bad HTTP header: missing LF".to_string());
                    }
                    self.state = State::PrevFieldName;
                    i += 1;
                }
                State::PrevFieldName => {
                    if is_lws(c) {
                        if self.last_field_name.is_empty() {
                            return Err("Bad HTTP header: field name starts with LWS".to_string());
                        }
                        // Multi-line header continuation
                        self.state = State::FieldValue;
                        i += 1;
                        continue;
                    }

                    if !self.last_field_name.is_empty() {
                        if self.last_field_hd_key != HdKey::MAX {
                            let val = String::from_utf8_lossy(&self.buf).into_owned();
                            let trimmed = val.trim().to_string();
                            self.result.put(self.last_field_hd_key, &trimmed);
                        }
                        self.last_field_name.clear();
                        self.last_field_hd_key = HdKey::MAX;
                        self.buf.clear();
                    }

                    if c == b'\n' {
                        self.state = State::HeadersComplete;
                        i += 1;
                        break;
                    }
                    if c == b'\r' {
                        self.state = State::PrevEoh;
                        i += 1;
                        continue;
                    }
                    if c == b':' {
                        return Err("Bad HTTP header: field name starts with ':'".to_string());
                    }
                    self.state = State::FieldName;
                    i = get_field_name_token(&mut self.last_field_name, data, i);
                }
                State::FieldName => {
                    if is_lws(c) || is_crlf(c) {
                        return Err("Bad HTTP header: missing ':'".to_string());
                    }
                    if c == b':' {
                        let name = String::from_utf8_lossy(&self.last_field_name)
                            .to_ascii_lowercase();
                        self.last_field_hd_key = id_interesting_header(&name);
                        self.state = State::PrevFieldValue;
                        i += 1;
                        continue;
                    }
                    i = get_field_name_token(&mut self.last_field_name, data, i);
                }
                State::PrevFieldValue => {
                    if c == b'\r' {
                        self.state = State::PrevEol;
                        i += 1;
                        continue;
                    }
                    if c == b'\n' {
                        self.state = State::PrevFieldName;
                        i += 1;
                        continue;
                    }
                    if is_lws(c) {
                        i += 1;
                        continue;
                    }
                    self.state = State::FieldValue;
                    if self.last_field_hd_key == HdKey::MAX {
                        i = ignore_text(&mut self.buf, data, i);
                    } else {
                        i = get_text(&mut self.buf, data, i);
                    }
                }
                State::FieldValue => {
                    if c == b'\r' {
                        self.state = State::PrevEol;
                        i += 1;
                        continue;
                    }
                    if c == b'\n' {
                        self.state = State::PrevFieldName;
                        i += 1;
                        continue;
                    }
                    if self.last_field_hd_key == HdKey::MAX {
                        i = ignore_text(&mut self.buf, data, i);
                    } else {
                        i = get_text(&mut self.buf, data, i);
                    }
                }
                State::PrevEoh => {
                    if c != b'\n' {
                        return Err("Bad HTTP header: missing LF at the end of the header".to_string());
                    }
                    self.state = State::HeadersComplete;
                    i += 1;
                }
                State::HeadersComplete => {
                    // Should not happen inside the loop, but handle gracefully
                    break;
                }
            }
        }

        // Check size limits
        if self.last_field_name.len() > 1024 || self.buf.len() > 8192 {
            return Err("Too large HTTP header".to_string());
        }

        self.last_bytes_processed = i;
        self.headers.extend_from_slice(&data[..i]);

        if self.state != State::HeadersComplete {
            return Ok(false);
        }

        // If both transfer-encoding and content-length/content-range are
        // present, remove content-length and content-range.
        if self.result.defined(HdKey::TransferEncoding as i32) {
            self.result.remove(HdKey::ContentLength as i32);
            self.result.remove(HdKey::ContentRange as i32);
        }

        Ok(true)
    }

    /// Convenience: parse a string slice.
    pub fn parse_str(&mut self, data: &str) -> Result<bool, String> {
        self.parse(data.as_bytes())
    }

    /// Returns the number of bytes processed in the last invocation of
    /// [`parse`](Self::parse).
    pub fn get_last_bytes_processed(&self) -> usize {
        self.last_bytes_processed
    }

    /// Returns the parsed header. Takes ownership (mirrors C++
    /// `getResult` which returns `unique_ptr`).
    pub fn get_result(&mut self) -> HttpHeader {
        std::mem::replace(&mut self.result, HttpHeader::new())
    }

    /// Returns the raw header string as seen so far.
    pub fn get_header_string(&self) -> String {
        String::from_utf8_lossy(&self.headers).into_owned()
    }

    /// Resets internal state for the next header processing.
    pub fn clear(&mut self) {
        self.state = if self.mode == ParserKind::ClientParser {
            State::PrevResVersion
        } else {
            State::PrevMethod
        };
        self.last_bytes_processed = 0;
        self.buf.clear();
        self.last_field_name.clear();
        self.last_field_hd_key = HdKey::MAX;
        self.result = HttpHeader::new();
        self.headers.clear();
    }
}

/// Returns `true` if `c` is LWS (space or horizontal tab).
fn is_lws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// Returns `true` if `c` is CR or LF.
fn is_crlf(c: u8) -> bool {
    c == b'\r' || c == b'\n'
}

/// Appends bytes from `data[off..]` until LWS or CRLF, returns index of
/// last consumed byte + 1 (i.e., the position after the token).
fn get_token(buf: &mut Vec<u8>, data: &[u8], off: usize) -> usize {
    let mut j = off;
    while j < data.len() && !is_lws(data[j]) && !is_crlf(data[j]) {
        buf.push(data[j]);
        j += 1;
    }
    j
}

/// Like [`get_token`] but also stops at `:`.
fn get_field_name_token(buf: &mut Vec<u8>, data: &[u8], off: usize) -> usize {
    let mut j = off;
    while j < data.len() && data[j] != b':' && !is_lws(data[j]) && !is_crlf(data[j]) {
        buf.push(data[j]);
        j += 1;
    }
    j
}

/// Appends bytes from `data[off..]` until CRLF, returns position after.
fn get_text(buf: &mut Vec<u8>, data: &[u8], off: usize) -> usize {
    let mut j = off;
    while j < data.len() && !is_crlf(data[j]) {
        buf.push(data[j]);
        j += 1;
    }
    j
}

/// Skips bytes from `data[off..]` until CRLF, returns position after.
fn ignore_text(_buf: &mut Vec<u8>, data: &[u8], off: usize) -> usize {
    let mut j = off;
    while j < data.len() && !is_crlf(data[j]) {
        j += 1;
    }
    j
}