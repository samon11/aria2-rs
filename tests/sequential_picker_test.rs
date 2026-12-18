// Migrated from aria2 test/SequentialPickerTest.cc
use aria2_rs::sequential_picker::SequentialPicker;

/// Mirrors SequentialPickerTest::testPick.
#[test]
fn test_pick() {
    let mut picker = SequentialPicker::<i32>::new();

    // Test initial state
    assert!(!picker.is_picked());
    assert!(!picker.has_next());
    assert_eq!(0, picker.count_entry_in_queue());

    // Add entries
    picker.push_entry(1);
    picker.push_entry(2);

    assert!(picker.has_next());
    assert_eq!(2, picker.count_entry_in_queue());

    // Pick first entry
    picker.pick_next();

    assert!(picker.is_picked());
    assert_eq!(Some(&1), picker.get_picked_entry());

    // Drop picked entry
    picker.drop_picked_entry();

    assert!(!picker.is_picked());
    assert!(picker.has_next());

    // Pick second entry
    picker.pick_next();

    assert_eq!(Some(&2), picker.get_picked_entry());
    assert!(!picker.has_next());
}
