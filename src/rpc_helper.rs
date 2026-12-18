//! Migrated from aria2 rpc_helper.h / rpc_helper.cc / RpcRequest.h
//!
//! - [`RpcRequest`]: the parsed XML-RPC / JSON-RPC request (method name +
//!   params list + optional id).
//! - [`xml_parse_memory`]: parses an XML-RPC `methodCall` document into an
//!   [`RpcRequest`] (C++ `rpc::xmlParseMemory`).
//!
//! The C++ `xmlParseMemory` drives the
//! [`XmlRpcRequestParserStateMachine`](crate::xml_rpc_request_parser_state_machine::XmlRpcRequestParserStateMachine)
//! through an expat-based `XmlParser`. Here the same state machine is driven
//! by quick-xml, reproducing the character-buffering behaviour of
//! `ExpatXmlParser` (a buffer is pushed/popped per element according to
//! `needs_characters_buffering`, so text of unknown nested elements is
//! absorbed by the enclosing `<value>` buffer).

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::value_base::ValueBase;
use crate::xml_rpc_request_parser_state_machine::XmlRpcRequestParserStateMachine;

/// A parsed RPC request (C++ `rpc::RpcRequest`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RpcRequest {
    /// The name of the method to invoke.
    pub method_name: String,
    /// The list of parameters (always a [`ValueBase::List`]).
    pub params: ValueBase,
    /// The JSON-RPC request id, if any.
    pub id: Option<ValueBase>,
    /// True when the request came in via JSON-RPC.
    pub json_rpc: bool,
}

impl RpcRequest {
    /// C++ `RpcRequest(methodName, params)`.
    pub fn new(method_name: String, params: ValueBase) -> RpcRequest {
        RpcRequest {
            method_name,
            params,
            id: None,
            json_rpc: false,
        }
    }
}

/// Error returned when an XML-RPC document cannot be parsed
/// (C++ throws `DL_ABORT_EX(MSG_CANNOT_PARSE_XML_RPC_REQUEST)`, caught as
/// `RecoverableException` in the tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlRpcError {
    pub message: String,
}

impl std::fmt::Display for XmlRpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for XmlRpcError {}

/// Parses an XML-RPC `methodCall` document (C++ `rpc::xmlParseMemory`).
///
/// Returns the [`RpcRequest`] on success, or an [`XmlRpcError`] when the
/// document is not well-formed / not a complete XML-RPC request.
pub fn xml_parse_memory(xml: &str) -> Result<RpcRequest, XmlRpcError> {
    let mut psm = XmlRpcRequestParserStateMachine::new();
    parse_xml_into(xml, &mut psm)?;

    // C++: if the current frame value is a List, use it as params;
    // otherwise create an empty List.
    let params = match psm.current_frame_value() {
        Some(v) if matches!(v, ValueBase::List(_)) => {
            psm.pop_current_frame_value().unwrap()
        }
        _ => ValueBase::list(),
    };
    Ok(RpcRequest::new(
        psm.get_method_name().to_string(),
        params,
    ))
}

/// Drives `psm` with the events of an XML document parsed by quick-xml,
/// mirroring the character buffering of aria2's `ExpatXmlParser`.
fn parse_xml_into(
    xml: &str,
    psm: &mut XmlRpcRequestParserStateMachine,
) -> Result<(), XmlRpcError> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut char_stack: Vec<String> = Vec::new();
    let mut depth: i64 = 0;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                depth += 1;
                psm.begin_element(&name);
                if psm.needs_characters_buffering() {
                    char_stack.push(String::new());
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                depth += 1;
                psm.begin_element(&name);
                let chars = if psm.needs_characters_buffering() {
                    char_stack.pop().unwrap_or_default()
                } else {
                    String::new()
                };
                psm.end_element(&name, &chars);
                depth -= 1;
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                depth -= 1;
                if depth < 0 {
                    return Err(XmlRpcError {
                        message: format!("mismatched end tag: {}", name),
                    });
                }
                let chars = if psm.needs_characters_buffering() {
                    char_stack.pop().unwrap_or_default()
                } else {
                    String::new()
                };
                psm.end_element(&name, &chars);
            }
            Ok(Event::Text(e)) => {
                if psm.needs_characters_buffering() {
                    match e.unescape() {
                        Ok(text) => {
                            if let Some(top) = char_stack.last_mut() {
                                top.push_str(&text);
                            }
                        }
                        Err(err) => {
                            return Err(XmlRpcError {
                                message: err.to_string(),
                            })
                        }
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if psm.needs_characters_buffering() {
                    let content = e.into_inner();
                    if let Some(top) = char_stack.last_mut() {
                        top.push_str(&String::from_utf8_lossy(&content));
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(XmlRpcError {
                    message: err.to_string(),
                })
            }
            _ => {}
        }
    }

    // The C++ expat parser reports an error for documents with unclosed
    // elements; reproduce that by requiring the state machine to be back at
    // the initial state (and the element depth to be zero).
    if depth != 0 {
        return Err(XmlRpcError {
            message: "unclosed elements in XML-RPC document".to_string(),
        });
    }
    if !psm.finished() {
        return Err(XmlRpcError {
            message: "incomplete XML-RPC document".to_string(),
        });
    }
    Ok(())
}