//! Migrated from aria2 ValueBaseJsonParser.h / ValueBaseJsonParser.cc /
//! JsonParser.cc / ValueBaseStructParserStateMachine.cc
//!
//! `ValueBaseJsonParser` parses JSON text into a [`ValueBase`] tree. The C++
//! implementation is a byte-oriented state machine (`JsonParser`) driving a
//! tree-builder state machine (`ValueBaseStructParserStateMachine`) on top of
//! the `XmlRpcRequestParserController` frame stack. Here it is implemented as
//! a recursive-descent parser over the input bytes that produces the same
//! trees and the same observable error behaviour:
//!
//! - `parse_final` returns `(Some(tree), bytes_consumed)` on success and
//!   `(None, negative_error_code)` on failure.
//! - Trailing garbage after the top-level value is ignored; the returned
//!   offset is the position right after the value (e.g. `"[]trail"` -> 2).
//! - Fractional and exponent parts of numbers are parsed for validation but
//!   discarded (the tree stores only the integer part).
//! - Strings support the usual escapes plus `\uXXXX` with surrogate pairs.
//! - Nesting deeper than 50 levels is rejected (`ERR_STRUCTURE_TOO_DEEP`).
//! - Empty object keys are dropped (the C++ controller's
//!   `allowEmptyMemberName == false` behaviour).

use std::collections::BTreeMap;

use crate::value_base::ValueBase;

// Error codes, mirroring json::JsonError in JsonParser.h.
pub const ERR_UNEXPECTED_CHAR_BEFORE_VAL: i64 = -1;
pub const ERR_UNEXPECTED_CHAR_BEFORE_OBJ_KEY: i64 = -2;
pub const ERR_UNEXPECTED_CHAR_BEFORE_OBJ_VAL: i64 = -3;
pub const ERR_UNEXPECTED_CHAR_BEFORE_OBJ_SEP: i64 = -4;
pub const ERR_INVALID_UNICODE_POINT: i64 = -5;
pub const ERR_INVALID_NUMBER: i64 = -6;
pub const ERR_NUMBER_OUT_OF_RANGE: i64 = -7;
pub const ERR_UNEXPECTED_CHAR_BEFORE_ARRAY_SEP: i64 = -8;
pub const ERR_UNEXPECTED_LITERAL: i64 = -9;
pub const ERR_PREMATURE_DATA: i64 = -10;
pub const ERR_STRUCTURE_TOO_DEEP: i64 = -11;

/// Internal sentinel: the input ended in the middle of a value. For
/// [`ValueBaseJsonParser::parse_update`] this means "need more data";
/// `parse_final` converts it to [`ERR_PREMATURE_DATA`].
const ERR_NEED_MORE_DATA: i64 = -1000;

/// Maximum nesting depth (number of enclosing containers) accepted by the
/// parser. Mirrors the C++ `stateStack_.size() >= 50` check.
const MAX_DEPTH: usize = 50;

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0B | 0x0C)
}

/// Incremental / final JSON parser producing [`ValueBase`] trees.
#[derive(Debug, Default)]
pub struct ValueBaseJsonParser {
    buffer: Vec<u8>,
    finished: bool,
    last_error: i64,
}

impl ValueBaseJsonParser {
    pub fn new() -> ValueBaseJsonParser {
        ValueBaseJsonParser {
            buffer: Vec::new(),
            finished: false,
            last_error: 0,
        }
    }

    /// Parses `data` and returns the resulting tree.
    ///
    /// On success the second element is the number of bytes consumed (the
    /// position right after the top-level value; trailing garbage is
    /// ignored). On failure the tree is `None` and the second element is a
    /// negative error code. The parser is reset and ready for reuse.
    pub fn parse_final(&mut self, data: &[u8]) -> (Option<ValueBase>, i64) {
        self.reset();
        self.buffer.extend_from_slice(data);
        let mut p = JsonParseState {
            data: &self.buffer,
            pos: 0,
        };
        match p.parse_top_level() {
            Ok((value, end)) => (Some(value), end as i64),
            Err(code) => {
                let code = if code == ERR_NEED_MORE_DATA {
                    ERR_PREMATURE_DATA
                } else {
                    code
                };
                (None, code)
            }
        }
    }

