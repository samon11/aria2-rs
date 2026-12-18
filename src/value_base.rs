//! Migrated from aria2 ValueBase.h / ValueBase.cc
//!
//! `ValueBase` is a typed union node used to build the value trees of the
//! JSON and XML-RPC parsers. The C++ implementation uses a class hierarchy
//! (`String`, `Integer`, `Bool`, `Null`, `List`, `Dict`) with virtual
//! `accept`/`downcast` visitors; here it is modelled as a Rust enum with
//! typed accessor methods that play the same role as `downcast<T>()`.

use std::collections::BTreeMap;

/// A single value node of the JSON / XML-RPC value tree.
///
/// Mirrors the C++ `ValueBase` subclasses:
/// - `String(Vec<u8>)`  <-> `String` (raw bytes, may contain NUL)
/// - `Integer(i64)`     <-> `Integer`
/// - `Bool(bool)`       <-> `Bool`
/// - `Null`             <-> `Null`
/// - `List(Vec<..>)`    <-> `List`
/// - `Dict(BTreeMap)`   <-> `Dict` (keys are sorted, like `std::map`)
#[derive(Debug, Clone, PartialEq)]
pub enum ValueBase {
    String(Vec<u8>),
    Integer(i64),
    Bool(bool),
    Null,
    List(Vec<ValueBase>),
    Dict(BTreeMap<String, ValueBase>),
}

impl ValueBase {
    /// Creates a `String` value from a UTF-8 string.
    pub fn string(s: &str) -> ValueBase {
        ValueBase::String(s.as_bytes().to_vec())
    }

    /// Creates a `String` value from raw bytes. The bytes are preserved
    /// verbatim, including embedded NUL bytes (C++ `String(data, length)`).
    pub fn string_bytes(data: &[u8]) -> ValueBase {
        ValueBase::String(data.to_vec())
    }

    /// Creates an `Integer` value.
    pub fn integer(i: i64) -> ValueBase {
        ValueBase::Integer(i)
    }

    /// Creates a `Bool` value.
    pub fn boolean(b: bool) -> ValueBase {
        ValueBase::Bool(b)
    }

    /// Creates a `Null` value.
    pub fn null() -> ValueBase {
        ValueBase::Null
    }

    /// Creates an empty `List` value.
    pub fn list() -> ValueBase {
        ValueBase::List(Vec::new())
    }

    /// Creates an empty `Dict` value.
    pub fn dict() -> ValueBase {
        ValueBase::Dict(BTreeMap::new())
    }

