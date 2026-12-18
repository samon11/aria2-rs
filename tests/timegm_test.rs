// Migrated from aria2 TimegmTest.cc

use aria2_rs::timegm::{timegm, Tm};

/// Helper to create a Tm with the given year, month (1-based), day, h, m, s.
/// Matches the C++ setTime helper.
fn set_time(yr: i32, mon: i32, day: i32, h: i32, m: i32, s: i32) -> Tm {
    Tm {
        tm_year: yr - 1900,
        tm_mon: mon - 1,
        tm_mday: day,
        tm_hour: h,
        tm_min: m,
        tm_sec: s,
        ..Default::default()
    }
}

#[test]
fn test_timegm() {
    // Unix epoch
    let tm = set_time(1970, 1, 1, 0, 0, 0);
    assert_eq!(timegm(&tm), 0);

    // 2000-01-02 01:02:03 UTC
    let tm = set_time(2000, 1, 2, 1, 2, 3);
    assert_eq!(timegm(&tm), 946774923);

    // 2000-02-02 01:02:03 UTC
    let tm = set_time(2000, 2, 2, 1, 2, 3);
    assert_eq!(timegm(&tm), 949453323);

    // 2015-10-21 10:19:30 UTC
    let tm = set_time(2015, 10, 21, 10, 19, 30);
    assert_eq!(timegm(&tm), 1445422770);

    // Month 13 is out of range -> error
    let tm = set_time(1970, 13, 1, 0, 0, 0);
    assert_eq!(timegm(&tm), -1);

    // 2039-01-01 00:00:00 UTC
    // On 64-bit time_t this should succeed (2177452800);
    // on 32-bit it would overflow. We test the 64-bit case.
    let tm = set_time(2039, 1, 1, 0, 0, 0);
    assert_eq!(timegm(&tm), 2177452800);
}