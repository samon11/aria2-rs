// Migrated from aria2 test/SpeedCalcTest.cc

use aria2_rs::speed_calc::SpeedCalc;

/// C++ testUpdate: Creates a SpeedCalc instance and calls update(1000)
/// to verify basic speed calculation tracking works without error.
#[test]
fn test_update() {
    let mut calc = SpeedCalc::new();
    calc.update(1000);

    // The update opened a time slot inside the 10s window, so the window
    // speed is positive and becomes the new maximum.
    assert!(calc.calculate_speed() > 0);
    assert!(calc.get_max_speed() > 0);
    // The newest-speed variant sees the very same single slot.
    assert!(calc.calculate_newest_speed(1) > 0);

    // Forgetting everything leaves nothing to report.
    calc.reset();
    assert_eq!(calc.calculate_speed(), 0);
    assert_eq!(calc.get_max_speed(), 0);
    assert_eq!(calc.calculate_newest_speed(1), 0);
}
