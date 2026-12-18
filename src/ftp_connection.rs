//! FTP connection handling, migrated from aria2 `FtpConnection.h` /
//! `FtpConnection.cc`.
//!
//! This implementation uses in-memory buffers for testability instead of
//! real sockets.

use crate::auth_config::AuthConfig;

/// Maximum receive buffer size (64KB), mirroring C++ `MAX_RECV_BUFFER`.
const MAX_RECV_BUFFER: usize = 64 * 1024;

/// Mirrors aria2's `FtpConnection` class.
#[derive(Debug)]
pub struct FtpConnection {
    cuid: i64,
    auth_config: AuthConfig,
    /// The file from the request (percent-decoded as needed)
    file: String,
    /// Internal receive buffer
    strbuf: Vec<u8>,
    /// Send buffer (commands to be "sent")
    send_buffer: Vec<u8>,
    base_working_dir: String,
    /// FTP type: true = ASCII, false = Binary
    ascii_mode: bool,
}

impl FtpConnection {
    pub fn new(cuid: i64, auth_config: AuthConfig, file: &str) -> Self {
        Self {
            cuid,
            auth_config,
            file: file.to_string(),
            strbuf: Vec::new(),
            send_buffer: Vec::new(),
            base_working_dir: "/".to_string(),
            ascii_mode: false,
        }
    }

    /// Feeds raw bytes into the receive buffer (simulates socket read).
    /// Mirrors the buffer management of C++ `bulkReceiveResponse`: if the
    /// buffer would exceed MAX_RECV_BUFFER, a retryable error (DlRetryEx) is
    /// raised and nothing is appended.
    pub fn feed_data(&mut self, data: &[u8]) -> Result<(), FtpError> {
        if self.strbuf.len() + data.len() > MAX_RECV_BUFFER {
            return Err(FtpError::Retry(format!(
                "Max FTP recv buffer reached. length={}",
                self.strbuf.len() + data.len()
            )));
        }
        self.strbuf.extend_from_slice(data);
        Ok(())
    }

