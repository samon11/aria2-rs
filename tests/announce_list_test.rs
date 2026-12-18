// Migrated from aria2-src/test/AnnounceListTest.cc
//
// C++ tests built the announce list by bencode-decoding a string
// (e.g. "ll8:tracker1el8:tracker2el8:tracker3ee"). The Rust migration
// constructs the nested tracker lists directly.

use aria2_rs::bittorrent::announce_list::{AnnounceEvent, AnnounceList, AnnounceTier};
use std::collections::VecDeque;

/// Mirrors AnnounceListTest::testSingleElementList.
///
/// List: [ [ tracker1 ], [ tracker2 ], [ tracker3 ] ]
///
/// - Initially not all tiers failed; get_announce() == "tracker1" and
///   get_event_string() == "started".
/// - announce_failure() advances to "tracker2", then "tracker3"; after
///   the third failure all_tiers_failed() is true.
/// - reset_tier() clears the failure state and returns to "tracker1"
///   with event "started"; the next failure gives "tracker2" with
///   event "started".
/// - announce_success() on tracker2 resets the list pointer back to
///   the first tier: get_announce() == "tracker1", event "started".
/// - After one more failure the next announce is "tracker2" with an
///   empty event string.
#[test]
fn test_single_element_list() {
    let announce_list = vec![
        vec!["tracker1".to_string()],
        vec!["tracker2".to_string()],
        vec!["tracker3".to_string()],
    ];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // Initially not all tiers failed
    assert!(!al.all_tiers_failed());

    // get_announce() == "tracker1" and get_event_string() == "started"
    assert_eq!(al.get_announce(), "tracker1");
    assert_eq!(al.get_event_string(), "started");

    // announce_failure() advances to "tracker2"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker2");

    // announce_failure() advances to "tracker3"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker3");

    // after the third failure all_tiers_failed() is true
    al.announce_failure();
    assert!(al.all_tiers_failed());

    // reset_tier() clears the failure state and returns to "tracker1" with event "started"
    al.reset_tier();
    assert!(!al.all_tiers_failed());
    assert_eq!(al.get_announce(), "tracker1");
    assert_eq!(al.get_event_string(), "started");

    // the next failure gives "tracker2" with event "started"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker2");
    assert_eq!(al.get_event_string(), "started");

    // announce_success() on tracker2 resets the list pointer back to
    // the first tier: get_announce() == "tracker1", event "started"
    al.announce_success();
    assert_eq!(al.get_announce(), "tracker1");
    assert_eq!(al.get_event_string(), "started");

    // After one more failure the next announce is "tracker2" with an empty event string
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker2");
    assert_eq!(al.get_event_string(), "");
}

/// Mirrors AnnounceListTest::testMultiElementList.
///
/// List: [ [ tracker1, tracker2, tracker3 ] ]
///
/// - get_announce() == "tracker1"; after failure "tracker2".
/// - announce_success() promotes tracker2 to first, so the next
///   get_announce() is "tracker2" again.
/// - Subsequent failures cycle tracker1, tracker3 until
///   all_tiers_failed() is true.
/// - reset_tier() clears failures; since there is only one tier,
///   get_announce() returns "tracker2" (the promoted-first entry).
#[test]
fn test_multi_element_list() {
    let announce_list = vec![vec![
        "tracker1".to_string(),
        "tracker2".to_string(),
        "tracker3".to_string(),
    ]];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // get_announce() == "tracker1"
    assert!(!al.all_tiers_failed());
    assert_eq!(al.get_announce(), "tracker1");

    // after failure "tracker2"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker2");

    // announce_success() promotes tracker2 to first, so the next get_announce() is "tracker2" again
    al.announce_success();
    assert_eq!(al.get_announce(), "tracker2");

    // Subsequent failures cycle tracker1, tracker3 until all_tiers_failed() is true
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker1");

    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker3");

    al.announce_failure();
    assert!(al.all_tiers_failed());

    // reset_tier() clears failures; since there is only one tier,
    // get_announce() returns "tracker2" (the promoted-first entry)
    al.reset_tier();
    assert!(!al.all_tiers_failed());
    assert_eq!(al.get_announce(), "tracker2");
}

/// Mirrors AnnounceListTest::testSingleAndMulti.
///
/// List: [ [ tracker1, tracker2 ], [ tracker3 ] ]
///
/// - get_announce() == "tracker1"; announce_success() keeps "tracker1".
/// - failure advances to "tracker2"; failure advances to "tracker3".
/// - announce_success() on the last tier resets the list pointer to
///   the first tier, so get_announce() == "tracker1".
#[test]
fn test_single_and_multi() {
    let announce_list = vec![
        vec!["tracker1".to_string(), "tracker2".to_string()],
        vec!["tracker3".to_string()],
    ];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // get_announce() == "tracker1"
    assert_eq!(al.get_announce(), "tracker1");

    // announce_success() keeps "tracker1"
    al.announce_success();
    assert_eq!(al.get_announce(), "tracker1");

    // failure advances to "tracker2"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker2");

    // failure advances to "tracker3"
    al.announce_failure();
    assert_eq!(al.get_announce(), "tracker3");

    // announce_success() on the last tier resets the list pointer to
    // the first tier, so get_announce() == "tracker1"
    al.announce_success();
    assert_eq!(al.get_announce(), "tracker1");
}

