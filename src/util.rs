//! Migrated from aria2 `util.h` / `util.cc`.
//!
//! Utility functions shared across the library. C++ iterator-pair arguments
//! become `&str` / `&[u8]` arguments, out-parameters become return values, and
//! C++ exceptions become `Result`/`Option` return values.

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::bitfield::bitfield as bf;
use crate::bitfield_man::BitfieldMan;
use crate::disk_writer::DiskWriter;
use crate::file_entry::FileEntry;

// ---------------------------------------------------------------------------
// Small character / byte helpers
// ---------------------------------------------------------------------------

fn in_range(c: u8, lo: u8, hi: u8) -> bool {
    c >= lo && c <= hi
}

fn is_alpha(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

fn is_hex_digit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

fn is_lws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn is_iso8859p1(c: u8) -> bool {
    in_range(c, 0x20, 0x7e) || c >= 0xa0
}

/// The default character set trimmed by [`strip`] / [`strip_with`].
pub const DEFAULT_STRIP_CHARSET: &[u8] = b"\r\n\t ";

fn in_rfc3986_unreserved(c: u8) -> bool {
    is_alpha(c) || is_digit(c) || matches!(c, b'-' | b'.' | b'_' | b'~')
}

fn in_rfc2978_mime_charset(c: u8) -> bool {
    is_alpha(c)
        || is_digit(c)
        || matches!(
            c,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'+' | b'-' | b'^' | b'_' | b'`'
                | b'{' | b'}' | b'~'
        )
}

fn in_rfc2616_http_token(c: u8) -> bool {
    is_alpha(c)
        || is_digit(c)
        || matches!(
            c,
            b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'^'
                | b'_' | b'`' | b'|' | b'~'
        )
}

fn in_rfc5987_attr_char(c: u8) -> bool {
    in_rfc2616_http_token(c) && c != b'*' && c != b'\'' && c != b'%'
}

fn in_percent_encode_mini(c: u8) -> bool {
    c > 0x20 && c < 0x7f && c != b'"' && c != b'<' && c != b'>'
}

fn to_upper_char(c: u8) -> u8 {
    if c.is_ascii_lowercase() {
        c - 32
    } else {
        c
    }
}

fn to_lower_char(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + 32
    } else {
        c
    }
}

fn hex_char_to_uint(ch: u8) -> u8 {
    if b'a' <= ch && ch <= b'f' {
        ch - b'a' + 10
    } else if b'A' <= ch && ch <= b'F' {
        ch - b'A' + 10
    } else if b'0' <= ch && ch <= b'9' {
        ch - b'0'
    } else {
        255
    }
}

// ---------------------------------------------------------------------------
// strip / lstrip / divide / split
// ---------------------------------------------------------------------------

/// Returns the trimmed slice of `s` using the given character set (both ends).
pub fn strip_iter<'a>(s: &'a str, chars: &[u8]) -> &'a str {
    let b = s.as_bytes();
    let mut first = 0;
    while first < b.len() && chars.contains(&b[first]) {
        first += 1;
    }
    if first == b.len() {
        return &s[first..];
    }
    let mut last = b.len() - 1;
    while last != first && chars.contains(&b[last]) {
        last -= 1;
    }
    &s[first..=last]
}

/// Trims leading and trailing characters in the default strip set.
pub fn strip(s: &str) -> String {
    strip_iter(s, DEFAULT_STRIP_CHARSET).to_string()
}

/// Trims leading and trailing characters in `chars`.
pub fn strip_with(s: &str, chars: &[u8]) -> String {
    strip_iter(s, chars).to_string()
}

fn strip_range(b: &[u8], first: usize, last: usize) -> (usize, usize) {
    let mut a = first;
    while a < last && DEFAULT_STRIP_CHARSET.contains(&b[a]) {
        a += 1;
    }
    let mut e = last;
    while e > a && DEFAULT_STRIP_CHARSET.contains(&b[e - 1]) {
        e -= 1;
    }
    (a, e)
}

/// Trims leading characters in the default strip set (trailing kept).
pub fn lstrip_iter<'a>(s: &'a str, chars: &[u8]) -> &'a str {
    let b = s.as_bytes();
    let mut first = 0;
    while first < b.len() && chars.contains(&b[first]) {
        first += 1;
    }
    &s[first..]
}

pub fn lstrip(s: &str) -> &str {
    lstrip_iter(s, DEFAULT_STRIP_CHARSET)
}

/// Trims leading occurrences of the single character `ch`.
pub fn lstrip_char<'a>(s: &'a str, ch: u8) -> &'a str {
    let b = s.as_bytes();
    let mut first = 0;
    while first < b.len() && b[first] == ch {
        first += 1;
    }
    &s[first..]
}

/// Splits `s` at the first `delim`, returning `(key, value)`. When `do_strip`
/// is set, both halves are trimmed. Mirrors C++ `util::divide`.
pub fn divide(s: &str, delim: u8, do_strip: bool) -> (String, String) {
    let b = s.as_bytes();
    match b.iter().position(|&c| c == delim) {
        None => {
            if do_strip {
                (strip_iter(s, DEFAULT_STRIP_CHARSET).to_string(), String::new())
            } else {
                (s.to_string(), String::new())
            }
        }
        Some(dpos) => {
            let key = &s[..dpos];
            let val = &s[dpos + 1..];
            if do_strip {
                (
                    strip_iter(key, DEFAULT_STRIP_CHARSET).to_string(),
                    strip_iter(val, DEFAULT_STRIP_CHARSET).to_string(),
                )
            } else {
                (key.to_string(), val.to_string())
            }
        }
    }
}

/// Splits `s` on `delim`, appending each token. Mirrors C++ `util::split`.
pub fn split(s: &str, delim: u8, do_strip: bool, allow_empty: bool) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let j = match b[i..].iter().position(|&c| c == delim) {
            Some(p) => i + p,
            None => b.len(),
        };
        let (pf, pl) = if do_strip {
            strip_range(b, i, j)
        } else {
            (i, j)
        };
        if allow_empty || pf != pl {
            out.push(String::from_utf8_lossy(&b[pf..pl]).into_owned());
        }
        i = j;
        if j != b.len() {
            i += 1;
        }
    }
    if allow_empty && (b.is_empty() || b[b.len() - 1] == delim) {
        out.push(String::new());
    }
    out
}

