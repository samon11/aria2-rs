//! Migrated from aria2 XmlRpcRequestParserController.h /
//! XmlRpcRequestParserController.cc
//!
//! The controller maintains the frame stack used while building the
//! XML-RPC value tree: each `push_frame` moves the current frame (value +
//! optional member name) onto a stack; `pop_struct_frame` /
//! `pop_array_frame` attach the current frame's value to the parent frame
//! (a `Dict` member or a `List` element respectively) and restore the
//! parent as the current frame.

use crate::value_base::ValueBase;

#[derive(Debug, Clone, Default)]
struct StateFrame {
    value: Option<ValueBase>,
    name: String,
}

impl StateFrame {
    /// C++ `StateFrame::validMember`: the frame is usable as a struct member
    /// when it has a value and (unless empty names are allowed) a non-empty
    /// name.
    fn valid_member(&self, allow_empty_member_name: bool) -> bool {
        self.value.is_some() && (allow_empty_member_name || !self.name.is_empty())
    }

    fn reset(&mut self) {
        self.value = None;
        self.name.clear();
    }
}

/// Controls the frame stack of the XML-RPC request parser
/// (C++ `rpc::XmlRpcRequestParserController`).
#[derive(Debug, Default)]
pub struct XmlRpcRequestParserController {
    frame_stack: Vec<StateFrame>,
    current_frame: StateFrame,
    method_name: String,
    allow_empty_member_name: bool,
}

impl XmlRpcRequestParserController {
    pub fn new() -> XmlRpcRequestParserController {
        XmlRpcRequestParserController {
            frame_stack: Vec::new(),
            current_frame: StateFrame::default(),
            method_name: String::new(),
            allow_empty_member_name: false,
        }
    }

    /// Pushes the current frame onto the stack and resets it
    /// (C++ `pushFrame`).
    pub fn push_frame(&mut self) {
        let frame = std::mem::take(&mut self.current_frame);
        self.frame_stack.push(frame);
        self.current_frame = StateFrame::default();
    }

    /// Pops the parent frame; if the current frame is a valid member, its
    /// value is inserted into the parent `Dict` under the current name, and
    /// the parent becomes the current frame (C++ `popStructFrame`).
    pub fn pop_struct_frame(&mut self) {
        let mut parent = self.frame_stack.pop().expect("frame stack empty");
        if self.current_frame.valid_member(self.allow_empty_member_name) {
            let name = std::mem::take(&mut self.current_frame.name);
            let value = self.current_frame.value.take();
            if let (Some(value), Some(parent_value)) = (value, parent.value.as_mut()) {
                parent_value.put(&name, value);
            }
        }
        self.current_frame = parent;
    }

    /// Pops the parent frame; if the current frame has a value, it is
    /// appended to the parent `List`, and the parent becomes the current
    /// frame (C++ `popArrayFrame`).
    pub fn pop_array_frame(&mut self) {
        let mut parent = self.frame_stack.pop().expect("frame stack empty");
        if let Some(value) = self.current_frame.value.take() {
            if let Some(parent_value) = parent.value.as_mut() {
                parent_value.append(value);
            }
        }
        self.current_frame = parent;
    }

    /// Sets the current frame's value (C++ `setCurrentFrameValue`).
    pub fn set_current_frame_value(&mut self, value: ValueBase) {
        self.current_frame.value = Some(value);
    }

    /// Sets the current frame's member name (C++ `setCurrentFrameName`).
    pub fn set_current_frame_name(&mut self, name: &str) {
        self.current_frame.name = name.to_string();
    }

    /// Returns a reference to the current frame's value
    /// (C++ `getCurrentFrameValue`).
    pub fn current_frame_value(&self) -> Option<&ValueBase> {
        self.current_frame.value.as_ref()
    }

    /// Moves the current frame's value out (C++ `popCurrentFrameValue`).
    pub fn pop_current_frame_value(&mut self) -> Option<ValueBase> {
        self.current_frame.value.take()
    }

    /// Sets the method name (C++ `setMethodName`).
    pub fn set_method_name(&mut self, method_name: &str) {
        self.method_name = method_name.to_string();
    }

    /// Returns the method name (C++ `getMethodName`).
    pub fn get_method_name(&self) -> &str {
        &self.method_name
    }

    /// Enables/disables empty member names (C++ `setAllowEmptyMemberName`).
    pub fn set_allow_empty_member_name(&mut self, b: bool) {
        self.allow_empty_member_name = b;
    }

    /// Clears the whole controller state (C++ `reset`).
    pub fn reset(&mut self) {
        self.frame_stack.clear();
        self.current_frame.reset();
        self.method_name.clear();
    }
}