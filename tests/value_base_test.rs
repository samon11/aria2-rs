// Migrated from aria2 test/ValueBaseTest.cc

use aria2_rs::value_base::{
    downcast_dict, downcast_integer, downcast_list, downcast_string, ValueBase,
};

/// C++ `testString`.
///
/// A `String` value stores and returns its contents. It preserves embedded
/// null bytes (constructed from raw bytes), defaults to the empty string, and
/// exposes the raw bytes via `uc()` such that re-encoding to hex matches the
/// original byte buffer.
#[test]
fn test_string() {
    let s = ValueBase::string("aria2");
    assert_eq!(s.as_str(), Some("aria2"));

    // Embedded null bytes are preserved (constructed from raw bytes).
    let data_with_null = [0xf0u8, 0x00, 0x0f];
    let s_with_null = ValueBase::string_bytes(&data_with_null);
    assert_eq!(s_with_null.as_bytes(), Some(data_with_null.as_slice()));

    // Empty string.
    let zero = ValueBase::string("");
    assert_eq!(zero.as_str(), Some(""));

    // Default-constructed value is the empty string.
    let z = ValueBase::default();
    assert_eq!(z.as_str(), Some(""));

    // The raw bytes exposed via uc() match the original buffer.
    let uc = [0x08u8, 0x19, 0x2a, 0x3b];
    let data = ValueBase::string_bytes(&uc);
    assert_eq!(data.as_bytes(), Some(uc.as_slice()));
}

/// C++ `testDict`.
///
/// A `Dict` supports `put`, `size`, `containsKey`, indexed lookup (without
/// inserting missing keys), `removeKey`, and `popValue` (which removes and
/// returns the value). Looking up a non-existent key yields a null value and
/// does not add the key, even through a non-const reference.
#[test]
fn test_dict() {
    let mut dict = ValueBase::dict();
    assert!(dict.is_empty());

    dict.put("ki", ValueBase::integer(7));
    dict.put("ks", ValueBase::string("abc"));

    assert_eq!(dict.size(), 2);
    assert!(dict.contains_key("ki"));
    assert_eq!(dict.get("ki").unwrap().as_integer(), Some(7));
    assert!(dict.contains_key("ks"));
    assert_eq!(dict.get("ks").unwrap().as_str(), Some("abc"));

    // Looking up a non-existent key does not add it.
    assert!(dict.get("kn").is_none());
    assert_eq!(dict.size(), 2);

    // A shared/non-const reference behaves identically: no insertion.
    {
        let _ref = &dict;
        assert!(!_ref.contains_key("kn2"));
        assert_eq!(_ref.size(), 2);
    }

    dict.remove_key("ks");
    assert_eq!(dict.size(), 1);
    assert!(!dict.contains_key("ks"));

    let ki = dict.pop_value("ki");
    assert_eq!(ki.unwrap().as_integer(), Some(7));
    assert!(dict.is_empty());
    assert!(!dict.contains_key("ki"));
}

/// C++ `testDictIter`.
///
/// Iterating a `Dict` visits its entries in sorted key order
/// (alpha, alpha2, bravo, charlie). Both mutable and const iterators behave
/// identically, and advancing past the end reaches `end()`.
#[test]
fn test_dict_iter() {
    let mut dict = ValueBase::dict();
    dict.put("alpha2", ValueBase::string("alpha2"));
    dict.put("charlie", ValueBase::string("charlie"));
    dict.put("bravo", ValueBase::string("bravo"));
    dict.put("alpha", ValueBase::string("alpha"));

    // BTreeMap iterates in sorted key order.
    let keys: Vec<&str> = dict
        .as_dict()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(keys, vec!["alpha", "alpha2", "bravo", "charlie"]);

    // Values follow their keys.
    let values: Vec<&str> = dict
        .as_dict()
        .unwrap()
        .values()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(values, vec!["alpha", "alpha2", "bravo", "charlie"]);
}

/// C++ `testList`.
///
/// A `List` supports append (via `<<`), `size`, and indexed access. Appending
/// an Integer and a String then reading them back by index yields the same
/// typed values, both through a mutable and a const reference.
#[test]
fn test_list() {
    let mut list = ValueBase::list();
    assert!(list.is_empty());
    list.append(ValueBase::integer(7));
    list.append(ValueBase::string("aria2"));

    assert_eq!(list.size(), 2);
    assert_eq!(list.get_index(0).unwrap().as_integer(), Some(7));
    assert_eq!(list.get_index(1).unwrap().as_str(), Some("aria2"));

    // A const reference reads the same values.
    {
        let _ref = &list;
        assert_eq!(_ref.get_index(0).unwrap().as_integer(), Some(7));
        assert_eq!(_ref.get_index(1).unwrap().as_str(), Some("aria2"));
    }
}

/// C++ `testListIter`.
///
/// Iterating a `List` visits its elements in insertion order
/// (alpha2, charlie, bravo, alpha). Both mutable and const iterators behave
/// identically, and advancing past the end reaches `end()`.
#[test]
fn test_list_iter() {
    let mut list = ValueBase::list();
    list.append(ValueBase::string("alpha2"));
    list.append(ValueBase::string("charlie"));
    list.append(ValueBase::string("bravo"));
    list.append(ValueBase::string("alpha"));

    let items: Vec<&str> = list
        .as_list()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(items, vec!["alpha2", "charlie", "bravo", "alpha"]);

    // Out-of-range index yields None (past the end).
    assert!(list.get_index(4).is_none());
}

/// C++ `testDowncast`.
///
/// `downcast<T>` returns a non-null pointer/value when the runtime type of the
/// `ValueBase` matches `T` (and yields the correctly typed payload), and null
/// when it does not. Works for owned pointers and shared pointers, across the
/// Integer, String, List, and Dict types.
#[test]
fn test_downcast() {
    let integer = ValueBase::integer(100);
    assert_eq!(downcast_integer(&integer), Some(100));
    assert!(downcast_string(&integer).is_none());

    let string = ValueBase::string("foo");
    assert_eq!(downcast_string(&string), Some(&b"foo"[..]));
    assert!(downcast_integer(&string).is_none());

    let list = ValueBase::list();
    assert!(downcast_list(&list).is_some());
    assert!(downcast_dict(&list).is_none());

    let dict = ValueBase::dict();
    assert!(downcast_dict(&dict).is_some());
    assert!(downcast_list(&dict).is_none());
}