/// Splits on any of the characters in `delims`. Mirrors `util::splitIterM`.
pub fn split_iter_m(
    s: &str,
    delims: &[u8],
    do_strip: bool,
    allow_empty: bool,
) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let mut j = i;
        while j < b.len() && !delims.contains(&b[j]) {
            j += 1;
        }
        let (pf, pl) = if do_strip {
            strip_range(b, i, j)
        } else {
            (i, j)
        };
        if allow_empty || pf != pl {
            out.push(String::from_utf8_lossy(&b[pf..pl]).into_owned());
        }
        i = j;
        if j != b.len() {
            i += 1;
        }
    }
    if allow_empty && (b.is_empty() || delims.contains(&b[b.len() - 1])) {
        out.push(String::new());
    }
    out
}

// ---------------------------------------------------------------------------
// comparison helpers
// ---------------------------------------------------------------------------

fn strieq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).all(|(&x, &y)| to_lower_char(x) == to_lower_char(y))
}

fn istarts_with_bytes(target: &[u8], part: &[u8]) -> bool {
    if target.len() < part.len() {
        return false;
    }
    target[..part.len()]
        .iter()
        .zip(part.iter())
        .all(|(&x, &y)| to_lower_char(x) == to_lower_char(y))
}

fn iends_with_bytes(target: &[u8], part: &[u8]) -> bool {
    if target.len() < part.len() {
        return false;
    }
    let start = target.len() - part.len();
    target[start..]
        .iter()
        .zip(part.iter())
        .all(|(&x, &y)| to_lower_char(x) == to_lower_char(y))
}

/// Case-sensitive string equality.
pub fn streq(a: &str, b: &str) -> bool {
    a == b
}

/// Case-insensitive string equality.
pub fn strieq(a: &str, b: &str) -> bool {
    strieq_bytes(a.as_bytes(), b.as_bytes())
}

/// Case-insensitive substring search; returns the byte offset of the first
/// match, or `None`.
pub fn strifind(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() {
        return Some(0);
    }
    if h.len() < n.len() {
        return None;
    }
    for i in 0..=(h.len() - n.len()) {
        if strieq_bytes(&h[i..i + n.len()], n) {
            return Some(i);
        }
    }
    None
}

/// True when `part` is a suffix of `target`.
pub fn ends_with(target: &str, part: &str) -> bool {
    target.ends_with(part)
}

/// Case-insensitive suffix test.
pub fn iends_with(target: &str, part: &str) -> bool {
    iends_with_bytes(target.as_bytes(), part.as_bytes())
}

/// True when `part` is a prefix of `target`.
pub fn starts_with(target: &str, part: &str) -> bool {
    target.starts_with(part)
}

/// Case-insensitive prefix test.
pub fn istarts_with(target: &str, part: &str) -> bool {
    istarts_with_bytes(target.as_bytes(), part.as_bytes())
}

/// Replaces all occurrences of `oldstr` in `target` with `newstr`.
pub fn replace(target: &str, oldstr: &str, newstr: &str) -> String {
    if target.is_empty() || oldstr.is_empty() {
        return target.to_string();
    }
    target.replace(oldstr, newstr)
}

// ---------------------------------------------------------------------------
// hex / random
// ---------------------------------------------------------------------------

/// Converts raw bytes to a lowercase hex string.
pub fn to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// Converts a hex string to raw bytes. Returns `None` on odd length or any
/// non-hex character.
pub fn from_hex(hex_str: &str) -> Option<Vec<u8>> {
    let b = hex_str.as_bytes();
    let mut out = Vec::with_capacity(b.len() / 2);
    if b.len() % 2 != 0 {
        // C++ fromHex returns an empty string for odd-length input.
        return Some(out);
    }
    let mut i = 0;
    while i < b.len() {
        let high = hex_char_to_uint(b[i]);
        let low = hex_char_to_uint(b[i + 1]);
        if high == 255 || low == 255 {
            // C++ fromHex clears dest and returns empty for invalid input.
            return Some(Vec::new());
        }
        out.push(high * 16 + low);
        i += 2;
    }
    Some(out)
}

/// Fills `buf` with random bytes.
pub fn generate_random_data(buf: &mut [u8]) {
    crate::simple_randomizer::get_random_bytes(buf);
}

// ---------------------------------------------------------------------------
// case conversion
// ---------------------------------------------------------------------------

/// Returns an ASCII-uppercased copy.
pub fn to_upper(src: &str) -> String {
    src.as_bytes().iter().map(|&c| to_upper_char(c) as char).collect()
}

/// Returns an ASCII-lowercased copy.
pub fn to_lower(src: &str) -> String {
    src.as_bytes().iter().map(|&c| to_lower_char(c) as char).collect()
}

/// ASCII-uppercases `s` in place.
pub fn uppercase(s: &mut String) {
    let old = std::mem::take(s);
    *s = to_upper(&old);
}

/// ASCII-lowercases `s` in place.
pub fn lowercase(s: &mut String) {
    let old = std::mem::take(s);
    *s = to_lower(&old);
}

// ---------------------------------------------------------------------------
// percent encoding / decoding
// ---------------------------------------------------------------------------

/// Decodes `%XX` escapes, leaving everything else untouched.
pub fn percent_decode(b: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && is_hex_digit(b[i + 1]) && is_hex_digit(b[i + 2]) {
            result.push(hex_char_to_uint(b[i + 1]) * 16 + hex_char_to_uint(b[i + 2]));
            i += 3;
        } else {
            result.push(b[i]);
            i += 1;
        }
    }
    result
}

/// Percent-encodes everything except RFC 3986 unreserved characters.
pub fn percent_encode(target: &str) -> String {
    if target
        .bytes()
        .all(|c| in_rfc3986_unreserved(c as u8))
    {
        return target.to_string();
    }
    let mut dest = String::new();
    for &c in target.as_bytes() {
        if in_rfc3986_unreserved(c) {
            dest.push(c as char);
        } else {
            dest.push_str(&format!("%{:02X}", c));
        }
    }
    dest
}