/// Mirrors AnnounceListTest::testNoGroup.
///
/// An empty announce list has count_tier() == 0.
#[test]
fn test_no_group() {
    let announce_list: Vec<Vec<String>> = vec![];
    let al = AnnounceList::from_announce_list(&announce_list);
    assert_eq!(al.count_tier(), 0);
}

/// Mirrors AnnounceListTest::testEvent.
///
/// List: [ [ tracker1 ], [ tracker2 ], [ tracker3 ] ]
///
/// - set_event(Stopped) + announce_success(): the event becomes
///   Halted and get_event_string() is "".
/// - set_event(Completed) + announce_success(): the event becomes
///   Seeding and get_event_string() is "".
/// - set_event(StartedAfterCompletion): get_event_string() is
///   "started"; after announce_success() the event is Seeding.
#[test]
fn test_event() {
    let announce_list = vec![
        vec!["tracker1".to_string()],
        vec!["tracker2".to_string()],
        vec!["tracker3".to_string()],
    ];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // set_event(Stopped) + announce_success(): the event becomes Halted and get_event_string() is ""
    al.set_event(AnnounceEvent::Stopped);
    al.announce_success();
    assert_eq!(al.get_event_string(), "");
    assert_eq!(al.get_event(), AnnounceEvent::Halted);

    // set_event(Completed) + announce_success(): the event becomes Seeding and get_event_string() is ""
    al.set_event(AnnounceEvent::Completed);
    al.announce_success();
    assert_eq!(al.get_event_string(), "");
    assert_eq!(al.get_event(), AnnounceEvent::Seeding);

    // set_event(StartedAfterCompletion): get_event_string() is "started"
    al.set_event(AnnounceEvent::StartedAfterCompletion);
    assert_eq!(al.get_event_string(), "started");

    // after announce_success() the event is Seeding
    al.announce_success();
    assert_eq!(al.get_event(), AnnounceEvent::Seeding);
}

/// Mirrors AnnounceListTest::testNextEventIfAfterStarted.
///
/// List: [ [ tracker1 ] ]
///
/// - set_event(Stopped) + announce_failure() + reset_tier(): the
///   event string is "" and the event is Halted.
/// - set_event(Completed) + announce_failure() + reset_tier(): the
///   event string is "" and the event is Seeding.
#[test]
fn test_next_event_if_after_started() {
    let announce_list = vec![vec!["tracker1".to_string()]];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // set_event(Stopped) + announce_failure() + reset_tier(): the event string is "" and the event is Halted
    al.set_event(AnnounceEvent::Stopped);
    al.announce_failure();
    al.reset_tier();
    assert_eq!(al.get_event_string(), "");
    assert_eq!(al.get_event(), AnnounceEvent::Halted);

    // set_event(Completed) + announce_failure() + reset_tier(): the event string is "" and the event is Seeding
    al.set_event(AnnounceEvent::Completed);
    al.announce_failure();
    al.reset_tier();
    assert_eq!(al.get_event_string(), "");
    assert_eq!(al.get_event(), AnnounceEvent::Seeding);
}

/// Mirrors AnnounceListTest::testCountStoppedAllowedTier.
///
/// List: [ [ tracker1 ], [ tracker2 ], [ tracker3 ] ]
///
/// count_stopped_allowed_tier() is 0 for the default (Started),
/// Started, StartedAfterCompletion and Halted events, and 1 for
/// Downloading, Stopped, Completed and Seeding events.
#[test]
fn test_count_stopped_allowed_tier() {
    let announce_list = vec![
        vec!["tracker1".to_string()],
        vec!["tracker2".to_string()],
        vec!["tracker3".to_string()],
    ];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // count_stopped_allowed_tier() is 0 for the default (Started)
    assert_eq!(al.count_stopped_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Started);
    assert_eq!(al.count_stopped_allowed_tier(), 0);

    al.set_event(AnnounceEvent::StartedAfterCompletion);
    assert_eq!(al.count_stopped_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Halted);
    assert_eq!(al.count_stopped_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Downloading);
    assert_eq!(al.count_stopped_allowed_tier(), 1);

    al.set_event(AnnounceEvent::Stopped);
    assert_eq!(al.count_stopped_allowed_tier(), 1);

    al.set_event(AnnounceEvent::Completed);
    assert_eq!(al.count_stopped_allowed_tier(), 1);

    al.set_event(AnnounceEvent::Seeding);
    assert_eq!(al.count_stopped_allowed_tier(), 1);
}

