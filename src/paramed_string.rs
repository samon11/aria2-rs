//! Migrated from aria2 `paramed_string.h`.
//!
//! A "parametrized string" is a string that embeds one or more brace `{...}`
//! or bracket `[...]` groups which expand into all possible combinations.
//!
//! Examples:
//! * `alpha:{01,02}:bravo` expands to
//!   `["alpha:01:bravo", "alpha:02:bravo"]`.
//! * `alpha:[1-3]:bravo` expands to
//!   `["alpha:1:bravo", "alpha:2:bravo", "alpha:3:bravo"]`.

use std::error::Error;
use std::fmt;

/// Error returned when a parametrized string is malformed.
///
/// This is the Rust equivalent of the aria2 C++ `Exception` thrown by
/// `paramed_string::expand` for invalid input such as an out-of-range loop,
/// a missing step, or an integer overflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamedStringError {
    /// Human readable description of what went wrong.
    pub message: String,
}

impl ParamedStringError {
    /// Creates a new error with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ParamedStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "paramed_string error: {}", self.message)
    }
}

impl Error for ParamedStringError {}

/// Expands a parametrized string into all possible combinations.
///
/// The C++ original has the signature
/// `paramed_string::expand(begin, end, out_iter)`. The Rust port takes the
/// whole input string and returns the resulting vector directly.
///
/// # Errors
///
/// Returns [`ParamedStringError`] when the input is malformed, e.g. an invalid
/// loop range (`[1-]`, `[-1]`, `[1-3a]`), a missing loop step (`[1-2:]`), a
/// range overflow (`[0-65536]`, `[0-1:65536]`) or an invalid character range
/// (`[a-Z]`).
///
/// # Examples
///
/// ```ignore
/// let res = aria2_rs::paramed_string::expand("alpha:{01,02}:bravo").unwrap();
/// assert_eq!(res, vec!["alpha:01:bravo", "alpha:02:bravo"]);
/// ```
pub fn expand(input: &str) -> Result<Vec<String>, ParamedStringError> {
    let bytes = input.as_bytes();
    let mut res: Vec<String> = vec![String::new()];
    let mut pos = 0usize;
    while pos < bytes.len() {
        // Scan forward to the next '{' or '['.
        let mut i = pos;
        while i < bytes.len() && bytes[i] != b'{' && bytes[i] != b'[' {
            i += 1;
        }
        let prefix = &input[pos..i];
        for r in res.iter_mut() {
            r.push_str(prefix);
        }
        pos = i;
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] == b'{' {
            pos = expand_choice(&mut res, bytes, input, pos)?;
        } else {
            pos = expand_loop(&mut res, bytes, input, pos)?;
        }
    }
    Ok(res)
}