/// Minimal percent encoder used for RFC 5987 parameter values.
pub fn percent_encode_mini(src: &[u8]) -> String {
    if src.iter().all(|&c| in_percent_encode_mini(c)) {
        return String::from_utf8_lossy(src).into_owned();
    }
    let mut result = String::new();
    for &c in src {
        if !in_percent_encode_mini(c) {
            result.push_str(&format!("%{:02X}", c));
        } else {
            result.push(c as char);
        }
    }
    result
}

/// Escapes HTML-sensitive characters.
pub fn html_escape(src: &str) -> String {
    let mut dest = String::with_capacity(src.len());
    for c in src.chars() {
        match c {
            '<' => dest.push_str("&lt;"),
            '>' => dest.push_str("&gt;"),
            '&' => dest.push_str("&amp;"),
            '\'' => dest.push_str("&#39;"),
            '"' => dest.push_str("&quot;"),
            _ => dest.push(c),
        }
    }
    dest
}

// ---------------------------------------------------------------------------
// integer formatting
// ---------------------------------------------------------------------------

/// Formats an integer as a decimal string with optional comma separators.
///
/// Note: mirroring the C++ template, passing a negative value performs
/// unsigned-style digit extraction on the (signed) value, producing quirky
/// output such as `"/.-,+"` for `-12345`.
pub fn uitos(n: i64, comma: bool) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut i = 0usize;
    let mut t = n;
    while t != 0 {
        t /= 10;
        i += 1;
    }
    if comma {
        i += (i - 1) / 3;
    }
    let mut res = vec![0u8; i];
    let mut idx = i as isize - 1;
    let mut j = 0usize;
    let mut v = n;
    while v != 0 {
        let d = (v % 10) as i32;
        res[idx as usize] = (d + 48) as u8;
        if comma && idx > 1 && (j + 1) % 3 == 0 {
            idx -= 1;
            res[idx as usize] = b',';
        }
        idx -= 1;
        j += 1;
        v /= 10;
    }
    String::from_utf8_lossy(&res).into_owned()
}

/// Formats a signed integer, handling `INT64_MIN` specially.
pub fn itos(value: i64, comma: bool) -> String {
    if value < 0 {
        if value == i64::MIN {
            return if comma {
                "-9,223,372,036,854,775,808".to_string()
            } else {
                "-9223372036854775808".to_string()
            };
        }
        format!("-{}", uitos(-value, comma))
    } else {
        uitos(value, comma)
    }
}

/// Formats a duration in seconds as a compact `h/m/s` string.
pub fn secfmt(sec: i64) -> String {
    let tsec = sec;
    let mut sec = sec;
    let mut s = String::new();
    if sec >= 3600 {
        s.push_str(&format!("{}h", sec / 3600));
        sec %= 3600;
    }
    if sec >= 60 {
        s.push_str(&format!("{}m", sec / 60));
        sec %= 60;
    }
    if sec != 0 || tsec == 0 {
        s.push_str(&format!("{}s", sec));
    }
    s
}

// ---------------------------------------------------------------------------
// number parsing
// ---------------------------------------------------------------------------

/// Parses a 32-bit signed integer, tolerating surrounding whitespace.
pub fn parse_int_no_throw(s: &str) -> Option<i32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<i32>().ok()
}

/// Parses an unsigned 32-bit integer in the valid range `[0, INT32_MAX]`.
pub fn parse_uint_no_throw(s: &str) -> Option<u32> {
    let t = parse_int_no_throw(s)?;
    if t >= 0 {
        Some(t as u32)
    } else {
        None
    }
}

/// Parses a 64-bit signed integer, tolerating surrounding whitespace.
pub fn parse_ll_int_no_throw(s: &str) -> Option<i64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<i64>().ok()
}

/// Parses a floating point number, tolerating surrounding whitespace.
pub fn parse_double_no_throw(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

/// Parses a comma-separated list of integer segments such as `"1,3-8,10"`.
pub fn parse_int_segments(src: &str) -> Result<crate::seg_list::SegList<i32>, String> {
    let b = src.as_bytes();
    let mut sgl = crate::seg_list::SegList::new_i32();
    let mut i = 0usize;
    while i < b.len() {
        let j = match b[i..].iter().position(|&c| c == b',') {
            Some(p) => i + p,
            None => b.len(),
        };
        if j == i {
            i += 1;
            continue;
        }
        // find '-' within [i, j)
        let p = b[i..j].iter().position(|&c| c == b'-').map(|q| i + q);
        match p {
            None => {
                // p == j : single value
                let a = parse_int_no_throw(&src[i..j])
                    .ok_or_else(|| format!("Bad range {}", &src[i..j]))?;
                sgl.add_i32(a, a + 1);
            }
            Some(pi) if pi == i || pi + 1 == j => {
                return Err(format!("Incomplete range {}", &src[i..j]));
            }
            Some(pi) => {
                let a = parse_int_no_throw(&src[i..pi])
                    .ok_or_else(|| format!("Bad range {}", &src[i..j]))?;
                let bval = parse_int_no_throw(&src[pi + 1..j])
                    .ok_or_else(|| format!("Bad range {}", &src[i..j]))?;
                sgl.add_i32(a, bval + 1);
            }
        }
        if j == b.len() {
            break;
        }
        i = j + 1;
    }
    Ok(sgl)
}

// ---------------------------------------------------------------------------
// size formatting
// ---------------------------------------------------------------------------

const K: i64 = 1024;
const M: i64 = 1024 * 1024;

/// Parses a number with an optional K/M suffix into bytes.
pub fn get_real_size(size_with_unit: &str) -> Result<i64, String> {
    let p = size_with_unit
        .find(|c| matches!(c, 'K' | 'M' | 'k' | 'm'));
    let (size, mult): (&str, i64) = match p {
        None => (size_with_unit, 1),
        Some(idx) => {
            let mult = match size_with_unit.as_bytes()[idx] {
                b'K' | b'k' => K,
                b'M' | b'm' => M,
                _ => 1,
            };
            (&size_with_unit[..idx], mult)
        }
    };
    let v = parse_ll_int_no_throw(size)
        .ok_or_else(|| format!("Bad or negative value detected: {}", size_with_unit))?;
    if v < 0 {
        return Err(format!("Bad or negative value detected: {}", size_with_unit));
    }
    if i64::MAX / mult < v {
        return Err("Integer conversion failure: overflow/underflow".to_string());
    }
    Ok(v * mult)
}

/// Formats a byte count with Ki/Mi/Gi units.
pub fn abbrev_size(size: i64) -> String {
    const UNITS: [&str; 4] = ["", "Ki", "Mi", "Gi"];
    let mut t = size;
    let mut uidx = 0usize;
    let mut r = 0i64;
    while t >= K && uidx + 1 < UNITS.len() {
        r = t % K;
        t = t / K;
        uidx += 1;
    }
    if uidx + 1 < UNITS.len() && t >= 922 {
        uidx += 1;
        r = t;
        t = 0;
    }
    let mut res = itos(t, true);
    if t < 10 && uidx > 0 {
        res.push('.');
        res.push_str(&itos(r * 10 / K, false));
    }
    res.push_str(UNITS[uidx]);
    res
}

/// Reads the full content of a binary stream.
pub fn to_string_binary_stream(writer: &mut dyn DiskWriter) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offset: i64 = 0;
    loop {
        let mut buf = vec![0u8; 2048];
        let n = writer.read_data(&mut buf, offset).unwrap_or(0);
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        offset += n as i64;
    }
    out
}

