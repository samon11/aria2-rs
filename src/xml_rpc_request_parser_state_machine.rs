//! Migrated from aria2 XmlRpcRequestParserStateMachine.h /
//! XmlRpcRequestParserStateMachine.cc / XmlRpcRequestParserStateImpl.h /
//! XmlRpcRequestParserStateImpl.cc
//!
//! The state machine drives [`XmlRpcRequestParserController`] while an XML
//! document is being parsed. Each XML element transition maps to a state;
//! the states decide which controller operations to perform (push frames,
//! set values/names, pop frames, decode base64, parse integers, ...).
//!
//! The C++ implementation is driven by an expat-based `XmlParser` that calls
//! `beginElement` / `endElement` / character buffering callbacks. The Rust
//! side provides [`parse_xml_into`] (in `rpc_helper`) as the quick-xml
//! driven equivalent.

use crate::base64;
use crate::value_base::ValueBase;
use crate::xml_rpc_request_parser_controller::XmlRpcRequestParserController;

/// The XML-RPC request parser states (C++ `*XmlRpcRequestParserState`
/// classes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlRpcRequestParserState {
    Initial,
    UnknownElement,
    MethodCall,
    MethodName,
    Params,
    Param,
    Value,
    Int,
    String,
    Base64,
    Struct,
    Member,
    Name,
    Array,
    Data,
    ArrayValue,
}

impl XmlRpcRequestParserState {
    /// C++ `needsCharactersBuffering`.
    pub fn needs_characters_buffering(self) -> bool {
        matches!(
            self,
            XmlRpcRequestParserState::MethodName
                | XmlRpcRequestParserState::Value
                | XmlRpcRequestParserState::Int
                | XmlRpcRequestParserState::String
                | XmlRpcRequestParserState::Base64
                | XmlRpcRequestParserState::Name
                | XmlRpcRequestParserState::ArrayValue
        )
    }
}

/// The XML-RPC request parser state machine
/// (C++ `rpc::XmlRpcRequestParserStateMachine`).
#[derive(Debug)]
pub struct XmlRpcRequestParserStateMachine {
    state_stack: Vec<XmlRpcRequestParserState>,
    controller: XmlRpcRequestParserController,
}

impl Default for XmlRpcRequestParserStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl XmlRpcRequestParserStateMachine {
    pub fn new() -> XmlRpcRequestParserStateMachine {
        XmlRpcRequestParserStateMachine {
            state_stack: vec![XmlRpcRequestParserState::Initial],
            controller: XmlRpcRequestParserController::new(),
        }
    }

    /// Resets the state machine (C++ `reset`).
    pub fn reset(&mut self) {
        self.controller.reset();
        self.state_stack.clear();
        self.state_stack.push(XmlRpcRequestParserState::Initial);
    }

    /// True when the character data of the current state must be buffered
    /// (C++ `needsCharactersBuffering`).
    pub fn needs_characters_buffering(&self) -> bool {
        self.state_stack
            .last()
            .copied()
            .unwrap_or(XmlRpcRequestParserState::Initial)
            .needs_characters_buffering()
    }

    /// True when the state stack is back at the initial state
    /// (C++ `finished`).
    pub fn finished(&self) -> bool {
        self.state_stack.last() == Some(&XmlRpcRequestParserState::Initial)
    }

