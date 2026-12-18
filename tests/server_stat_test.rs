// Migrated from aria2 test/ServerStatTest.cc

use aria2_rs::bittorrent::server_stat::{ServerStat, ServerStatStatus};
use aria2_rs::time::Time;

/// C++ testSetStatus: Creates a ServerStat for localhost/http and verifies
/// that setStatus correctly transitions between OK, ERROR, and A2_ERROR
/// states, and that undefined status strings do not change the current state.
#[test]
fn test_set_status() {
    let mut ss = ServerStat::new("localhost", "http");
    assert_eq!(ss.get_status(), ServerStatStatus::Ok);
    ss.set_status_str("ERROR");
    assert_eq!(ss.get_status(), ServerStatStatus::A2Error);
    // See undefined status string will not change current status.
    ss.set_status_str("__BADSTATUS");
    assert_eq!(ss.get_status(), ServerStatStatus::A2Error);
    ss.set_status_str("OK");
    assert_eq!(ss.get_status(), ServerStatStatus::Ok);
    // See undefined status string will not change current status.
    ss.set_status_str("__BADSTATUS");
    assert_eq!(ss.get_status(), ServerStatStatus::Ok);
}

/// C++ testToString: Verifies that ServerStat::toString() produces the
/// expected formatted string including host, protocol, download speed,
/// average speeds, last updated time, counter, and status fields.
#[test]
fn test_to_string() {
    let mut localhost_http = ServerStat::new("localhost", "http");
    localhost_http.set_download_speed(90000);
    localhost_http.set_last_updated(Time::from_epoch(1000));
    localhost_http.set_single_connection_avg_speed(101);
    localhost_http.set_multi_connection_avg_speed(102);
    localhost_http.set_counter(5);

    assert_eq!(
        localhost_http.to_string(),
        "host=localhost, protocol=http, dl_speed=90000, sc_avg_speed=101, mc_avg_speed=102, last_updated=1000, counter=5, status=OK"
    );

    let mut localhost_ftp = ServerStat::new("localhost", "ftp");
    localhost_ftp.set_download_speed(10000);
    localhost_ftp.set_last_updated(Time::from_epoch(1210000000));
    localhost_ftp.set_status_str("ERROR");

    assert_eq!(
        localhost_ftp.to_string(),
        "host=localhost, protocol=ftp, dl_speed=10000, sc_avg_speed=0, mc_avg_speed=0, last_updated=1210000000, counter=0, status=ERROR"
    );
}