    /// Returns the bytes that would be sent (and clears the send buffer).
    pub fn take_sent_data(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.send_buffer)
    }

    /// Returns the current send buffer contents.
    pub fn get_send_buffer(&self) -> &[u8] {
        &self.send_buffer
    }

    /// Sends USER command.
    pub fn send_user(&mut self) {
        self.send_buffer.clear();
        let cmd = format!("USER {}\r\n", self.auth_config.get_user());
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends PASS command.
    pub fn send_pass(&mut self) {
        self.send_buffer.clear();
        let cmd = format!("PASS {}\r\n", self.auth_config.get_password());
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends TYPE command.
    pub fn send_type(&mut self) {
        self.send_buffer.clear();
        let mode = if self.ascii_mode { 'A' } else { 'I' };
        let cmd = format!("TYPE {}\r\n", mode);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends PWD command.
    pub fn send_pwd(&mut self) {
        self.send_buffer.clear();
        self.send_buffer.extend_from_slice(b"PWD\r\n");
    }

    /// Sends CWD command with percent-decoded directory.
    pub fn send_cwd(&mut self, dir: &str) {
        self.send_buffer.clear();
        let decoded = percent_decode(dir);
        let cmd = format!("CWD {}\r\n", decoded);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends MDTM command with percent-decoded filename.
    pub fn send_mdtm(&mut self) {
        self.send_buffer.clear();
        let decoded = percent_decode(&self.file);
        let cmd = format!("MDTM {}\r\n", decoded);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends SIZE command with percent-decoded filename.
    pub fn send_size(&mut self) {
        self.send_buffer.clear();
        let decoded = percent_decode(&self.file);
        let cmd = format!("SIZE {}\r\n", decoded);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends EPSV command.
    pub fn send_epsv(&mut self) {
        self.send_buffer.clear();
        self.send_buffer.extend_from_slice(b"EPSV\r\n");
    }

    /// Sends PASV command.
    pub fn send_pasv(&mut self) {
        self.send_buffer.clear();
        self.send_buffer.extend_from_slice(b"PASV\r\n");
    }

    /// Sends RETR command with percent-decoded filename.
    pub fn send_retr(&mut self) {
        self.send_buffer.clear();
        let decoded = percent_decode(&self.file);
        let cmd = format!("RETR {}\r\n", decoded);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Sends REST command.
    pub fn send_rest(&mut self, position: i64) {
        self.send_buffer.clear();
        let cmd = format!("REST {}\r\n", position);
        self.send_buffer.extend_from_slice(cmd.as_bytes());
    }

    /// Receives a response and returns the status code.
    /// Returns 0 if no complete response is available.
    pub fn receive_response(&mut self) -> Result<i32, FtpError> {
        let (status, _response) = self.bulk_receive_response()?;
        Ok(status)
    }

    /// Receives a SIZE response. Returns the status code and sets `size`.
    pub fn receive_size_response(&mut self, size: &mut i64) -> Result<i32, FtpError> {
        let (status, response) = self.bulk_receive_response()?;
        if status == 213 {
            // Parse "213 <size>\r\n": util::divide at the first space, both
            // parts stripped, then parseLLIntNoThrow; failure or negative
            // value is a fatal error.
            let response_str = String::from_utf8_lossy(&response);
            let after_space = match response_str.find(' ') {
                Some(p) => strip_chars(response_str.as_bytes().get(p + 1..).unwrap_or(&[])),
                None => String::new(),
            };
            match parse_ll_int_no_throw(&after_space) {
                Some(v) if v >= 0 => *size = v,
                _ => {
                    return Err(FtpError::Abort("Size must be positive integer".to_string()))
                }
            }
        }
        Ok(status)
    }

    /// Receives an MDTM response. Returns the status code and sets the
    /// timestamp if status is 213.
    /// The timestamp is in seconds since Unix epoch (GMT).
    pub fn receive_mdtm_response(&mut self) -> Result<(i32, Option<i64>), FtpError> {
        let (status, response) = self.bulk_receive_response()?;
        if status == 213 {
            let response_str = String::from_utf8_lossy(&response);
            // Parse "213 YYYYMMDDhhmmss" (millisecond part may follow with '.')
            let parts: Vec<&str> = response_str.splitn(2, ' ').collect();
            if parts.len() >= 2 {
                let time_str = parts[1].trim();
                // Extract just the first 14 characters (YYYYMMDDhhmmss)
                let time_part: String = time_str.chars().take(14).collect();
                if time_part.len() == 14 {
                    if let Ok(ts) = parse_ftp_timestamp(&time_part) {
                        return Ok((status, Some(ts)));
                    }
                }
            }
            return Ok((status, None));
        }
        Ok((status, None))
    }

    /// Receives an EPSV response. Returns the status code and sets `port`.
    pub fn receive_epsv_response(&mut self) -> Result<(i32, u16), FtpError> {
        let (status, response) = self.bulk_receive_response()?;
        let mut port = 0u16;
        if status == 229 {
            let response_str = String::from_utf8_lossy(&response);
            let left = response_str.find('(');
            let right = response_str.find(')');
            if let (Some(left), Some(right)) = (left, right) {
                if left <= right {
                    // splitIter(inner, '|', doStrip=true, allowEmpty=true)
                    let inner = &response_str[left + 1..right];
                    let parts: Vec<&str> = inner.split('|').collect();
                    if parts.len() == 5 {
                        let port_str = strip_chars(parts[3].as_bytes());
                        if let Some(p) = parse_ll_int_no_throw(&port_str) {
                            if p > 0 && p <= u16::MAX as i64 {
                                port = p as u16;
                            }
                        }
                    }
                }
            }
        }
        Ok((status, port))
    }

    /// Receives a PWD response. Returns the status code and sets `pwd`.
    pub fn receive_pwd_response(&mut self) -> Result<(i32, String), FtpError> {
        let (status, response) = self.bulk_receive_response()?;
        let mut pwd = String::new();
        if status == 257 {
            let response_str = String::from_utf8_lossy(&response);
            // Find the quoted directory: "..."
            if let Some(first_quote) = response_str.find('"') {
                if let Some(second_quote) = response_str[first_quote + 1..].find('"') {
                    pwd = response_str[first_quote + 1..first_quote + 1 + second_quote].to_string();
                } else {
                    return Err(FtpError::Abort("Invalid response".to_string()));
                }
            } else {
                return Err(FtpError::Abort("Invalid response".to_string()));
            }
        }
        Ok((status, pwd))
    }

    /// Receives a PASV response. Returns the status code and sets the
    /// (address, port) pair.
    pub fn receive_pasv_response(&mut self) -> Result<(i32, Option<(String, u16)>), FtpError> {
        let (status, response) = self.bulk_receive_response()?;
        let mut dest = None;
        if status == 227 {
            let response_str = String::from_utf8_lossy(&response);
            if let Some(p) = response_str.find('(') {
                if p >= 4 {
                    // Parse "(h1,h2,h3,h4,p1,p2)"
                    let rest = &response_str[p..];
                    if let Some(end) = rest.find(')') {
                        let inner = &rest[1..end];
                        let nums: Vec<&str> = inner.split(',').collect();
                        if nums.len() == 6 {
                            let h1: i32 = nums[0].parse().unwrap_or(0);
                            let h2: i32 = nums[1].parse().unwrap_or(0);
                            let h3: i32 = nums[2].parse().unwrap_or(0);
                            let h4: i32 = nums[3].parse().unwrap_or(0);
                            let p1: i32 = nums[4].parse().unwrap_or(0);
                            let p2: i32 = nums[5].parse().unwrap_or(0);
                            dest = Some((
                                format!("{}.{}.{}.{}", h1, h2, h3, h4),
                                (256 * p1 + p2) as u16,
                            ));
                        }
                    }
                }
            }
        }
        Ok((status, dest))
    }

    /// Sets the base working directory.
    pub fn set_base_working_dir(&mut self, dir: &str) {
        self.base_working_dir = dir.to_string();
    }

    /// Returns the base working directory.
    pub fn get_base_working_dir(&self) -> &str {
        &self.base_working_dir
    }

    /// Returns the user from the auth config.
    pub fn get_user(&self) -> &str {
        self.auth_config.get_user()
    }

    /// Sets ASCII mode.
    pub fn set_ascii_mode(&mut self, ascii: bool) {
        self.ascii_mode = ascii;
    }

    /// Internal: tries to extract a complete response from the buffer.
    fn bulk_receive_response(&mut self) -> Result<(i32, Vec<u8>), FtpError> {
        if self.strbuf.len() < 4 {
            return Ok((0, Vec::new()));
        }

        let status = get_status(&self.strbuf);
        if status == 0 {
            return Err(FtpError::Abort("Invalid response".to_string()));
        }

        if let Some(length) = find_end_of_response(status, &self.strbuf) {
            let response: Vec<u8> = self.strbuf.drain(..length).collect();
            Ok((status, response))
        } else {
            Ok((0, Vec::new()))
        }
    }
}

/// FTP error types.
#[derive(Debug)]
pub enum FtpError {
    /// Mirrors DlRetryEx - retryable error
    Retry(String),
    /// Mirrors DlAbortEx - fatal error
    Abort(String),
}

impl std::fmt::Display for FtpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FtpError::Retry(msg) => write!(f, "Retry: {}", msg),
            FtpError::Abort(msg) => write!(f, "Abort: {}", msg),
        }
    }
}

impl std::error::Error for FtpError {}

/// Extracts the status code from a response buffer.
/// Mirrors C++ `FtpConnection::getStatus`.
fn get_status(response: &[u8]) -> i32 {
    if response.len() < 4 {
        return 0;
    }
    // First 3 bytes must be digits
    if !response[0].is_ascii_digit()
        || !response[1].is_ascii_digit()
        || !response[2].is_ascii_digit()
    {
        return 0;
    }
    // 4th byte must be space or '-'
    if response[3] != b' ' && response[3] != b'-' {
        return 0;
    }
    let status_str = String::from_utf8_lossy(&response[..3]);
    status_str.parse().unwrap_or(0)
}

/// Finds the end of a response in the buffer.
/// Returns the length including \r\n, or None if incomplete.
/// Mirrors C++ `FtpConnection::findEndOfResponse`.
fn find_end_of_response(status: i32, buf: &[u8]) -> Option<usize> {
    if buf.len() <= 4 {
        return None;
    }

    // Check if 4th character is '-' (multi-line response)
    if buf[3] == b'-' {
        // Multi-line response: look for "\r\n<status> "
        let marker = format!("\r\n{} ", status);
        let marker_bytes = marker.as_bytes();

        // C++ searches the marker from the beginning of the buffer; bytes
        // 0..4 are "<status>-" here, so starting anywhere before the first
        // CRLF is equivalent.
        let mut pos = 0;
        while pos < buf.len() {
            if buf[pos..].starts_with(marker_bytes) {
                // Found the end marker, now find the next \r\n
                let after_marker = pos + marker_bytes.len();
                if let Some(rel) = find_crlf(&buf[after_marker..]) {
                    return Some(after_marker + rel + 2);
                }
                return None;
            }
            pos += 1;
        }
        None
    } else {
        // Single-line response: find first \r\n
        find_crlf(buf).map(|p| p + 2)
    }
}

/// Finds the position of \r\n in the buffer.
fn find_crlf(buf: &[u8]) -> Option<usize> {
    for i in 0..buf.len().saturating_sub(1) {
        if buf[i] == b'\r' && buf[i + 1] == b'\n' {
            return Some(i);
        }
    }
    None
}

/// Parses an FTP timestamp string (YYYYMMDDhhmmss) to Unix epoch seconds.
fn parse_ftp_timestamp(s: &str) -> Result<i64, String> {
    if s.len() != 14 {
        return Err("Invalid timestamp length".to_string());
    }

    let mut year: i64 = s[0..4].parse().map_err(|_| "Invalid year")?;
    let month: i64 = s[4..6].parse().map_err(|_| "Invalid month")?;
    let day: i64 = s[6..8].parse().map_err(|_| "Invalid day")?;
    let hour: i64 = s[8..10].parse().map_err(|_| "Invalid hour")?;
    let min: i64 = s[10..12].parse().map_err(|_| "Invalid minute")?;
    let sec: i64 = s[12..14].parse().map_err(|_| "Invalid second")?;

    // timegm normalizes tm_mon/tm_year (month is 0-based and may be out of
    // range; e.g. month 19 becomes July of the following year).
    let m = month - 1;
    year += m.div_euclid(12);
    let month = m.rem_euclid(12) + 1;

    // Use a simple algorithm to compute Unix timestamp
    // Days from epoch (1970-01-01)
    let mut days = 0i64;

    // Years
    for y in 1970..year {
        if is_leap_year(y) {
            days += 366;
        } else {
            days += 365;
        }
    }

    // Months in current year
    let days_in_month = [31, if is_leap_year(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 0..(month - 1) {
        days += days_in_month[m as usize];
    }

    // Days in current month
    days += day - 1;

    Ok(days * 86400 + hour * 3600 + min * 60 + sec)
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// Strips the DEFAULT_STRIP_CHARSET characters ("\r\n\t ") from both ends.
/// Mirrors C++ `util::stripIter` + string construction.
fn strip_chars(bytes: &[u8]) -> String {
    const STRIP: &[u8] = b"\r\n\t ";
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && STRIP.contains(&bytes[start]) {
        start += 1;
    }
    while end > start && STRIP.contains(&bytes[end - 1]) {
        end -= 1;
    }
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

/// Parses an integer the way C++ `parseLLIntNoThrow` does: strtoll prefix
/// parse; trailing characters must be whitespace; overflow fails.
fn parse_ll_int_no_throw(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        neg = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i64 = 0;
    let mut found = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add((bytes[i] - b'0') as i64))?;
        i += 1;
        found = true;
    }
    if !found {
        return None;
    }
    for &b in &bytes[i..] {
        if !b.is_ascii_whitespace() {
            return None;
        }
    }
    Some(if neg { -value } else { value })
}

/// Minimal percent-decoder.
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

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}