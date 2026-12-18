//! Migrated from aria2 ValueBaseBencodeParser.h / BencodeParser.cc /
//! ValueBaseStructParserStateMachine.cc.
//!
//! `ValueBaseBencodeParser` is a `GenericParser` over the
//! `BencodeParser` state machine that builds a [`ValueBase`] tree from
//! bencoded input. The C++ `GenericParser::parseFinal` drives the byte
//! parser to completion and returns the resulting tree (or a null pointer on
//! error, with the error code reported through an out parameter).
//!
//! The observable behaviour mirrored here:
//!
//! - `parse_final` returns `(Some(tree), bytes_consumed)` on success and
//!   `(None, negative_error_code)` on failure.
//! - Empty input yields `(None, 0)` (nothing was parsed, no error).
//! - Trailing garbage after the top-level value is ignored; the returned
//!   offset is the position right after the value (e.g. `"5:aria2trail"` ->
//!   value `"aria2"`, offset `7`).
//! - Numbers are parsed as integers; a "float" written in scientific
//!   notation (e.g. `i+343243.342E-1333e`) is tolerated and yields `0`,
//!   matching the C++ `BENCODE_FLOAT_NUMBER_IGNORE` state. A malformed float
//!   (bad characters) is an error.
//! - Empty dict keys are allowed (the C++ `GenericParser` is instantiated
//!   with `allowEmptyName = true` for the bencode parser).
//! - Nesting deeper than 50 levels is rejected (`ERR_STRUCTURE_TOO_DEEP`).

use std::collections::BTreeMap;

use crate::value_base::ValueBase;

/// Bencode error codes, mirroring `bittorrent::BencodeError` in
/// `BencodeParser.h`.
pub const ERR_UNEXPECTED_CHAR_BEFORE_VAL: i64 = -1;
pub const ERR_INVALID_NUMBER: i64 = -2;
pub const ERR_NUMBER_OUT_OF_RANGE: i64 = -3;
pub const ERR_PREMATURE_DATA: i64 = -4;
pub const ERR_STRUCTURE_TOO_DEEP: i64 = -5;
pub const ERR_INVALID_STRING_LENGTH: i64 = -6;
pub const ERR_STRING_LENGTH_OUT_OF_RANGE: i64 = -7;
pub const ERR_INVALID_FLOAT_NUMBER: i64 = -8;

/// Maximum nesting depth (number of enclosing containers) accepted by the
/// parser. Mirrors the C++ `stateStack_.size() >= 50` check.
const MAX_DEPTH: usize = 50;

/// Parses bencoded input into a [`ValueBase`] tree
/// (C++ `bittorrent::ValueBaseBencodeParser`).
#[derive(Debug, Default, Clone, Copy)]
pub struct ValueBaseBencodeParser;

impl ValueBaseBencodeParser {
    pub fn new() -> ValueBaseBencodeParser {
        ValueBaseBencodeParser
    }

    /// Parses `data` and returns the resulting tree.
    ///
    /// On success the second element is the number of bytes consumed (the
    /// position right after the top-level value; trailing garbage is
    /// ignored). On failure the tree is `None` and the second element is a
    /// negative error code. Empty input yields `(None, 0)`.
    pub fn parse_final(&self, data: &[u8]) -> (Option<ValueBase>, i64) {
        if data.is_empty() {
            // C++: parseUpdate consumes nothing, state stays INITIAL, so no
            // error and no result.
            return (None, 0);
        }
        let mut p = BencodeParseState { data, pos: 0 };
        match p.parse_value(0) {
            Ok(value) => (Some(value), p.pos as i64),
            Err(code) => (None, code),
        }
    }
}

