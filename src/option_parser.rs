//! Migrated from aria2 src/OptionParser.h / src/OptionParser.cc.
//!
//! [`OptionParser`] registers [`OptionHandler`]s (keyed by pref ID, exactly
//! like the C++ `handlers_` vector) and parses options from argv-style
//! command lines, key/value maps and `key=value` input lines. All lookups
//! honor the hidden/erased state: hidden handlers are never returned.
//!
//! Deviations from C++:
//! - C++ exceptions become `Err(Exception)`.
//! - `findById` returns `None` for unknown, hidden or out-of-range IDs.
//!   (C++ falls back to `handlers_[0]`, which is the null-pref slot; that
//!   only "works" because the slot is null in practice.)
//! - `parseArg` re-implements the `getopt_long` behavior aria2 relies on
//!   (GNU permutation of non-options, `--` terminator, long-option
//!   abbreviation, attached or separate arguments) without libc.
//! - The C++ `getInstance()` singleton is backed by
//!   `OptionHandlerFactory`, which is not migrated yet; construct an
//!   [`OptionParser`] directly instead.

use crate::exception::Exception;
use crate::option::Options;
use crate::option_handler::{ArgType, OptionHandler};
use crate::prefs::{count_option, k2p};
use crate::util;

/// Mirrors `error_code::OPTION_ERROR`.
const ERROR_CODE_OPTION_ERROR: i32 = 28;

fn option_error() -> Exception {
    Exception::with_error_code(
        "OptionParser.cc",
        0,
        "Failed to parse command-line options.",
        ERROR_CODE_OPTION_ERROR,
    )
}

/// Overwrites `argv[idx]` from byte `offset` on with `'*'` characters,
/// mirroring the C++ erase-after-parse loop that scrubs secret values from
/// argv.
fn erase_arg_value(argv: &mut Vec<String>, idx: usize, offset: usize) {
    if let Some(s) = argv.get_mut(idx) {
        let mut result = String::with_capacity(s.len());
        for (byte_idx, c) in s.char_indices() {
            if byte_idx >= offset {
                result.push('*');
            } else {
                result.push(c);
            }
        }
        *s = result;
    }
}

pub struct OptionParser {
    /// Handler slots indexed by pref ID (C++ `handlers_`).
    handlers: Vec<Option<Box<dyn OptionHandler>>>,
    /// Maps a short-option character (as byte value) to the pref ID of the
    /// handler owning it; 0 means unassigned (C++ `shortOpts_`).
    short_opts: Vec<usize>,
}

impl OptionParser {
    pub fn new() -> Self {
        Self {
            handlers: (0..count_option()).map(|_| None).collect(),
            short_opts: vec![0; 256],
        }
    }

    /// Mirrors C++ `setOptionHandlers`.
    pub fn set_option_handlers(&mut self, handlers: Vec<Box<dyn OptionHandler>>) {
        for h in handlers {
            self.add_option_handler(h);
        }
    }

    /// Mirrors C++ `addOptionHandler`: stores the handler in the slot
    /// indexed by its pref ID and records its short name, if any.
    pub fn add_option_handler(&mut self, handler: Box<dyn OptionHandler>) {
        let opt_id = k2p(handler.get_name()).i;
        let short_name = handler.get_short_name();
        // C++ asserts optId < handlers_.size(); k2p always yields an ID in
        // range (unknown keys map to the null-pref slot 0).
        if opt_id < self.handlers.len() {
            self.handlers[opt_id] = Some(handler);
        }
        if short_name != '\0' {
            self.short_opts[(short_name as u32) as usize & 0xFF] = opt_id;
        }
    }

    /// Mirrors C++ `parseDefaultValues`: runs each registered handler's
    /// default value through its `parse`, including hidden handlers.
    pub fn parse_default_values(&self, option: &mut Options) -> Result<(), Exception> {
        for slot in self.handlers.iter() {
            if let Some(h) = slot {
                let default_value = h.get_default_value();
                if !default_value.is_empty() {
                    h.parse(option, default_value)?;
                }
            }
        }
        Ok(())
    }

    /// Hidden options are not returned. Mirrors C++ `findAll`.
    pub fn find_all(&self) -> Vec<&dyn OptionHandler> {
        let mut result = Vec::new();
        for slot in self.handlers.iter() {
            if let Some(h) = slot {
                if !h.is_hidden() {
                    result.push(&**h);
                }
            }
        }
        result
    }

    /// Hidden options are not returned. Mirrors C++ `findByNameSubstring`.
    pub fn find_by_name_substring(&self, substring: &str) -> Vec<&dyn OptionHandler> {
        let mut result = Vec::new();
        for slot in self.handlers.iter() {
            if let Some(h) = slot {
                if !h.is_hidden() && h.get_name().contains(substring) {
                    result.push(&**h);
                }
            }
        }
        result
    }

