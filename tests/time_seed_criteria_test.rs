// Migrated from aria2 TimeSeedCriteriaTest.cc

use aria2_rs::time_seed_criteria::TimeSeedCriteria;
use aria2_rs::wallclock::wallclock;
use std::time::Duration;

#[test]
fn test_evaluate() {
    let mut cri = TimeSeedCriteria::new(Duration::from_secs(1));

    // Reset the wallclock and advance it past the criteria duration
    wallclock().reset();
    wallclock().advance(Duration::from_secs(2));

    // After 2 seconds, the 1-second criteria should be met
    assert!(cri.evaluate());

    // Reset and set a longer duration
    cri.reset();
    cri.set_duration(Duration::from_secs(10));

    // The 10-second criteria should NOT be met (no time has passed since reset)
    assert!(!cri.evaluate());
}