/// Mirrors AnnounceListTest::testCountCompletedAllowedTier.
///
/// List: [ [ tracker1 ], [ tracker2 ], [ tracker3 ] ]
///
/// count_completed_allowed_tier() is 0 for Started,
/// StartedAfterCompletion, Stopped, Seeding and Halted events, and
/// 1 for Downloading and Completed events.
#[test]
fn test_count_completed_allowed_tier() {
    let announce_list = vec![
        vec!["tracker1".to_string()],
        vec!["tracker2".to_string()],
        vec!["tracker3".to_string()],
    ];

    let mut al = AnnounceList::from_announce_list(&announce_list);

    // count_completed_allowed_tier() is 0 for the default (Started)
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Started);
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::StartedAfterCompletion);
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Stopped);
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Seeding);
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Halted);
    assert_eq!(al.count_completed_allowed_tier(), 0);

    al.set_event(AnnounceEvent::Downloading);
    assert_eq!(al.count_completed_allowed_tier(), 1);

    al.set_event(AnnounceEvent::Completed);
    assert_eq!(al.count_completed_allowed_tier(), 1);
}

/// Mirrors AnnounceListTest::testMoveToStoppedAllowedTier.
///
/// Tiers built directly: t1 (default Started event, "tracker1"),
/// t2 (Completed event, "tracker2"), t3 (Started event, "tracker3").
///
/// - current_tier_accepts_stopped_event() is false and the current
///   announce is "tracker1".
/// - move_to_stopped_allowed_tier() selects t2: accepts stopped is
///   true, announce is "tracker2".
/// - After announce_failure() the current tier is t3 which does not
///   accept stopped events, announce is "tracker3".
/// - A further move_to_stopped_allowed_tier() wraps around and
///   returns to "tracker2".
#[test]
fn test_move_to_stopped_allowed_tier() {
    let t1 = AnnounceTier::new(vec!["tracker1".to_string()].into());
    let mut t2 = AnnounceTier::new(vec!["tracker2".to_string()].into());
    t2.event = AnnounceEvent::Completed;
    let t3 = AnnounceTier::new(vec!["tracker3".to_string()].into());

    let tiers = vec![t1, t2, t3];
    let mut al = AnnounceList::from_tiers(tiers);

    // current_tier_accepts_stopped_event() is false and the current announce is "tracker1"
    assert!(!al.current_tier_accepts_stopped_event());
    assert_eq!(al.get_announce(), "tracker1");

    // move_to_stopped_allowed_tier() selects t2: accepts stopped is true, announce is "tracker2"
    al.move_to_stopped_allowed_tier();
    assert!(al.current_tier_accepts_stopped_event());
    assert_eq!(al.get_announce(), "tracker2");

    // After announce_failure() the current tier is t3 which does not accept stopped events, announce is "tracker3"
    al.announce_failure();
    assert!(!al.current_tier_accepts_stopped_event());
    assert_eq!(al.get_announce(), "tracker3");

    // A further move_to_stopped_allowed_tier() wraps around and returns to "tracker2"
    al.move_to_stopped_allowed_tier();
    assert_eq!(al.get_announce(), "tracker2");
}

/// Mirrors AnnounceListTest::testMoveToCompletedAllowedTier.
///
/// Same tier setup as testMoveToStoppedAllowedTier.
///
/// - current_tier_accepts_completed_event() is false and the current
///   announce is "tracker1".
/// - move_to_stopped_allowed_tier() selects t2 (Completed event):
///   accepts completed is true, announce is "tracker2".
/// - After announce_failure() the current tier is t3 which does not
///   accept completed events, announce is "tracker3".
/// - A further move_to_stopped_allowed_tier() wraps around and
///   returns to "tracker2".
#[test]
fn test_move_to_completed_allowed_tier() {
    let t1 = AnnounceTier::new(vec!["tracker1".to_string()].into());
    let mut t2 = AnnounceTier::new(vec!["tracker2".to_string()].into());
    t2.event = AnnounceEvent::Completed;
    let t3 = AnnounceTier::new(vec!["tracker3".to_string()].into());

    let tiers = vec![t1, t2, t3];
    let mut al = AnnounceList::from_tiers(tiers);

    // current_tier_accepts_completed_event() is false and the current announce is "tracker1"
    assert!(!al.current_tier_accepts_completed_event());
    assert_eq!(al.get_announce(), "tracker1");

    // move_to_stopped_allowed_tier() selects t2 (Completed event): accepts completed is true, announce is "tracker2"
    al.move_to_stopped_allowed_tier();
    assert!(al.current_tier_accepts_completed_event());
    assert_eq!(al.get_announce(), "tracker2");

    // After announce_failure() the current tier is t3 which does not accept completed events, announce is "tracker3"
    al.announce_failure();
    assert!(!al.current_tier_accepts_completed_event());
    assert_eq!(al.get_announce(), "tracker3");

    // A further move_to_stopped_allowed_tier() wraps around and returns to "tracker2"
    al.move_to_stopped_allowed_tier();
    assert_eq!(al.get_announce(), "tracker2");
}