    /// Incremental parsing: feeds `data` to the parser.
    ///
    /// Returns the number of bytes consumed once a complete top-level value
    /// has been parsed, a negative error code on a hard error, or `0` when
    /// the input is incomplete and more data is required.
    pub fn parse_update(&mut self, data: &[u8]) -> i64 {
        if self.finished {
            return 0;
        }
        if self.last_error < 0 {
            return self.last_error;
        }
        self.buffer.extend_from_slice(data);
        // Scope the parse state so the borrow of `self.buffer` ends before
        // mutating `self` below.
        let result = {
            let mut p = JsonParseState {
                data: &self.buffer,
                pos: 0,
            };
            p.parse_top_level()
        };
        match result {
            Ok((_value, end)) => {
                self.finished = true;
                end as i64
            }
            Err(code) => {
                if code == ERR_NEED_MORE_DATA {
                    0
                } else {
                    self.last_error = code;
                    code
                }
            }
        }
    }

    /// Resets the parser so it can be reused.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.finished = false;
        self.last_error = 0;
    }
}

struct JsonParseState<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> JsonParseState<'a> {
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if is_space(c) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// Parses a complete top-level value. Returns the value and the byte
    /// position right after it (trailing data is not consumed).
    fn parse_top_level(&mut self) -> Result<(ValueBase, usize), i64> {
        self.skip_ws();
        let value = self.parse_value(0)?;
        Ok((value, self.pos))
    }

    /// Parses a value nested inside `depth` enclosing containers.
    fn parse_value(&mut self, depth: usize) -> Result<ValueBase, i64> {
        if depth >= MAX_DEPTH {
            return Err(ERR_STRUCTURE_TOO_DEEP);
        }
        self.skip_ws();
        let c = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
        match c {
            b'{' => self.parse_dict(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => {
                let bytes = self.parse_string()?;
                Ok(ValueBase::String(bytes))
            }
            b'-' | b'0'..=b'9' => self.parse_number(c),
            b't' => self.parse_literal(b"true", ValueBase::boolean(true)),
            b'f' => self.parse_literal(b"false", ValueBase::boolean(false)),
            b'n' => self.parse_literal(b"null", ValueBase::null()),
            _ => Err(ERR_UNEXPECTED_CHAR_BEFORE_VAL),
        }
    }

    /// Parses the remainder of a literal (`true` / `false` / `null`) after
    /// its first character has been consumed.
    fn parse_literal(&mut self, expected: &[u8], value: ValueBase) -> Result<ValueBase, i64> {
        for &e in &expected[1..] {
            let c = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
            if c != e {
                return Err(ERR_UNEXPECTED_LITERAL);
            }
        }
        Ok(value)
    }

    /// Parses a JSON string after the opening `"` has been consumed.
    /// Returns the decoded UTF-8 bytes.
    fn parse_string(&mut self) -> Result<Vec<u8>, i64> {
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            let c = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
            match c {
                b'"' => return Ok(bytes),
                b'\\' => {
                    let e = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
                    match e {
                        b'"' => bytes.push(b'"'),
                        b'\\' => bytes.push(b'\\'),
                        b'/' => bytes.push(b'/'),
                        b'b' => bytes.push(0x08),
                        b'f' => bytes.push(0x0C),
                        b'n' => bytes.push(0x0A),
                        b'r' => bytes.push(0x0D),
                        b't' => bytes.push(0x09),
                        b'u' => {
                            let cp = self.parse_unicode_escape()?;
                            // Encode the code point as UTF-8, exactly like
                            // the C++ consumeUnicode/consumeLowSurrogate.
                            match char::from_u32(cp) {
                                Some(ch) => {
                                    let mut buf = [0u8; 4];
                                    bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                                }
                                None => return Err(ERR_INVALID_UNICODE_POINT),
                            }
                        }
                        // Unknown escape: the C++ pushes the escaped char
                        // itself (e.g. `\x` -> `x`).
                        other => bytes.push(other),
                    }
                }
                other => bytes.push(other),
            }
        }
    }

    /// Parses the 4 hex digits of a `\uXXXX` escape, resolving surrogate
    /// pairs into a full code point.
    fn parse_unicode_escape(&mut self) -> Result<u32, i64> {
        let cp = self.parse_hex4()?;
        if (0xD800..=0xDBFF).contains(&cp) {
            // High surrogate: must be followed by `\uDC00`..`\uDFFF`.
            let b1 = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
            let b2 = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
            if b1 != b'\\' || b2 != b'u' {
                return Err(ERR_INVALID_UNICODE_POINT);
            }
            let cp2 = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&cp2) {
                return Err(ERR_INVALID_UNICODE_POINT);
            }
            let full = 0x10000 + ((cp - 0xD800) << 10) + (cp2 - 0xDC00);
            Ok(full)
        } else {
            Ok(cp)
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, i64> {
        let mut cp: u32 = 0;
        for _ in 0..4 {
            let c = self.bump().ok_or(ERR_NEED_MORE_DATA)?;
            let v = match c {
                b'0'..=b'9' => (c - b'0') as u32,
                b'a'..=b'f' => (c - b'a' + 10) as u32,
                b'A'..=b'F' => (c - b'A' + 10) as u32,
                _ => return Err(ERR_INVALID_UNICODE_POINT),
            };
            cp = cp * 16 + v;
        }
        Ok(cp)
    }

    /// Parses a JSON number. The integer part is kept; fractional and
    /// exponent parts are validated but discarded (C++ behaviour:
    /// `NumberValueBaseStructParserState` ignores frac and exp).
    fn parse_number(&mut self, first: u8) -> Result<ValueBase, i64> {
        let mut negative = false;
        let mut number: i64 = 0;
        if first == b'-' {
            negative = true;
        } else {
            number = (first - b'0') as i64;
        }

        // Integer part.
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_digit() => {
                    let d = (c - b'0') as i64;
                    number = match number
                        .checked_mul(10)
                        .and_then(|n| n.checked_add(d))
                    {
                        Some(n) => n,
                        None => return Err(ERR_NUMBER_OUT_OF_RANGE),
                    };
                    self.pos += 1;
                }
                _ => break,
            }
        }

        // Fractional part: must have at least one digit, value ignored.
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let mut frac_digits = 0;
            loop {
                match self.peek() {
                    Some(c) if c.is_ascii_digit() => {
                        frac_digits += 1;
                        self.pos += 1;
                    }
                    _ => break,
                }
            }
            if frac_digits == 0 {
                return Err(ERR_INVALID_NUMBER);
            }
        }

        // Exponent part: optional sign, at least one digit, value ignored.
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            let mut exp: i64 = 0;
            let mut exp_digits = 0;
            loop {
                match self.peek() {
                    Some(c) if c.is_ascii_digit() => {
                        let d = (c - b'0') as i64;
                        exp = match exp
                            .checked_mul(10)
                            .and_then(|n| n.checked_add(d))
                        {
                            Some(n) => n,
                            None => return Err(ERR_NUMBER_OUT_OF_RANGE),
                        };
                        if exp > 18 {
                            return Err(ERR_NUMBER_OUT_OF_RANGE);
                        }
                        exp_digits += 1;
                        self.pos += 1;
                    }
                    _ => break,
                }
            }
            if exp_digits == 0 {
                return Err(ERR_INVALID_NUMBER);
            }
        }

        let value = if negative { -number } else { number };
        Ok(ValueBase::integer(value))
    }

    /// Parses a JSON array after the opening `[` has been consumed.
    fn parse_array(&mut self, value_depth: usize) -> Result<ValueBase, i64> {
        let mut list: Vec<ValueBase> = Vec::new();
        // `allow_close` is true at the array start (empty array allowed) and
        // false right after a ',' (where ']' is invalid, matching the C++
        // transition to JSON_VALUE).
        let mut allow_close = true;
        loop {
            self.skip_ws();
            if allow_close {
                if let Some(b']') = self.peek() {
                    self.pos += 1;
                    break;
                }
            }
            match self.peek() {
                None => return Err(ERR_NEED_MORE_DATA),
                _ => {}
            }
            let value = self.parse_value(value_depth)?;
            list.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    allow_close = false;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(ERR_UNEXPECTED_CHAR_BEFORE_ARRAY_SEP),
            }
        }
        Ok(ValueBase::List(list))
    }

    /// Parses a JSON object after the opening `{` has been consumed.
    fn parse_dict(&mut self, value_depth: usize) -> Result<ValueBase, i64> {
        let mut dict: BTreeMap<String, ValueBase> = BTreeMap::new();
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                Some(b'"') => {}
                None => return Err(ERR_NEED_MORE_DATA),
                _ => return Err(ERR_UNEXPECTED_CHAR_BEFORE_OBJ_KEY),
            }
            self.pos += 1; // consume the opening quote
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(ERR_UNEXPECTED_CHAR_BEFORE_OBJ_VAL);
            }
            self.pos += 1;
            let value = self.parse_value(value_depth)?;
            // The C++ controller drops members with an empty name
            // (allowEmptyMemberName == false for ValueBaseJsonParser).
            if !key.is_empty() {
                dict.insert(String::from_utf8_lossy(&key).into_owned(), value);
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    // C++ returns to JSON_OBJECT_KEY, which also accepts
                    // '}' (trailing comma) - mirror that.
                    self.skip_ws();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        break;
                    }
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(ERR_UNEXPECTED_CHAR_BEFORE_OBJ_SEP),
            }
        }
        Ok(ValueBase::Dict(dict))
    }
}