// ---------------------------------------------------------------------------
// classification
// ---------------------------------------------------------------------------

/// True only for a non-empty run of digits.
pub fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(is_digit)
}

/// True only for a non-empty run of ASCII lowercase letters.
pub fn is_lowercase(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase())
}

/// True only for a non-empty run of ASCII uppercase letters.
pub fn is_uppercase(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_uppercase())
}

/// True when `name` is a numeric IPv4/IPv6 literal.
pub fn is_numeric_host(name: &str) -> bool {
    name.parse::<Ipv4Addr>().is_ok() || name.parse::<Ipv6Addr>().is_ok()
}

// ---------------------------------------------------------------------------
// byte order
// ---------------------------------------------------------------------------

/// Converts a 64-bit value from network (big-endian) byte order.
pub fn ntoh64(x: u64) -> u64 {
    u64::from_be(x)
}

/// Converts a 64-bit value to network (big-endian) byte order.
pub fn hton64(x: u64) -> u64 {
    u64::to_be(x)
}

// ---------------------------------------------------------------------------
// filesystem / path
// ---------------------------------------------------------------------------

/// Creates a directory including all missing parents.
pub fn mkdirs(dirpath: &str) -> Result<(), String> {
    let p = std::path::Path::new(dirpath);
    if p.exists() {
        if p.is_dir() {
            return Ok(());
        }
        return Err(format!("Could not make directory: {}", dirpath));
    }
    match std::fs::create_dir_all(p) {
        Ok(()) => Ok(()),
        Err(e) => {
            if p.is_dir() {
                Ok(())
            } else {
                Err(format!("Could not make directory: {}", e))
            }
        }
    }
}

/// Prepends `dir` to `relPath` (`"."` when `dir` is empty).
pub fn apply_dir(dir: &str, rel_path: &str) -> String {
    let mut s = String::new();
    if dir.is_empty() {
        s.push_str("./");
    } else {
        s.push_str(dir);
        if dir != "/" {
            s.push('/');
        }
    }
    s.push_str(rel_path);
    if cfg!(windows) {
        s = s.replace('\\', "/");
    }
    s
}

/// Sanitizes a basename that may contain percent-decoded path separators.
pub fn fix_tainted_basename(src: &str) -> String {
    escape_path(&replace(src, "/", "%2F"))
}

/// Percent-encodes NUL and control characters (and Windows-invalid chars).
pub fn escape_path(s: &str) -> String {
    let mut d: Vec<u8> = Vec::new();
    for &c in s.as_bytes() {
        if in_range(c, 0x00, 0x1f)
            || c == 0x7f
            || (cfg!(windows) && matches!(c, b'"' | b'*' | b':' | b'<' | b'>' | b'?' | b'\\' | b'|'))
        {
            d.extend_from_slice(format!("%{:02X}", c).as_bytes());
        } else {
            d.push(c);
        }
    }
    String::from_utf8_lossy(&d).into_owned()
}

/// Joins path elements with `/`; `".."` pops, `"."` is ignored.
pub fn join_path(parts: &[&str]) -> String {
    let mut elements: Vec<String> = Vec::new();
    for &p in parts {
        if p == ".." {
            elements.pop();
        } else if p == "." {
            // ignore
        } else {
            elements.push(p.to_string());
        }
    }
    crate::a2functional::strjoin(&elements, "/")
}

/// Parses an `INDEX=PATH` line.
pub fn parse_index_path(line: &str) -> Result<(usize, String), String> {
    let (key, val) = divide(line, b'=', true);
    let index = parse_uint_no_throw(&key).ok_or("Bad path index")?;
    if val.is_empty() {
        return Err(format!("Path with index={} is empty.", index));
    }
    Ok((index as usize, val))
}

/// Reads all `INDEX=PATH` lines from `input`.
pub fn create_index_paths(input: &str) -> Result<Vec<(usize, String)>, String> {
    let mut v = Vec::new();
    for line in input.lines() {
        v.push(parse_index_path(line)?);
    }
    Ok(v)
}

/// Returns true when `s` contains directory-traversal or suspicious components.
pub fn detect_dir_traversal(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let b = s.as_bytes();
    for &c in b {
        if in_range(c, 0x00, 0x1f) || c == 0x7f {
            return true;
        }
    }
    s == "."
        || s == ".."
        || b[0] == b'/'
        || s.starts_with("./")
        || s.starts_with("../")
        || s.contains("/../")
        || s.contains("/./")
        || b[b.len() - 1] == b'/'
        || s.ends_with("/.")
        || s.ends_with("/..")
}

// ---------------------------------------------------------------------------
// network helpers
// ---------------------------------------------------------------------------

fn get_bin_addr(ip: &str) -> Option<Vec<u8>> {
    if let Ok(a) = ip.parse::<Ipv4Addr>() {
        return Some(a.octets().to_vec());
    }
    if let Ok(a) = ip.parse::<Ipv6Addr>() {
        return Some(a.octets().to_vec());
    }
    None
}