struct BencodeParseState<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BencodeParseState<'a> {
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

    /// Parses a value nested inside `depth` enclosing containers.
    fn parse_value(&mut self, depth: usize) -> Result<ValueBase, i64> {
        if depth >= MAX_DEPTH {
            return Err(ERR_STRUCTURE_TOO_DEEP);
        }
        let c = self.bump().ok_or(ERR_PREMATURE_DATA)?;
        match c {
            b'd' => self.parse_dict(depth + 1),
            b'l' => self.parse_list(depth + 1),
            b'i' => {
                let n = self.parse_number()?;
                Ok(ValueBase::integer(n))
            }
            b'0'..=b'9' => self.parse_string(c),
            _ => Err(ERR_UNEXPECTED_CHAR_BEFORE_VAL),
        }
    }

    /// Parses a bencoded string after its first length digit `first` has been
    /// consumed. The remaining digits, the `:` separator and the payload
    /// follow.
    fn parse_string(&mut self, first: u8) -> Result<ValueBase, i64> {
        let mut str_length: i64 = (first - b'0') as i64;
        let mut num_consumed: i64 = 1;
        // Read the remaining length digits.
        while let Some(d) = self.peek() {
            if d.is_ascii_digit() {
                if (i64::MAX - (d - b'0') as i64) / 10 < str_length {
                    return Err(ERR_STRING_LENGTH_OUT_OF_RANGE);
                }
                str_length = str_length * 10 + (d - b'0') as i64;
                num_consumed += 1;
                self.pos += 1;
            } else {
                break;
            }
        }
        // The length must be terminated by ':'.
        match self.bump() {
            Some(b':') if num_consumed > 0 => {}
            _ => return Err(ERR_INVALID_STRING_LENGTH),
        }
        self.read_bytes(str_length)
            .map(|bytes| ValueBase::string_bytes(&bytes))
    }

    /// Reads `length` payload bytes and returns them.
    fn read_bytes(&mut self, length: i64) -> Result<Vec<u8>, i64> {
        if length < 0 {
            return Err(ERR_INVALID_STRING_LENGTH);
        }
        let len = length as usize;
        if self.pos + len > self.data.len() {
            return Err(ERR_PREMATURE_DATA);
        }
        let bytes = self.data[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Ok(bytes)
    }

    /// Parses a bencoded integer after the opening `i` has been consumed.
    ///
    /// Mirrors the C++ `BENCODE_NUMBER_SIGN` / `BENCODE_NUMBER` /
    /// `BENCODE_FLOAT_NUMBER_IGNORE` states: an optional sign, digits, an
    /// optional `e` terminator. A float written in scientific notation is
    /// ignored and yields `0`; a malformed float is an error.
    fn parse_number(&mut self) -> Result<i64, i64> {
        #[derive(PartialEq, Clone, Copy)]
        enum NumState {
            Sign,
            Number,
            FloatIgnore,
        }

        let mut number_sign: i64 = 1;
        let mut number: i64 = 0;
        let mut num_consumed: usize = 0;
        let mut state = NumState::Sign;

        loop {
            let c = self.bump().ok_or(ERR_PREMATURE_DATA)?;
            match state {
                NumState::Sign => match c {
                    b'+' => {
                        number_sign = 1;
                        state = NumState::Number;
                    }
                    b'-' => {
                        number_sign = -1;
                        state = NumState::Number;
                    }
                    b'0'..=b'9' => {
                        number = (c - b'0') as i64;
                        num_consumed = 1;
                        state = NumState::Number;
                    }
                    // Any other character keeps the parser in the sign state
                    // (C++ `default:` does nothing), so we simply continue.
                    _ => {}
                },
                NumState::Number => {
                    if c.is_ascii_digit() {
                        let d = (c - b'0') as i64;
                        if (i64::MAX - d) / 10 < number {
                            return Err(ERR_NUMBER_OUT_OF_RANGE);
                        }
                        number = number * 10 + d;
                        num_consumed += 1;
                    } else {
                        // End of the digit run.
                        if num_consumed == 0 {
                            return Err(ERR_INVALID_NUMBER);
                        }
                        if c == b'.' || c == b'E' || c == b'+' || c == b'-' {
                            // Some torrent generators emit floating point
                            // numbers in the integer field; ignore them.
                            number = 0;
                            num_consumed = 0;
                            state = NumState::FloatIgnore;
                        } else if c == b'e' {
                            return Ok(number_sign * number);
                        } else {
                            return Err(ERR_INVALID_NUMBER);
                        }
                    }
                }
                NumState::FloatIgnore => {
                    if c.is_ascii_digit() || c == b'.' || c == b'E' || c == b'+' || c == b'-' {
                        continue;
                    }
                    if c == b'e' {
                        return Ok(0);
                    }
                    return Err(ERR_INVALID_FLOAT_NUMBER);
                }
            }
        }
    }

    /// Parses a bencoded list after the opening `l` has been consumed.
    fn parse_list(&mut self, child_depth: usize) -> Result<ValueBase, i64> {
        let mut list: Vec<ValueBase> = Vec::new();
        loop {
            match self.peek() {
                Some(b'e') => {
                    self.pos += 1;
                    break;
                }
                None => return Err(ERR_PREMATURE_DATA),
                _ => {
                    let value = self.parse_value(child_depth)?;
                    list.push(value);
                }
            }
        }
        Ok(ValueBase::List(list))
    }

    /// Parses a bencoded dict after the opening `d` has been consumed.
    fn parse_dict(&mut self, child_depth: usize) -> Result<ValueBase, i64> {
        let mut map: BTreeMap<String, ValueBase> = BTreeMap::new();
        loop {
            match self.peek() {
                Some(b'e') => {
                    self.pos += 1;
                    break;
                }
                None => return Err(ERR_PREMATURE_DATA),
                _ => {
                    let key = self.parse_dict_key()?;
                    let value = self.parse_value(child_depth)?;
                    // Empty keys are allowed for the bencode parser.
                    map.insert(key, value);
                }
            }
        }
        Ok(ValueBase::Dict(map))
    }

    /// Parses a dict key (a bencoded string) in the dict-key context. Unlike
    /// a value string, the first digit is not consumed beforehand, so the
    /// digit run is read from the current position.
    fn parse_dict_key(&mut self) -> Result<String, i64> {
        let mut str_length: i64 = 0;
        let mut num_consumed: i64 = 0;
        while let Some(d) = self.peek() {
            if d.is_ascii_digit() {
                if (i64::MAX - (d - b'0') as i64) / 10 < str_length {
                    return Err(ERR_STRING_LENGTH_OUT_OF_RANGE);
                }
                str_length = str_length * 10 + (d - b'0') as i64;
                num_consumed += 1;
                self.pos += 1;
            } else {
                break;
            }
        }
        match self.bump() {
            Some(b':') if num_consumed > 0 => {}
            _ => return Err(ERR_INVALID_STRING_LENGTH),
        }
        let bytes = self.read_bytes(str_length)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}