    /// Returns the string payload as `&str`, or `None` if this is not a
    /// `String` or its bytes are not valid UTF-8.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            ValueBase::String(s) => std::str::from_utf8(s).ok(),
            _ => None,
        }
    }

    /// Returns the raw bytes of a `String` value (C++ `uc()`), or `None`.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            ValueBase::String(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the integer payload, or `None` if this is not an `Integer`.
    pub fn as_integer(&self) -> Option<i64> {
        match self {
            ValueBase::Integer(i) => Some(*i),
            _ => None,
        }
    }

    /// Returns the bool payload, or `None` if this is not a `Bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            ValueBase::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns true if this is a `Null` value.
    pub fn is_null(&self) -> bool {
        matches!(self, ValueBase::Null)
    }

    /// Returns the list payload as a slice, or `None` if not a `List`.
    pub fn as_list(&self) -> Option<&[ValueBase]> {
        match self {
            ValueBase::List(l) => Some(l),
            _ => None,
        }
    }

    /// Returns the dict payload, or `None` if not a `Dict`.
    pub fn as_dict(&self) -> Option<&BTreeMap<String, ValueBase>> {
        match self {
            ValueBase::Dict(d) => Some(d),
            _ => None,
        }
    }

    /// Mutable access to the list payload.
    pub fn as_list_mut(&mut self) -> Option<&mut Vec<ValueBase>> {
        match self {
            ValueBase::List(l) => Some(l),
            _ => None,
        }
    }

    /// Mutable access to the dict payload.
    pub fn as_dict_mut(&mut self) -> Option<&mut BTreeMap<String, ValueBase>> {
        match self {
            ValueBase::Dict(d) => Some(d),
            _ => None,
        }
    }

    /// Returns the number of elements in a `List` or `Dict` (C++ `size()`).
    pub fn size(&self) -> usize {
        match self {
            ValueBase::List(l) => l.len(),
            ValueBase::Dict(d) => d.len(),
            _ => 0,
        }
    }

    /// Returns true if a `List` or `Dict` is empty (C++ `empty()`).
    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// Appends a value to a `List` (C++ `List::append` / `operator<<`).
    /// Does nothing if this is not a `List`.
    pub fn append(&mut self, v: ValueBase) {
        if let ValueBase::List(l) = self {
            l.push(v);
        }
    }

    /// Alias for [`ValueBase::append`].
    pub fn push(&mut self, v: ValueBase) {
        self.append(v);
    }

    /// Returns the element at `index` of a `List` (C++ `List::get`), or
    /// `None` if out of range or not a `List`.
    pub fn get_index(&self, index: usize) -> Option<&ValueBase> {
        match self {
            ValueBase::List(l) => l.get(index),
            _ => None,
        }
    }

    /// Sets the element at `index` of a `List` (C++ `List::set`).
    pub fn set_index(&mut self, index: usize, v: ValueBase) {
        if let ValueBase::List(l) = self {
            if index < l.len() {
                l[index] = v;
            }
        }
    }

    /// Inserts or replaces a key in a `Dict` (C++ `Dict::put`).
    /// Does nothing if this is not a `Dict`.
    pub fn put(&mut self, key: &str, v: ValueBase) {
        if let ValueBase::Dict(d) = self {
            d.insert(key.to_string(), v);
        }
    }

    /// Looks up `key` in a `Dict` (C++ `Dict::get` / `operator[]`).
    /// Returns `None` for a missing key; the key is NOT inserted
    /// (matching the C++ behaviour of `operator[]` on a non-const map).
    pub fn get(&self, key: &str) -> Option<&ValueBase> {
        match self {
            ValueBase::Dict(d) => d.get(key),
            _ => None,
        }
    }

    /// Returns true if `key` exists in a `Dict` (C++ `Dict::containsKey`).
    pub fn contains_key(&self, key: &str) -> bool {
        match self {
            ValueBase::Dict(d) => d.contains_key(key),
            _ => false,
        }
    }

    /// Removes `key` from a `Dict` (C++ `Dict::removeKey`).
    pub fn remove_key(&mut self, key: &str) {
        if let ValueBase::Dict(d) = self {
            d.remove(key);
        }
    }

    /// Removes `key` from a `Dict` and returns its value
    /// (C++ `Dict::popValue`).
    pub fn pop_value(&mut self, key: &str) -> Option<ValueBase> {
        match self {
            ValueBase::Dict(d) => d.remove(key),
            _ => None,
        }
    }
}

impl Default for ValueBase {
    fn default() -> ValueBase {
        ValueBase::String(Vec::new())
    }
}

/// Downcast helpers mirroring the C++ `downcast<T>()` template: they return
/// the typed payload when the runtime type matches, `None` otherwise.

/// C++ `downcast<String>`: returns the raw string bytes.
pub fn downcast_string(v: &ValueBase) -> Option<&[u8]> {
    v.as_bytes()
}

/// C++ `downcast<Integer>`.
pub fn downcast_integer(v: &ValueBase) -> Option<i64> {
    v.as_integer()
}

/// C++ `downcast<Bool>`.
pub fn downcast_bool(v: &ValueBase) -> Option<bool> {
    v.as_bool()
}

/// C++ `downcast<List>`.
pub fn downcast_list(v: &ValueBase) -> Option<&[ValueBase]> {
    v.as_list()
}

/// C++ `downcast<Dict>`.
pub fn downcast_dict(v: &ValueBase) -> Option<&BTreeMap<String, ValueBase>> {
    v.as_dict()
}

/// C++ `downcast<Null>`: returns the value itself when it is Null.
pub fn downcast_null(v: &ValueBase) -> Option<&ValueBase> {
    if v.is_null() {
        Some(v)
    } else {
        None
    }
}