/// True when `ip1` and `ip2` share the same `bits`-length prefix.
pub fn in_same_cidr_block(ip1: &str, ip2: &str, bits: usize) -> bool {
    let s1 = match get_bin_addr(ip1) {
        Some(v) if !v.is_empty() => v,
        _ => return false,
    };
    let s2 = match get_bin_addr(ip2) {
        Some(v) if !v.is_empty() => v,
        _ => return false,
    };
    if s1.len() != s2.len() {
        return false;
    }
    let mut bits = bits;
    if bits == 0 {
        return true;
    }
    if bits > 8 * s1.len() {
        bits = 8 * s1.len();
    }
    let last = (bits - 1) / 8;
    for i in 0..last {
        if s1[i] != s2[i] {
            return false;
        }
    }
    let mask = bf::last_byte_mask(bits);
    (s1[last] & mask) == (s2[last] & mask)
}

/// Returns true when the address is in RFC1918 private space (textual check).
pub fn in_private_address(ipv4addr: &str) -> bool {
    if starts_with(ipv4addr, "10.") || starts_with(ipv4addr, "192.168.") {
        return true;
    }
    if starts_with(ipv4addr, "172.") {
        for i in 16..=31 {
            let t = format!("{}.", i);
            if ipv4addr.len() >= 4 && starts_with(&ipv4addr[4..], &t) {
                return true;
            }
        }
    }
    false
}

/// Domain matching for the `no-proxy` option.
pub fn no_proxy_domain_match(hostname: &str, domain: &str) -> bool {
    if !domain.is_empty() && domain.as_bytes()[0] == b'.' && !is_numeric_host(hostname) {
        return ends_with(hostname, domain);
    }
    hostname == domain
}

/// Matches a hostname against an RFC 6125-style pattern.
pub fn tls_hostname_match(pattern: &str, hostname: &str) -> bool {
    let p = pattern.as_bytes();
    let h = hostname.as_bytes();
    let pt_wildcard = match p.iter().position(|&c| c == b'*') {
        Some(idx) => idx,
        None => return strieq(pattern, hostname),
    };
    let pt_left_label_end = match p.iter().position(|&c| c == b'.') {
        Some(idx) => idx,
        None => return strieq(pattern, hostname),
    };
    let mut wildcard_enabled = true;
    let second_dot = p[pt_left_label_end + 1..]
        .iter()
        .position(|&c| c == b'.');
    if second_dot.is_none()
        || pt_left_label_end < pt_wildcard
        || istarts_with(pattern, "xn--")
    {
        wildcard_enabled = false;
    }
    if !wildcard_enabled {
        return strieq(pattern, hostname);
    }
    let hn_left_label_end = match h.iter().position(|&c| c == b'.') {
        Some(idx) => idx,
        None => h.len(),
    };
    // Compare suffix after the first dot (inclusive of the dot).
    if !strieq_bytes(&p[pt_left_label_end..], &h[hn_left_label_end..]) {
        return false;
    }
    if hn_left_label_end < pt_left_label_end {
        return false;
    }
    let hn_left = &h[..hn_left_label_end];
    let pat_pre = &p[..pt_wildcard];
    let pat_post = &p[pt_wildcard + 1..pt_left_label_end];
    istarts_with_bytes(hn_left, pat_pre) && iends_with_bytes(hn_left, pat_post)
}

// ---------------------------------------------------------------------------
// UTF-8 validation (strict ABNF, used by is_utf8)
// ---------------------------------------------------------------------------

fn is_utf8_tail(ch: u8) -> bool {
    in_range(ch, 0x80, 0xbf)
}

