//! Migrated from aria2 json.h / json.cc
//!
//! JSON helper layer:
//! - [`json_escape`] / [`encode`]: serialize [`ValueBase`](crate::value_base::ValueBase)
//!   trees to JSON text.
//! - [`decode_get_params`]: decode JSON-RPC HTTP GET query parameters
//!   (base64 + percent-encoded `params`, `method`, `id`, `jsoncallback`).
//!
//! The C++ `json::encode` is a template over an output stream driven by a
//! `ValueBaseVisitor`; here it is a plain recursive function. Dict keys are
//! emitted in sorted order because `ValueBase::Dict` is a `BTreeMap`
//! (mirroring `std::map`).

use crate::base64;
use crate::value_base::ValueBase;

/// Escapes a string for JSON output (C++ `json::jsonEscape`).
///
/// - `"` -> `\"`, `\` -> `\\`, `/` -> `\/`
/// - `\b`, `\f`, `\n`, `\r`, `\t` -> two-character escapes
/// - control bytes `0x00..=0x1F` -> `\u00XX` (uppercase hex)
/// - all other bytes pass through unchanged
pub fn json_escape(s: &str) -> String {
    let mut t = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => t.push_str("\\\""),
            '\\' => t.push_str("\\\\"),
            '/' => t.push_str("\\/"),
            '\u{08}' => t.push_str("\\b"),
            '\u{0C}' => t.push_str("\\f"),
            '\n' => t.push_str("\\n"),
            '\r' => t.push_str("\\r"),
            '\t' => t.push_str("\\t"),
            c if (c as u32) <= 0x1F => {
                // C++ emits \u00XX with uppercase hex digits.
                t.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => t.push(c),
        }
    }
    t
}

/// Serializes a [`ValueBase`] tree to JSON text (C++ `json::encode`).
pub fn encode(value: &ValueBase) -> String {
    let mut out = String::new();
    encode_value(&mut out, value);
    out
}

fn encode_value(out: &mut String, value: &ValueBase) {
    match value {
        ValueBase::String(s) => {
            out.push('"');
            out.push_str(&json_escape(&String::from_utf8_lossy(s)));
            out.push('"');
        }
        ValueBase::Integer(i) => out.push_str(&i.to_string()),
        ValueBase::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        ValueBase::Null => out.push_str("null"),
        ValueBase::List(list) => {
            out.push('[');
            for (i, item) in list.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_value(out, item);
            }
            out.push(']');
        }
        ValueBase::Dict(dict) => {
            out.push('{');
            for (i, (key, val)) in dict.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('"');
                out.push_str(&json_escape(key));
                out.push_str("\":");
                encode_value(out, val);
            }
            out.push('}');
        }
    }
}

/// The decoded JSON-RPC GET request (C++ `json::JsonGetParam`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonGetParam {
    /// The JSON-RPC request body (object or batch array as JSON text).
    pub request: String,
    /// The JSONP callback name, empty if absent.
    pub callback: String,
}

/// Percent-encodes a string using RFC 3986 unreserved characters
/// (`A-Z a-z 0-9 - . _ ~`); everything else becomes `%XX` (uppercase hex).
/// Mirrors C++ `util::percentEncode`.
pub fn percent_encode(s: &str) -> String {
    let mut dest = String::with_capacity(s.len());
    for b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            dest.push(*b as char);
        } else {
            dest.push_str(&format!("%{:02X}", b));
        }
    }
    dest
}

/// Percent-decodes a string: `%XX` sequences become the corresponding byte,
/// everything else passes through. Mirrors C++ `util::percentDecode`.
pub fn percent_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            let hi = (bytes[i + 1] as char).to_digit(16).unwrap() as u8;
            let lo = (bytes[i + 2] as char).to_digit(16).unwrap() as u8;
            result.push(hi * 16 + lo);
            i += 3;
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    result
}

/// Decodes a JSON-RPC request from a GET query parameter string
/// (C++ `json::decodeGetParams`).
///
/// `query` must start with `'?'`. The function identifies the method name
/// (`method=`), the id (`id=`, always treated as string), the parameters
/// (`params=`, base64-encoded JSON after percent-decoding) and the JSONP
/// callback (`jsoncallback=`). If both method and id are missing, `params`
/// is treated as a batch call and becomes the whole request.
pub fn decode_get_params(query: &str) -> JsonGetParam {
    let mut json_request = String::new();
    let mut callback = String::new();
    if query.is_empty() || !query.starts_with('?') {
        return JsonGetParam {
            request: json_request,
            callback,
        };
    }

    // C++ uses Scip (iterator pairs); empty means "absent".
    let mut method: Option<&str> = None;
    let mut id: Option<&str> = None;
    let mut params: Option<&str> = None;

    for part in query[1..].split('&') {
        if let Some(v) = part.strip_prefix("method=") {
            if !v.is_empty() {
                method = Some(v);
            }
        } else if let Some(v) = part.strip_prefix("id=") {
            if !v.is_empty() {
                id = Some(v);
            }
        } else if let Some(v) = part.strip_prefix("params=") {
            if !v.is_empty() {
                params = Some(v);
            }
        } else if let Some(v) = part.strip_prefix("jsoncallback=") {
            callback = v.to_string();
        }
    }

    // Percent-decode then base64-decode the params value.
    let json_param = match params {
        Some(p) => {
            let bytes = percent_decode(p);
            match std::str::from_utf8(&bytes) {
                Ok(txt) => base64::decode(txt)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default(),
                Err(_) => String::new(),
            }
        }
        None => String::new(),
    };

    if method.is_none() && id.is_none() {
        // Assume batch call.
        json_request = json_param;
    } else {
        json_request.push('{');
        if let Some(m) = method {
            json_request.push_str("\"method\":\"");
            json_request.push_str(m);
            json_request.push('"');
        }
        if let Some(i) = id {
            json_request.push_str(",\"id\":\"");
            json_request.push_str(i);
            json_request.push('"');
        }
        if params.is_some() {
            json_request.push_str(",\"params\":");
            json_request.push_str(&json_param);
        }
        json_request.push('}');
    }

    JsonGetParam {
        request: json_request,
        callback,
    }
}