/// Splits `s` on `delim`, trimming each token and dropping empty ones
/// (`doStrip = true, allowEmpty = false`).
fn split_strip(s: &str, delim: u8) -> Vec<String> {
    let mut out = Vec::new();
    for part in s.split(delim as char) {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn expand_choice(
    res: &mut Vec<String>,
    bytes: &[u8],
    input: &str,
    first: usize,
) -> Result<usize, ParamedStringError> {
    // Skip the opening '{'.
    let mut i = first + 1;
    // Find the closing '}'.
    while i < bytes.len() && bytes[i] != b'}' {
        i += 1;
    }
    if i >= bytes.len() {
        return Err(ParamedStringError::new(
            "Missing '}' in the parameterized string.",
        ));
    }
    let choices = split_strip(&input[first + 1..i], b',');
    let mut res2 = Vec::with_capacity(res.len() * choices.len());
    for r in res.iter() {
        for c in choices.iter() {
            let mut s = r.clone();
            s.push_str(c);
            res2.push(s);
        }
    }
    *res = res2;
    Ok(i + 1)
}

fn from_base26(s: &str, zero: u8) -> Result<i32, ParamedStringError> {
    let mut res: i32 = 0;
    for &b in s.as_bytes() {
        res *= 26;
        res += (b as i32) - (zero as i32);
        if res > 0xFFFF {
            return Err(ParamedStringError::new("Loop range overflow."));
        }
    }
    Ok(res)
}

fn to_base26(mut n: i32, zero: u8, width: usize) -> String {
    let mut res = String::new();
    let mut w = width;
    if n == 0 && w == 0 {
        w = 1;
    }
    while n != 0 {
        res.push((zero as u8 + (n % 26) as u8) as char);
        n /= 26;
    }
    if w > res.len() {
        for _ in 0..(w - res.len()) {
            res.push(zero as char);
        }
    }
    res.chars().rev().collect()
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_lower(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| (b'a'..=b'z').contains(&b))
}

fn is_upper(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| (b'A'..=b'Z').contains(&b))
}

fn expand_loop(
    res: &mut Vec<String>,
    bytes: &[u8],
    input: &str,
    first: usize,
) -> Result<usize, ParamedStringError> {
    // Skip the opening '['.
    let mut i = first + 1;
    while i < bytes.len() && bytes[i] != b']' {
        i += 1;
    }
    if i >= bytes.len() {
        return Err(ParamedStringError::new(
            "Missing ']' in the parameterized string.",
        ));
    }
    // Find the ':' separating the range from the step.
    let colon = input[first + 1..i]
        .find(':')
        .map(|p| first + 1 + p)
        .unwrap_or(i);
    let step: u32;
    if colon == i {
        step = 1;
    } else {
        let step_str = &input[colon + 1..i];
        match parse_uint_no_throw(step_str) {
            Some(s) => step = s,
            None => {
                return Err(ParamedStringError::new(
                    "A step count must be a positive number.",
                ))
            }
        }
        if step > 0xFFFF {
            return Err(ParamedStringError::new("Loop step overflow."));
        }
    }
    // Find the '-' separating start from end.
    let minus = input[first + 1..colon]
        .find('-')
        .map(|p| first + 1 + p)
        .unwrap_or(colon);
    if minus == colon {
        return Err(ParamedStringError::new("Loop range missing."));
    }
    let start_str = &input[first + 1..minus];
    let end_str = &input[minus + 1..colon];

    let mut res2: Vec<String> = Vec::new();
    if is_number(start_str) && is_number(end_str) {
        let start = parse_uint_no_throw(start_str).unwrap();
        let end = parse_uint_no_throw(end_str).unwrap();
        if start > 0xFFFF || end > 0xFFFF {
            return Err(ParamedStringError::new("Loop range overflow."));
        }
        if start <= end {
            let width = minus - (first + 1);
            let end_width = colon - minus - 1;
            for r in res.iter() {
                let mut j = start;
                while j <= end {
                    let mut s = r.clone();
                    if width == end_width {
                        s.push_str(&format!("{:0width$}", j, width = width));
                    } else {
                        s.push_str(&j.to_string());
                    }
                    res2.push(s);
                    j += step;
                }
            }
            *res = res2;
        }
    } else if (is_lower(start_str) && is_lower(end_str))
        || (is_upper(start_str) && is_upper(end_str))
    {
        let zero = if start_str.as_bytes()[0] >= b'a' && start_str.as_bytes()[0] <= b'z' {
            b'a'
        } else {
            b'A'
        };
        let start = from_base26(start_str, zero)?;
        let end = from_base26(end_str, zero)?;
        if start <= end {
            let width = if minus - (first + 1) == colon - minus - 1 {
                minus - (first + 1)
            } else {
                0
            };
            for r in res.iter() {
                let mut j = start;
                while j <= end {
                    let mut s = r.clone();
                    s.push_str(&to_base26(j, zero, width));
                    res2.push(s);
                    j += step as i32;
                }
            }
            *res = res2;
        }
    } else {
        return Err(ParamedStringError::new("Invalid loop range."));
    }
    Ok(i + 1)
}

/// Mirrors `util::parseUIntNoThrow`: parses an unsigned 32-bit integer from a
/// trimmed string, returning `None` on any failure or out-of-range value.
fn parse_uint_no_throw(s: &str) -> Option<u32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u32>().ok()
}