/// True when `s` is valid UTF-8 using aria2's strict acceptance rules.
pub fn is_utf8(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        let first = s[i];
        if in_range(first, 0x20, 0x7e)
            || first == 0x08
            || first == 0x09
            || first == 0x0a
            || first == 0x0c
            || first == 0x0d
        {
            // UTF8-1 (without ctrl chars)
        } else if in_range(first, 0xc2, 0xdf) {
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else if first == 0xe0 {
            i += 1;
            if i >= s.len() || !in_range(s[i], 0xa0, 0xbf) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else if in_range(first, 0xe1, 0xec) || in_range(first, 0xee, 0xef) {
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else if first == 0xed {
            i += 1;
            if i >= s.len() || !in_range(s[i], 0x80, 0x9f) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else if first == 0xf0 {
            i += 1;
            if i >= s.len() || !in_range(s[i], 0x90, 0xbf) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else if in_range(first, 0xf1, 0xf3) {
            for _ in 0..3 {
                i += 1;
                if i >= s.len() || !is_utf8_tail(s[i]) {
                    return false;
                }
            }
        } else if first == 0xf4 {
            i += 1;
            if i >= s.len() || !in_range(s[i], 0x80, 0x8f) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
            i += 1;
            if i >= s.len() || !is_utf8_tail(s[i]) {
                return false;
            }
        } else {
            return false;
        }
        i += 1;
    }
    true
}

/// Incremental UTF-8 validator mirroring the Hoehrmann DFA accept/reject
/// semantics used by `parse_content_disposition`.
struct Utf8Checker {
    need: u8,
    lo: u8,
    hi: u8,
    reject: bool,
}

impl Utf8Checker {
    fn new() -> Self {
        Utf8Checker {
            need: 0,
            lo: 0,
            hi: 0,
            reject: false,
        }
    }

    /// Feeds a byte; returns true if this byte causes rejection.
    fn feed(&mut self, b: u8) -> bool {
        if self.reject {
            return true;
        }
        if self.need == 0 {
            // Lead byte.
            let (need, lo, hi) = match b {
                0x00..=0x7f => (0, 0, 0),
                0x80..=0xc1 => return self.reject_now(),
                0xc2..=0xdf => (1, 0x80, 0xbf),
                0xe0 => (2, 0xa0, 0xbf),
                0xe1..=0xec => (2, 0x80, 0xbf),
                0xed => (2, 0x80, 0x9f),
                0xee..=0xef => (2, 0x80, 0xbf),
                0xf0 => (3, 0x90, 0xbf),
                0xf1..=0xf3 => (3, 0x80, 0xbf),
                0xf4 => (3, 0x80, 0x8f),
                _ => return self.reject_now(),
            };
            self.need = need;
            self.lo = lo;
            self.hi = hi;
            false
        } else {
            if b >= self.lo && b <= self.hi {
                self.need -= 1;
                if self.need > 0 {
                    self.lo = 0x80;
                    self.hi = 0xbf;
                }
                false
            } else {
                self.reject_now()
            }
        }
    }

    fn reject_now(&mut self) -> bool {
        self.reject = true;
        true
    }

    fn is_complete(&self) -> bool {
        !self.reject && self.need == 0
    }
}

// ---------------------------------------------------------------------------
// ISO-8859-1 -> UTF-8
// ---------------------------------------------------------------------------

/// Converts ISO/IEC 8859-1 bytes to a UTF-8 string. Returns an empty string if
/// a character in `0x80..=0x9f` is encountered.
pub fn iso8859p1_to_utf8(src: &[u8]) -> String {
    let mut dest: Vec<u8> = Vec::new();
    for &c in src {
        if c >= 0xa0 {
            if c <= 0xbf {
                dest.push(0xc2);
            } else {
                dest.push(0xc3);
            }
            dest.push(c & (!0x40));
        } else if in_range(c, 0x80, 0x9f) {
            return String::new();
        } else {
            dest.push(c);
        }
    }
    String::from_utf8_lossy(&dest).into_owned()
}

// ---------------------------------------------------------------------------
// Content-Disposition parsing
// ---------------------------------------------------------------------------

const CD_BEFORE_DISPOSITION_TYPE: u8 = 0;
const CD_AFTER_DISPOSITION_TYPE: u8 = 1;
const CD_DISPOSITION_TYPE: u8 = 2;
const CD_BEFORE_DISPOSITION_PARM_NAME: u8 = 3;
const CD_AFTER_DISPOSITION_PARM_NAME: u8 = 4;
const CD_DISPOSITION_PARM_NAME: u8 = 5;
const CD_BEFORE_VALUE: u8 = 6;
const CD_AFTER_VALUE: u8 = 7;
const CD_QUOTED_STRING: u8 = 8;
const CD_TOKEN: u8 = 9;
const CD_BEFORE_EXT_VALUE: u8 = 10;
const CD_CHARSET: u8 = 11;
const CD_LANGUAGE: u8 = 12;
const CD_VALUE_CHARS: u8 = 13;
const CD_VALUE_CHARS_PCT_ENCODED1: u8 = 14;
const CD_VALUE_CHARS_PCT_ENCODED2: u8 = 15;

const CD_FILENAME_FOUND: u8 = 1;
const CD_EXT_FILENAME_FOUND: u8 = 1 << 1;

const CD_ENC_UNKNOWN: u8 = 0;
const CD_ENC_UTF8: u8 = 1;
const CD_ENC_ISO_8859_1: u8 = 2;

/// The result of a successful Content-Disposition parse.
#[derive(Debug, Clone)]
pub struct ContentDisposition {
    /// The extracted filename bytes.
    pub filename: Vec<u8>,
    /// The RFC 2231/5987 charset token, if a `filename*=` parameter was seen.
    pub charset: Option<String>,
}

/// Parses a Content-Disposition header value. Returns `Ok` with the filename
/// (and optional charset) or `Err(-1)` on failure. Mirrors the C++
/// `util::parse_content_disposition`.
pub fn parse_content_disposition(input: &[u8], default_utf8: bool) -> Result<ContentDisposition, i64> {
    let len = input.len();
    let mut state = CD_BEFORE_DISPOSITION_TYPE;
    let mut in_file_parm = false;
    let mut flags = 0u8;
    let mut quoted_seen = false;
    let mut charset = CD_ENC_UNKNOWN;
    let mut dfa = Utf8Checker::new();
    let mut pctval = 0u8;
    let mut dest: Vec<u8> = Vec::new();
    let mut mark_first: Option<usize> = None;
    let mut mark_last: Option<usize> = None;
    let mut charset_str: Option<String> = None;

    let mut p = 0usize;
    while p < len {
        let ch = input[p];
        match state {
            CD_BEFORE_DISPOSITION_TYPE => {
                if in_rfc2616_http_token(ch) {
                    state = CD_DISPOSITION_TYPE;
                } else if !is_lws(ch) {
                    return Err(-1);
                }
            }
            CD_AFTER_DISPOSITION_TYPE | CD_DISPOSITION_TYPE => {
                if ch == b';' {
                    state = CD_BEFORE_DISPOSITION_PARM_NAME;
                } else if is_lws(ch) {
                    state = CD_AFTER_DISPOSITION_TYPE;
                } else if state == CD_AFTER_DISPOSITION_TYPE || !in_rfc2616_http_token(ch) {
                    return Err(-1);
                }
            }
            CD_BEFORE_DISPOSITION_PARM_NAME => {
                if in_rfc2616_http_token(ch) {
                    mark_first = Some(p);
                    state = CD_DISPOSITION_PARM_NAME;
                } else if !is_lws(ch) {
                    return Err(-1);
                }
            }
            CD_AFTER_DISPOSITION_PARM_NAME | CD_DISPOSITION_PARM_NAME => {
                if ch == b'=' {
                    if state == CD_DISPOSITION_PARM_NAME {
                        mark_last = Some(p);
                    }
                    in_file_parm = false;
                    let mf = mark_first.unwrap_or(0);
                    let ml = mark_last.unwrap_or(mf);
                    let name = &input[mf..ml];
                    if strieq_bytes(name, b"filename*") {
                        if flags & CD_EXT_FILENAME_FOUND == 0 {
                            in_file_parm = true;
                        } else {
                            return Err(-1);
                        }
                        state = CD_BEFORE_EXT_VALUE;
                    } else if strieq_bytes(name, b"filename") {
                        if flags & CD_FILENAME_FOUND != 0 {
                            return Err(-1);
                        }
                        if flags & CD_EXT_FILENAME_FOUND == 0 {
                            in_file_parm = true;
                        }
                        state = CD_BEFORE_VALUE;
                    } else {
                        if ml != mf && input[ml - 1] == b'*' {
                            state = CD_BEFORE_EXT_VALUE;
                        } else {
                            state = CD_BEFORE_VALUE;
                        }
                    }
                    if in_file_parm {
                        dest.clear();
                    }
                } else if is_lws(ch) {
                    mark_last = Some(p);
                    state = CD_AFTER_DISPOSITION_PARM_NAME;
                } else if state == CD_AFTER_DISPOSITION_PARM_NAME || !in_rfc2616_http_token(ch) {
                    return Err(-1);
                }
            }
            CD_BEFORE_VALUE => {
                if ch == b'"' {
                    quoted_seen = false;
                    state = CD_QUOTED_STRING;
                    if default_utf8 {
                        dfa = Utf8Checker::new();
                    }
                } else if in_rfc2616_http_token(ch) {
                    if in_file_parm {
                        dest.push(ch);
                    }
                    state = CD_TOKEN;
                } else if !is_lws(ch) {
                    return Err(-1);
                }
            }
            CD_AFTER_VALUE => {
                if ch == b';' {
                    state = CD_BEFORE_DISPOSITION_PARM_NAME;
                } else if !is_lws(ch) {
                    return Err(-1);
                }
            }
            CD_QUOTED_STRING => {
                if ch == b'\\' && !quoted_seen {
                    quoted_seen = true;
                } else if ch == b'"' && !quoted_seen {
                    if default_utf8 && !dfa.is_complete() {
                        return Err(-1);
                    }
                    if in_file_parm {
                        flags |= CD_FILENAME_FOUND;
                    }
                    state = CD_AFTER_VALUE;
                } else {
                    quoted_seen = false;
                    if default_utf8 {
                        if dfa.feed(ch) {
                            return Err(-1);
                        }
                    } else if !is_iso8859p1(ch) {
                        return Err(-1);
                    }
                    if in_file_parm {
                        dest.push(ch);
                    }
                }
            }
            CD_TOKEN => {
                if in_rfc2616_http_token(ch) {
                    if in_file_parm {
                        dest.push(ch);
                    }
                } else if ch == b';' {
                    if in_file_parm {
                        flags |= CD_FILENAME_FOUND;
                    }
                    state = CD_BEFORE_DISPOSITION_PARM_NAME;
                } else if is_lws(ch) {
                    if in_file_parm {
                        flags |= CD_FILENAME_FOUND;
                    }
                    state = CD_AFTER_VALUE;
                } else {
                    return Err(-1);
                }
            }
            CD_BEFORE_EXT_VALUE => {
                if ch == b'\'' {
                    return Err(-1);
                } else if in_rfc2978_mime_charset(ch) {
                    mark_first = Some(p);
                    state = CD_CHARSET;
                } else if !is_lws(ch) {
                    return Err(-1);
                }
            }
            CD_CHARSET => {
                if ch == b'\'' {
                    mark_last = Some(p);
                    let mf = mark_first.unwrap_or(0);
                    let ml = mark_last.unwrap_or(mf);
                    let cs = &input[mf..ml];
                    charset_str = Some(String::from_utf8_lossy(cs).into_owned());
                    if strieq_bytes(cs, b"utf-8") {
                        charset = CD_ENC_UTF8;
                        dfa = Utf8Checker::new();
                    } else if strieq_bytes(cs, b"iso-8859-1") {
                        charset = CD_ENC_ISO_8859_1;
                    } else {
                        charset = CD_ENC_UNKNOWN;
                    }
                    state = CD_LANGUAGE;
                } else if !in_rfc2978_mime_charset(ch) {
                    return Err(-1);
                }
            }
            CD_LANGUAGE => {
                if ch == b'\'' {
                    if in_file_parm {
                        dest.clear();
                    }
                    state = CD_VALUE_CHARS;
                } else if ch != b'-' && !is_alpha(ch) && !is_digit(ch) {
                    return Err(-1);
                }
            }
            CD_VALUE_CHARS => {
                if in_rfc5987_attr_char(ch) {
                    if charset == CD_ENC_UTF8 && dfa.feed(ch) {
                        return Err(-1);
                    }
                    if in_file_parm {
                        dest.push(ch);
                    }
                } else if ch == b'%' {
                    if in_file_parm && dest.len() >= 1_024_000 {
                        return Err(-1);
                    }
                    pctval = 0;
                    state = CD_VALUE_CHARS_PCT_ENCODED1;
                } else if ch == b';' || is_lws(ch) {
                    if charset == CD_ENC_UTF8 && !dfa.is_complete() {
                        return Err(-1);
                    }
                    if in_file_parm {
                        flags |= CD_EXT_FILENAME_FOUND;
                    }
                    if ch == b';' {
                        state = CD_BEFORE_DISPOSITION_PARM_NAME;
                    } else {
                        state = CD_AFTER_VALUE;
                    }
                } else if !in_rfc5987_attr_char(ch) {
                    return Err(-1);
                }
            }
            CD_VALUE_CHARS_PCT_ENCODED1 => {
                if is_hex_digit(ch) {
                    pctval |= hex_char_to_uint(ch) << 4;
                    state = CD_VALUE_CHARS_PCT_ENCODED2;
                } else {
                    return Err(-1);
                }
            }
            CD_VALUE_CHARS_PCT_ENCODED2 => {
                if is_hex_digit(ch) {
                    pctval |= hex_char_to_uint(ch);
                    if charset == CD_ENC_UTF8 {
                        if dfa.feed(pctval) {
                            return Err(-1);
                        }
                    } else if charset == CD_ENC_ISO_8859_1 {
                        if !is_iso8859p1(pctval) {
                            return Err(-1);
                        }
                    }
                    if in_file_parm {
                        dest.push(pctval);
                    }
                    state = CD_VALUE_CHARS;
                } else {
                    return Err(-1);
                }
            }
            _ => return Err(-1),
        }
        p += 1;
    }
    match state {
        CD_BEFORE_DISPOSITION_TYPE
        | CD_AFTER_DISPOSITION_TYPE
        | CD_DISPOSITION_TYPE
        | CD_AFTER_VALUE
        | CD_TOKEN => Ok(ContentDisposition {
            filename: dest,
            charset: charset_str,
        }),
        CD_VALUE_CHARS => {
            if charset == CD_ENC_UTF8 && !dfa.is_complete() {
                return Err(-1);
            }
            Ok(ContentDisposition {
                filename: dest,
                charset: charset_str,
            })
        }
        _ => Err(-1),
    }
}

/// Extracts the filename from a Content-Disposition header value.
pub fn get_content_disposition_filename(header: &[u8], default_utf8: bool) -> String {
    let parsed = match parse_content_disposition(header, default_utf8) {
        Ok(p) => p,
        Err(_) => return String::new(),
    };
    let res: String = if parsed
        .charset
        .as_deref()
        .map(|c| strieq(c, "iso-8859-1"))
        .unwrap_or(false)
        || (parsed.charset.is_none() && !default_utf8)
    {
        iso8859p1_to_utf8(&parsed.filename)
    } else {
        String::from_utf8_lossy(&parsed.filename).into_owned()
    };
    if !detect_dir_traversal(&res) && !res.contains('/') && !res.contains('\\') {
        res
    } else {
        String::new()
    }
}

// ---------------------------------------------------------------------------
// prioritize piece range
// ---------------------------------------------------------------------------

fn compute_head_pieces(
    indexes: &mut Vec<usize>,
    file_entries: &[FileEntry],
    piece_length: usize,
    head: i64,
) {
    if head == 0 {
        return;
    }
    for fi in file_entries {
        if fi.length == 0 {
            continue;
        }
        let min_head = std::cmp::min(head, fi.length as i64);
        let last_index = ((fi.offset + min_head - 1) / piece_length as i64) as usize;
        let mut idx = (fi.offset / piece_length as i64) as usize;
        while idx <= last_index {
            indexes.push(idx);
            idx += 1;
        }
    }
}

fn compute_tail_pieces(
    indexes: &mut Vec<usize>,
    file_entries: &[FileEntry],
    piece_length: usize,
    tail: i64,
) {
    if tail == 0 {
        return;
    }
    for fi in file_entries {
        if fi.length == 0 {
            continue;
        }
        let end_offset = fi.offset + fi.length as i64; // getLastOffset()
        let from_index =
            ((end_offset - 1 - (std::cmp::min(tail, fi.length as i64) - 1)) / piece_length as i64)
                as usize;
        let to_index = ((end_offset - 1) / piece_length as i64) as usize;
        let mut i = from_index;
        while i <= to_index {
            indexes.push(i);
            i += 1;
        }
    }
}

/// Parses a `head`/`tail` specification and appends matching piece indexes
/// (ascending, deduplicated) to `result`.
pub fn parse_prioritize_piece_range(
    result: &mut Vec<usize>,
    src: &str,
    file_entries: &[FileEntry],
    piece_length: usize,
    default_size: i64,
) -> Result<(), String> {
    let mut indexes: Vec<usize> = Vec::new();
    let parts = split(src, b',', true, false);
    for part in &parts {
        if streq(part, "head") {
            compute_head_pieces(&mut indexes, file_entries, piece_length, default_size);
        } else if starts_with(part, "head=") {
            let sizestr = &part[5..];
            let sz = std::cmp::max(0, get_real_size(sizestr)?);
            compute_head_pieces(&mut indexes, file_entries, piece_length, sz);
        } else if streq(part, "tail") {
            compute_tail_pieces(&mut indexes, file_entries, piece_length, default_size);
        } else if starts_with(part, "tail=") {
            let sizestr = &part[5..];
            let sz = std::cmp::max(0, get_real_size(sizestr)?);
            compute_tail_pieces(&mut indexes, file_entries, piece_length, sz);
        } else {
            return Err(format!("Unrecognized token {}", part));
        }
    }
    indexes.sort();
    indexes.dedup();
    result.extend(indexes);
    Ok(())
}

// ---------------------------------------------------------------------------
// bitfield conversion
// ---------------------------------------------------------------------------

/// Rescales a bitfield from one piece geometry to another.
pub fn convert_bitfield(dest: &mut BitfieldMan, src: &BitfieldMan) {
    let num_block = dest.count_block();
    let block_length = dest.get_block_length();
    for index in 0..num_block {
        if src.is_bit_set_offset_range((index as i64) * block_length, block_length) {
            dest.set_bit(index);
        }
    }
}

// ---------------------------------------------------------------------------
// nextParam
// ---------------------------------------------------------------------------

/// Parses `name`/`name=value` parameters delimited by `delim`, resuming from
/// byte offset `first`. Returns the next parameter and the resume offset, or
/// `None` when exhausted.
pub fn next_param(input: &str, first: usize, delim: u8) -> Option<(usize, String, String)> {
    let b = input.as_bytes();
    let end = b.len();
    let mut first = first;
    while first != end {
        let mut last = first;
        let mut parmname_first = first;
        let mut parmname_last = first;
        let mut eq_found = false;
        while last != end {
            let c = b[last];
            if c == delim {
                break;
            } else if !eq_found && c == b'=' {
                eq_found = true;
                parmname_first = first;
                parmname_last = last;
            }
            last += 1;
        }
        let mut namep = (last, last);
        let mut valuep = (last, last);
        if parmname_first == parmname_last {
            if !eq_found {
                parmname_first = first;
                parmname_last = last;
                namep = strip_range(b, parmname_first, parmname_last);
            }
        } else {
            first = parmname_last + 1;
            namep = strip_range(b, parmname_first, parmname_last);
            valuep = strip_range(b, first, last);
        }
        if last != end {
            last += 1;
        }
        if namep.0 != namep.1 {
            let name = String::from_utf8_lossy(&b[namep.0..namep.1]).into_owned();
            let value = String::from_utf8_lossy(&b[valuep.0..valuep.1]).into_owned();
            return Some((last, name, value));
        }
        first = last;
    }
    None
}

// ---------------------------------------------------------------------------
// file list rendering (util::toStream)
// ---------------------------------------------------------------------------

const SEP_LEN: usize = 75;

/// Renders a human-readable file table, mirroring C++ `util::toStream`.
pub fn to_stream(entries: &[FileEntry]) -> String {
    let mut out = String::new();
    out.push_str("Files:\n");
    out.push_str("idx|path/length\n");
    out.push_str("===+");
    out.push_str(&"=".repeat(SEP_LEN));
    out.push('\n');
    for (i, fe) in entries.iter().enumerate() {
        let count = (i + 1) as i32;
        out.push_str(&format!("{:3}|{}\n", count, fe.path));
        out.push_str(&format!(
            "   |{}B ({})\n",
            abbrev_size(fe.length as i64),
            itos(fe.length as i64, true)
        ));
        out.push_str("---+");
        out.push_str(&"-".repeat(SEP_LEN));
        out.push('\n');
    }
    out
}