    /// Hidden options are not returned. Mirrors C++ `findByTag`.
    pub fn find_by_tag(&self, tag: u32) -> Vec<&dyn OptionHandler> {
        let mut result = Vec::new();
        for slot in self.handlers.iter() {
            if let Some(h) = slot {
                if !h.is_hidden() && h.has_tag(tag) {
                    result.push(&**h);
                }
            }
        }
        result
    }

    /// Hidden options are not returned. Mirrors C++ `find`.
    pub fn find(&self, key: &str) -> Option<&dyn OptionHandler> {
        self.find_by_id(k2p(key).i)
    }

    /// Hidden options are not returned. Mirrors C++ `findById`.
    pub fn find_by_id(&self, id: usize) -> Option<&dyn OptionHandler> {
        if id >= self.handlers.len() {
            return None;
        }
        match &self.handlers[id] {
            Some(h) if !h.is_hidden() => Some(&**h),
            _ => None,
        }
    }

    /// Hidden options are not returned. Mirrors C++ `findByShortName`.
    pub fn find_by_short_name(&self, short_name: char) -> Option<&dyn OptionHandler> {
        let idx = (short_name as u32) as usize & 0xFF;
        let id = self.short_opts.get(idx).copied().unwrap_or(0);
        self.find_by_id(id)
    }

    /// Parses `key=value` lines from the given input, mirroring C++
    /// `parse(Option&, std::istream&)`. Unknown keys and blank/comment
    /// lines are ignored (C++ logs `Unknown option: <line>`; this crate has
    /// no logger yet).
    pub fn parse_lines(&self, option: &mut Options, input: &str) -> Result<(), Exception> {
        for line in input.split('\n') {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // C++: util::divide(line.begin(), line.end(), '=') with strip.
            // A line without '=' yields the stripped line as the key, which
            // then fails lookup; an empty (after strip) key is skipped.
            let (key, value) = match line.split_once('=') {
                Some((k, v)) => (
                    util::strip_with(k, util::DEFAULT_STRIP_CHARSET),
                    util::strip_with(v, util::DEFAULT_STRIP_CHARSET),
                ),
                None => (util::strip(line), String::new()),
            };
            if key.is_empty() {
                continue;
            }
            match self.find(&key) {
                Some(h) => h.parse(option, &value)?,
                None => {
                    // C++: A2_LOG_WARN(fmt("Unknown option: %s", line.c_str()));
                }
            }
        }
        Ok(())
    }

    /// Applies the given key/value pairs, mirroring C++
    /// `parse(Option&, const KeyVals&)`. Unknown keys are ignored.
    pub fn parse_key_vals(
        &self,
        option: &mut Options,
        options: &[(String, String)],
    ) -> Result<(), Exception> {
        for (key, value) in options {
            match self.find(key) {
                Some(h) => h.parse(option, value)?,
                None => {
                    // C++: A2_LOG_WARN(fmt("Unknown option: %s", o.first.c_str()));
                }
            }
        }
        Ok(())
    }

    /// Parses options in argv and writes option name and value to `out` in
    /// NAME=VALUE format. Non-option strings are stored in `nonopts`.
    /// Errors when an unrecognized option is found. Mirrors C++ `parseArg`,
    /// which delegates to `getopt_long`.
    ///
    /// `argv[0]` is the program name. Values of options with erase-after-
    /// parse set are scrubbed from `argv` (replaced with `'*'`), exactly
    /// like the C++ implementation.
    pub fn parse_arg(
        &self,
        out: &mut String,
        nonopts: &mut Vec<String>,
        argv: &mut Vec<String>,
    ) -> Result<(), Exception> {
        let mut i = 1usize; // argv[0] is the program name
        let mut end_of_options = false;
        while i < argv.len() {
            if end_of_options {
                nonopts.push(argv[i].clone());
                i += 1;
                continue;
            }
            let arg = argv[i].clone();
            if arg == "-" || !arg.starts_with('-') {
                // GNU getopt permutes non-options to the end; we simply keep
                // scanning and record them in order of appearance.
                nonopts.push(arg);
                i += 1;
                continue;
            }
            if arg == "--" {
                end_of_options = true;
                i += 1;
                continue;
            }
            if arg.starts_with("--") {
                i = self.parse_long_arg(out, argv, i)?;
            } else {
                i = self.parse_short_args(out, argv, i)?;
            }
        }
        Ok(())
    }

    /// Parses one long-option token (`--name`, `--name=value` or
    /// `--name value`) starting at `argv[i]`; returns the index of the next
    /// argv element to process.
    fn parse_long_arg(
        &self,
        out: &mut String,
        argv: &mut Vec<String>,
        i: usize,
    ) -> Result<usize, Exception> {
        // Own the token parts so that `argv` can be mutated later (erasure).
        let (name, inline_value): (String, Option<String>) = {
            let body = argv[i][2..].to_string();
            match body.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (body, None),
            }
        };

