//! Migrated from aria2 `SingletonHolder.h`.
//!
//! [`SingletonHolder`] stores a single global instance of a type. The C++
//! original overloads `instance()` (one-argument form installs the value,
//! zero-argument form reads it). Rust does not allow overloading, so the port
//! exposes [`SingletonHolder::set`] to install a value and
//! [`SingletonHolder::instance`] to read it.
//!
//! The value is stored in thread-local storage keyed by the type's [`TypeId`],
//! so each distinct `T` gets its own slot and tests running in parallel do not
//! interfere with one another.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;

thread_local! {
    static STORE: RefCell<HashMap<TypeId, Box<dyn Any>>> =
        RefCell::new(HashMap::new());
}

/// A holder for a single global instance of `T`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SingletonHolder<T> {
    _marker: PhantomData<fn() -> T>,
}

impl<T> SingletonHolder<T> {
    /// Installs `value` as the singleton instance, replacing any previous
    /// value.
    pub fn set(value: T)
    where
        T: Clone + 'static,
    {
        STORE.with(|s| {
            s.borrow_mut()
                .insert(TypeId::of::<T>(), Box::new(value));
        });
    }
}

impl<T> SingletonHolder<T> {
    /// Returns a clone of the current singleton instance.
    ///
    /// # Panics
    ///
    /// Panics if no instance has been installed via [`SingletonHolder::set`].
    pub fn instance() -> T
    where
        T: Clone + 'static,
    {
        STORE.with(|s| {
            let store = s.borrow();
            store
                .get(&TypeId::of::<T>())
                .and_then(|v| v.downcast_ref::<T>())
                .cloned()
                .expect("SingletonHolder::instance called before set")
        })
    }
}