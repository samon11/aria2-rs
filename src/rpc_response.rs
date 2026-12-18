//! Migrated from aria2 RpcResponse.h / RpcResponse.cc
//!
//! RPC response serialization:
//! - [`to_json`] / [`to_json_batch`]: JSON (and JSONP) encoding of one or
//!   more [`RpcResponse`]s (C++ `rpc::toJson` / `rpc::toJsonBatch`).
//! - [`to_xml`]: XML-RPC methodResponse encoding (C++ `rpc::toXml`).
//!
//! The `gzip` flag of the C++ API is accepted for signature compatibility
//! but not implemented (the C++ requires HAVE_ZLIB; the migrated tests only
//! exercise the non-gzip path).

use crate::json;
use crate::value_base::ValueBase;

/// Authorization state of an RPC response (C++
/// `RpcResponse::authorization_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authorization {
    NotAuthorized,
    Authorized,
}

/// An RPC response (C++ `rpc::RpcResponse`).
#[derive(Debug, Clone)]
pub struct RpcResponse {
    /// 0 for success, non-zero for error.
    pub code: i32,
    /// Authorization state.
    pub authorized: Authorization,
    /// The result parameter (success) or the fault struct (error).
    pub param: ValueBase,
    /// The request id echoed back (C++ stores it as a `ValueBase`; the
    /// tests use `String` or `Null`).
    pub id: ValueBase,
}

impl RpcResponse {
    /// C++ `RpcResponse(code, authorized, param, id)`.
    pub fn new(
        code: i32,
        authorized: Authorization,
        param: ValueBase,
        id: ValueBase,
    ) -> RpcResponse {
        RpcResponse {
            code,
            authorized,
            param,
            id,
        }
    }
}

/// Returns true when the response is not authorized
/// (C++ `rpc::not_authorized`).
pub fn not_authorized(res: &RpcResponse) -> bool {
    res.authorized != Authorization::Authorized
}

/// Escapes a string for XML output (C++ `util::htmlEscape`).
fn html_escape(s: &str) -> String {
    let mut dest = String::with_capacity(s.len());
    for c in s.chars() {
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

/// Encodes a single value as an XML-RPC `<value>` element
/// (C++ `encodeValue` visitor in RpcResponse.cc).
fn encode_value(o: &mut String, value: &ValueBase) {
    match value {
        ValueBase::String(s) => {
            o.push_str("<value><string>");
            o.push_str(&html_escape(&String::from_utf8_lossy(s)));
            o.push_str("</string></value>");
        }
        ValueBase::Integer(i) => {
            o.push_str("<value><int>");
            o.push_str(&i.to_string());
            o.push_str("</int></value>");
        }
        // C++ visits Bool and Null with empty bodies.
        ValueBase::Bool(_) => {}
        ValueBase::Null => {}
        ValueBase::List(list) => {
            o.push_str("<value><array><data>");
            for item in list {
                encode_value(o, item);
            }
            o.push_str("</data></array></value>");
        }
        ValueBase::Dict(dict) => {
            o.push_str("<value><struct>");
            for (key, val) in dict {
                o.push_str("<member><name>");
                o.push_str(&html_escape(key));
                o.push_str("</name>");
                encode_value(o, val);
                o.push_str("</member>");
            }
            o.push_str("</struct></value>");
        }
    }
}

/// Encodes the whole methodResponse document (C++ `encodeAll`).
fn encode_all(o: &mut String, code: i32, param: &ValueBase) {
    o.push_str("<?xml version=\"1.0\"?><methodResponse>");
    if code == 0 {
        o.push_str("<params><param>");
        encode_value(o, param);
        o.push_str("</param></params>");
    } else {
        o.push_str("<fault>");
        encode_value(o, param);
        o.push_str("</fault>");
    }
    o.push_str("</methodResponse>");
}

/// Serializes an [`RpcResponse`] to XML-RPC (C++ `rpc::toXml`).
pub fn to_xml(res: &RpcResponse, _gzip: bool) -> String {
    let mut o = String::new();
    encode_all(&mut o, res.code, &res.param);
    o
}

/// Encodes a single JSON-RPC response object (C++ `encodeJsonAll`).
fn encode_json_all(
    o: &mut String,
    code: i32,
    param: &ValueBase,
    id: &ValueBase,
    callback: &str,
) {
    if !callback.is_empty() {
        o.push_str(callback);
        o.push('(');
    }
    o.push_str("{\"id\":");
    o.push_str(&json::encode(id));
    o.push_str(",\"jsonrpc\":\"2.0\",");
    if code == 0 {
        o.push_str("\"result\":");
    } else {
        o.push_str("\"error\":");
    }
    o.push_str(&json::encode(param));
    o.push('}');
    if !callback.is_empty() {
        o.push(')');
    }
}

/// Serializes an [`RpcResponse`] to JSON; if `callback` is not empty the
/// result is wrapped as JSONP (C++ `rpc::toJson`).
pub fn to_json(res: &RpcResponse, callback: &str, _gzip: bool) -> String {
    let mut o = String::new();
    encode_json_all(&mut o, res.code, &res.param, &res.id, callback);
    o
}

/// Encodes a batch of JSON-RPC responses (C++ `encodeJsonBatchAll`).
fn encode_json_batch_all(o: &mut String, results: &[RpcResponse], callback: &str) {
    if !callback.is_empty() {
        o.push_str(callback);
        o.push('(');
    }
    o.push('[');
    for (i, res) in results.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        encode_json_all(o, res.code, &res.param, &res.id, "");
    }
    o.push(']');
    if !callback.is_empty() {
        o.push(')');
    }
}

/// Serializes a batch of [`RpcResponse`]s to a JSON array; if `callback` is
/// not empty the result is wrapped as JSONP (C++ `rpc::toJsonBatch`).
pub fn to_json_batch(results: &[RpcResponse], callback: &str, _gzip: bool) -> String {
    let mut o = String::new();
    encode_json_batch_all(&mut o, results, callback);
    o
}