        // Match against registered non-hidden handlers: an exact match wins,
        // otherwise the name must be a unique prefix (getopt_long
        // abbreviation).
        let handler: Option<&dyn OptionHandler> =
            match self.find_non_hidden_by_name(&name) {
                Some(h) => Some(h),
                None => {
                    let matches: Vec<&dyn OptionHandler> = self
                        .handlers
                        .iter()
                        .filter_map(|h| h.as_ref())
                        .filter(|h| !h.is_hidden())
                        .filter(|h| h.get_name().starts_with(&name))
                        .map(|h| &**h)
                        .collect();
                    if matches.len() == 1 {
                        Some(matches[0])
                    } else {
                        None
                    }
                }
            };
        let handler = match handler {
            Some(h) => h,
            None => {
                let token = argv[i].clone();
                return Err(Exception::new(
                    "OptionParser.cc",
                    0,
                    format!("Unknown option '{}'", token),
                ));
            }
        };

        let mut next_i = i + 1;
        let (value, erase_at): (Option<String>, Option<(usize, usize)>) =
            match handler.get_arg_type() {
                ArgType::ReqArg => match inline_value {
                    Some(v) => (Some(v), Some((i, 2 + name.len() + 1))),
                    None => {
                        if i + 1 >= argv.len() {
                            return Err(option_error());
                        }
                        next_i = i + 2;
                        (Some(argv[i + 1].clone()), Some((i + 1, 0)))
                    }
                },
                ArgType::OptArg => match inline_value {
                    // getopt_long only accepts an optional argument in
                    // attached form ("--name=value").
                    Some(v) => (Some(v), Some((i, 2 + name.len() + 1))),
                    None => (None, None),
                },
                ArgType::NoArg => {
                    if inline_value.is_some() {
                        return Err(option_error());
                    }
                    (None, None)
                }
            };

        out.push_str(handler.get_name());
        out.push('=');
        if let Some(v) = &value {
            out.push_str(v);
            if handler.get_erase_after_parse() {
                if let Some((idx, offset)) = erase_at {
                    erase_arg_value(argv, idx, offset);
                }
            }
        }
        out.push('\n');

        Ok(next_i)
    }

    /// Parses a short-option token (`-A`, `-AVALUE` or `-A VALUE`) starting
    /// at `argv[i]`; returns the index of the next argv element to process.
    fn parse_short_args(
        &self,
        out: &mut String,
        argv: &mut Vec<String>,
        i: usize,
    ) -> Result<usize, Exception> {
        let token = argv[i].clone();
        let mut j = 1usize;
        let mut next_i = i + 1;
        while j < token.len() {
            let c = token[j..].chars().next().unwrap();
            let c_len = c.len_utf8();
            let handler = match self.find_by_short_name(c) {
                Some(h) => h,
                None => {
                    // getopt_long returns '?'; for the short-option form
                    // parseArg throws "Failed to parse command-line
                    // options.".
                    return Err(option_error());
                }
            };
            let rest = &token[j + c_len..];
            let arg_type = handler.get_arg_type();
            let (value, erase_at): (Option<String>, Option<(usize, usize)>) =
                match arg_type {
                    ArgType::ReqArg => {
                        if !rest.is_empty() {
                            // Attached value: "-AVALUE".
                            (Some(rest.to_string()), Some((i, j + c_len)))
                        } else if i + 1 < argv.len() {
                            next_i = i + 2;
                            (Some(argv[i + 1].clone()), Some((i + 1, 0)))
                        } else {
                            return Err(option_error());
                        }
                    }
                    ArgType::OptArg => {
                        if !rest.is_empty() {
                            (Some(rest.to_string()), Some((i, j + c_len)))
                        } else {
                            (None, None)
                        }
                    }
                    ArgType::NoArg => {
                        if !rest.is_empty() {
                            return Err(option_error());
                        }
                        (None, None)
                    }
                };

            out.push_str(handler.get_name());
            out.push('=');
            if let Some(v) = &value {
                out.push_str(v);
                if handler.get_erase_after_parse() {
                    if let Some((idx, offset)) = erase_at {
                        erase_arg_value(argv, idx, offset);
                    }
                }
            }
            out.push('\n');

            match arg_type {
                // The (attached or separate) argument completes the cluster.
                ArgType::ReqArg => break,
                _ => j += c_len,
            }
        }
        Ok(next_i)
    }

    fn find_non_hidden_by_name(&self, name: &str) -> Option<&dyn OptionHandler> {
        for slot in self.handlers.iter() {
            if let Some(h) = slot {
                if !h.is_hidden() && h.get_name() == name {
                    return Some(&**h);
                }
            }
        }
        None
    }
}

impl Default for OptionParser {
    fn default() -> Self {
        Self::new()
    }
}
