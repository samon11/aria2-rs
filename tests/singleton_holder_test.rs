// Migrated from aria2 test/SingletonHolderTest.cc

use aria2_rs::singleton_holder::SingletonHolder;

/// Mirror of the C++ test helper class `M`.
#[derive(Clone)]
struct M {
    greeting: String,
}

impl M {
    fn new(greeting: &str) -> Self {
        Self {
            greeting: greeting.to_string(),
        }
    }

    fn greeting(&self) -> &str {
        &self.greeting
    }

    fn set_greeting(&mut self, greeting: &str) {
        self.greeting = greeting.to_string();
    }
}

#[test]
fn test_instance() {
    // The C++ original overloads instance(): the one-argument form installs
    // the value, the zero-argument form reads it. The Rust port splits this
    // into set() and instance().
    SingletonHolder::<M>::set(M::new("Hello world."));
    assert_eq!(SingletonHolder::<M>::instance().greeting(), "Hello world.");

    // The C++ test mutates the singleton in place through the returned
    // reference. Since the Rust port returns a clone, mutate the clone and
    // re-install it to emulate the same behavior.
    let mut m = SingletonHolder::<M>::instance();
    m.set_greeting("Yes, it worked!");
    SingletonHolder::<M>::set(m);
    assert_eq!(
        SingletonHolder::<M>::instance().greeting(),
        "Yes, it worked!"
    );
}