    /// Handles the start of an XML element (C++ `beginElement`).
    pub fn begin_element(&mut self, name: &str) {
        let top = *self.state_stack.last().unwrap();
        match top {
            XmlRpcRequestParserState::Initial => {
                if name == "methodCall" {
                    self.push_state(XmlRpcRequestParserState::MethodCall);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::UnknownElement => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::MethodCall => {
                if name == "methodName" {
                    self.push_state(XmlRpcRequestParserState::MethodName);
                } else if name == "params" {
                    self.controller.set_current_frame_value(ValueBase::list());
                    self.push_state(XmlRpcRequestParserState::Params);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::MethodName => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::Params => {
                if name == "param" {
                    self.controller.push_frame();
                    self.push_state(XmlRpcRequestParserState::Param);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Param => {
                if name == "value" {
                    self.push_state(XmlRpcRequestParserState::Value);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Value => {
                if name == "i4" || name == "int" {
                    self.push_state(XmlRpcRequestParserState::Int);
                } else if name == "struct" {
                    self.controller.set_current_frame_value(ValueBase::dict());
                    self.push_state(XmlRpcRequestParserState::Struct);
                } else if name == "array" {
                    self.controller.set_current_frame_value(ValueBase::list());
                    self.push_state(XmlRpcRequestParserState::Array);
                } else if name == "string" || name == "double" {
                    self.push_state(XmlRpcRequestParserState::String);
                } else if name == "base64" {
                    self.push_state(XmlRpcRequestParserState::Base64);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Int => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::String => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::Base64 => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::Struct => {
                if name == "member" {
                    self.controller.push_frame();
                    self.push_state(XmlRpcRequestParserState::Member);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Member => {
                if name == "name" {
                    self.push_state(XmlRpcRequestParserState::Name);
                } else if name == "value" {
                    self.push_state(XmlRpcRequestParserState::Value);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Name => {
                self.push_unknown_element();
            }
            XmlRpcRequestParserState::Array => {
                if name == "data" {
                    self.push_state(XmlRpcRequestParserState::Data);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::Data => {
                if name == "value" {
                    self.controller.push_frame();
                    self.push_state(XmlRpcRequestParserState::ArrayValue);
                } else {
                    self.push_unknown_element();
                }
            }
            XmlRpcRequestParserState::ArrayValue => {
                // ArrayValueXmlRpcRequestParserState extends
                // ValueXmlRpcRequestParserState: same beginElement.
                if name == "i4" || name == "int" {
                    self.push_state(XmlRpcRequestParserState::Int);
                } else if name == "struct" {
                    self.controller.set_current_frame_value(ValueBase::dict());
                    self.push_state(XmlRpcRequestParserState::Struct);
                } else if name == "array" {
                    self.controller.set_current_frame_value(ValueBase::list());
                    self.push_state(XmlRpcRequestParserState::Array);
                } else if name == "string" || name == "double" {
                    self.push_state(XmlRpcRequestParserState::String);
                } else if name == "base64" {
                    self.push_state(XmlRpcRequestParserState::Base64);
                } else {
                    self.push_unknown_element();
                }
            }
        }
    }

    /// Handles the end of an XML element with its buffered character data
    /// (C++ `endElement`). The state is popped afterwards.
    pub fn end_element(&mut self, _name: &str, characters: &str) {
        let top = *self.state_stack.last().unwrap();
        match top {
            XmlRpcRequestParserState::Initial => {}
            XmlRpcRequestParserState::UnknownElement => {}
            XmlRpcRequestParserState::MethodCall => {}
            XmlRpcRequestParserState::MethodName => {
                self.controller
                    .set_method_name(characters);
            }
            XmlRpcRequestParserState::Params => {}
            XmlRpcRequestParserState::Param => {
                self.controller.pop_array_frame();
            }
            XmlRpcRequestParserState::Value => {
                // XML-RPC specification says that if no data type tag is
                // used, the data must be treated as string. To prevent from
                // overwriting current frame value, we first check it is
                // still null.
                if self.controller.current_frame_value().is_none() && !characters.is_empty() {
                    self.controller
                        .set_current_frame_value(ValueBase::string(characters));
                }
            }
            XmlRpcRequestParserState::Int => {
                if let Some(value) = parse_i32_no_throw(characters) {
                    self.controller
                        .set_current_frame_value(ValueBase::integer(value as i64));
                }
                // Else: leave the current frame value null.
            }
            XmlRpcRequestParserState::String => {
                self.controller
                    .set_current_frame_value(ValueBase::string(characters));
            }
            XmlRpcRequestParserState::Base64 => {
                let decoded = base64::decode(characters).unwrap_or_default();
                self.controller
                    .set_current_frame_value(ValueBase::string_bytes(&decoded));
            }
            XmlRpcRequestParserState::Struct => {}
            XmlRpcRequestParserState::Member => {
                self.controller.pop_struct_frame();
            }
            XmlRpcRequestParserState::Name => {
                self.controller.set_current_frame_name(characters);
            }
            XmlRpcRequestParserState::Array => {}
            XmlRpcRequestParserState::Data => {}
            XmlRpcRequestParserState::ArrayValue => {
                // ArrayValueXmlRpcRequestParserState::endElement calls
                // ValueXmlRpcRequestParserState::endElement then
                // popArrayFrame.
                if self.controller.current_frame_value().is_none() && !characters.is_empty() {
                    self.controller
                        .set_current_frame_value(ValueBase::string(characters));
                }
                self.controller.pop_array_frame();
            }
        }
        self.state_stack.pop();
    }

    fn push_state(&mut self, state: XmlRpcRequestParserState) {
        self.state_stack.push(state);
    }

    fn push_unknown_element(&mut self) {
        self.state_stack.push(XmlRpcRequestParserState::UnknownElement);
    }

    // Controller delegates (C++ XmlRpcRequestParserStateMachine passthroughs).

    pub fn set_method_name(&mut self, method_name: &str) {
        self.controller.set_method_name(method_name);
    }

    pub fn get_method_name(&self) -> &str {
        self.controller.get_method_name()
    }

    pub fn pop_array_frame(&mut self) {
        self.controller.pop_array_frame();
    }

    pub fn pop_struct_frame(&mut self) {
        self.controller.pop_struct_frame();
    }

    pub fn push_frame(&mut self) {
        self.controller.push_frame();
    }

    pub fn set_current_frame_value(&mut self, value: ValueBase) {
        self.controller.set_current_frame_value(value);
    }

    pub fn current_frame_value(&self) -> Option<&ValueBase> {
        self.controller.current_frame_value()
    }

    pub fn pop_current_frame_value(&mut self) -> Option<ValueBase> {
        self.controller.pop_current_frame_value()
    }

    pub fn set_current_frame_name(&mut self, name: &str) {
        self.controller.set_current_frame_name(name);
    }

    pub fn set_allow_empty_member_name(&mut self, b: bool) {
        self.controller.set_allow_empty_member_name(b);
    }
}

/// Mirrors C++ `util::parseIntNoThrow` for base 10: parses an `i32`,
/// tolerating trailing whitespace; returns `None` on invalid input or
/// out-of-range values.
fn parse_i32_no_throw(s: &str) -> Option<i32> {
    let trimmed = s.trim_end_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<i32>().ok()
}