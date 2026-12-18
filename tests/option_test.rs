// Migrated from aria2 test/OptionTest.cc

//! Integration tests for the Option module.

use aria2_rs::option::{
    Options, PREF_TIMEOUT, PREF_DIR, PREF_DAEMON, PREF_OUT,
};
use std::rc::Rc;
use std::cell::RefCell;

#[test]
fn test_put_and_get() {
    let mut op = Options::new();
    op.put(PREF_TIMEOUT, "value");

    assert!(op.defined(PREF_TIMEOUT));
    assert_eq!(op.get(PREF_TIMEOUT), Some("value"));
}

#[test]
fn test_put_and_get_as_int() {
    let mut op = Options::new();
    op.put(PREF_TIMEOUT, "1000");

    assert!(op.defined(PREF_TIMEOUT));
    assert_eq!(op.get_as_int(PREF_TIMEOUT), 1000);
}

#[test]
fn test_put_and_get_as_double() {
    let mut op = Options::new();
    op.put(PREF_TIMEOUT, "10.0");

    assert_eq!(op.get_as_double(PREF_TIMEOUT), 10.0);
}

#[test]
fn test_defined() {
    let mut op = Options::new();
    op.put(PREF_TIMEOUT, "v");
    op.put(PREF_DIR, "");
    assert!(op.defined(PREF_TIMEOUT));
    assert!(op.defined(PREF_DIR));
    assert!(!op.defined(PREF_DAEMON));
}

#[test]
fn test_blank() {
    let mut op = Options::new();
    op.put(PREF_TIMEOUT, "v");
    op.put(PREF_DIR, "");
    assert!(!op.blank(PREF_TIMEOUT));
    assert!(op.blank(PREF_DIR));
    assert!(op.blank(PREF_DAEMON));
}

#[test]
fn test_merge() {
    let mut src = Options::new();
    src.put(PREF_TIMEOUT, "100");
    src.put(PREF_DAEMON, "true");
    let mut dest = Options::new();
    dest.put(PREF_DAEMON, "false");
    dest.put(PREF_DIR, "foo");
    dest.merge(&src);
    assert_eq!(dest.get_as_int(PREF_TIMEOUT), 100);
    assert!(dest.get_as_bool(PREF_DAEMON));
    assert_eq!(dest.get(PREF_DIR), Some("foo"));
    assert!(!dest.defined(PREF_OUT));
}

#[test]
fn test_parent() {
    let mut child = Options::new();
    let parent = Rc::new(RefCell::new(Options::new()));
    parent.borrow_mut().put(PREF_TIMEOUT, "100");
    child.put(PREF_DIR, "foo");

    // Before setting parent, child does not see parent's values.
    assert!(!child.defined(PREF_TIMEOUT));
    assert!(!child.defined_local(PREF_TIMEOUT));

    child.set_parent(parent.clone());

    // After setting parent, child can see parent's values.
    assert!(child.defined(PREF_TIMEOUT));
    assert_eq!(child.get_str(PREF_TIMEOUT), "100");
    assert_eq!(child.get_as_int(PREF_TIMEOUT), 100);
    assert!(!child.defined_local(PREF_TIMEOUT));

    // blank: child has PREF_DIR set to "foo" (non-empty), so not blank.
    assert!(!child.blank(PREF_DIR));
    // Override PREF_DIR with empty string locally.
    child.put(PREF_DIR, "");
    assert!(child.blank(PREF_DIR));
    // PREF_TIMEOUT is not blank (inherited "100" from parent).
    assert!(!child.blank(PREF_TIMEOUT));

    // Override PREF_TIMEOUT locally.
    child.put(PREF_TIMEOUT, "200");
    assert!(child.defined(PREF_TIMEOUT));
    assert!(child.defined_local(PREF_TIMEOUT));
    assert_eq!(child.get_str(PREF_TIMEOUT), "200");

    // Remove the local override; parent value should be visible again.
    child.remove_local(PREF_TIMEOUT);
    assert!(child.defined(PREF_TIMEOUT));
    assert!(!child.defined_local(PREF_TIMEOUT));
}

#[test]
fn test_remove() {
    let mut child = Options::new();
    let parent = Rc::new(RefCell::new(Options::new()));
    child.set_parent(parent.clone());

    child.put(PREF_DIR, "foo");
    child.put(PREF_TIMEOUT, "200");
    parent.borrow_mut().put(PREF_DIR, "bar");
    parent.borrow_mut().put(PREF_TIMEOUT, "400");

    // remove() removes from the entire hierarchy (child + parent).
    child.remove(PREF_DIR);
    assert!(!child.defined(PREF_DIR));

    // removeLocal() only removes from the child; parent still has the value.
    child.remove_local(PREF_TIMEOUT);
    assert!(!child.defined_local(PREF_TIMEOUT));
    assert!(child.defined(PREF_TIMEOUT));
    assert!(parent.borrow().defined(PREF_TIMEOUT));
}