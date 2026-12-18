// Migrated from aria2 test/ServerStatManTest.cc

use std::rc::Rc;
use std::time::Duration;

use aria2_rs::bittorrent::server_stat::{ServerStat, ServerStatStatus};
use aria2_rs::bittorrent::server_stat_man::ServerStatMan;
use aria2_rs::time::Time;

/// Returns a path in the system temp directory for the given test name.
fn out_path(name: &str) -> String {
    std::env::temp_dir()
        .join(format!("aria2_ServerStatManTest_{}", name))
        .to_string_lossy()
        .into_owned()
}

/// C++ testAddAndFind: Tests that ServerStatMan can add ServerStat entries
/// (rejecting duplicates by host+protocol key) and find them by host/protocol.
#[test]
fn test_add_and_find() {
    let localhost_http = Rc::new(ServerStat::new("localhost", "http"));
    let localhost_ftp = Rc::new(ServerStat::new("localhost", "ftp"));
    let mirror = Rc::new(ServerStat::new("mirror", "http"));

    let mut ssm = ServerStatMan::new();
    assert!(ssm.add(localhost_http.clone()));
    assert!(!ssm.add(localhost_http.clone()));
    assert!(ssm.add(localhost_ftp.clone()));
    assert!(ssm.add(mirror.clone()));

    {
        let r = ssm.find("localhost", "http").expect("localhost/http not found");
        assert_eq!(r.get_hostname(), "localhost");
        assert_eq!(r.get_protocol(), "http");
    }
    {
        let r = ssm.find("mirror", "ftp");
        assert!(r.is_none());
    }
}

/// C++ testSave: Tests that ServerStatMan::save() writes all server stats
/// to a file in the expected format (host, protocol, dl_speed, etc.).
#[test]
fn test_save() {
    let mut localhost_http = ServerStat::new("localhost", "http");
    localhost_http.set_download_speed(25000);
    localhost_http.set_single_connection_avg_speed(100);
    localhost_http.set_multi_connection_avg_speed(101);
    localhost_http.set_counter(5);
    localhost_http.set_last_updated(Time::from_epoch(1210000000));
    let localhost_http = Rc::new(localhost_http);

    let mut localhost_ftp = ServerStat::new("localhost", "ftp");
    localhost_ftp.set_download_speed(30000);
    localhost_ftp.set_last_updated(Time::from_epoch(1210000001));
    let localhost_ftp = Rc::new(localhost_ftp);

    let mut mirror = ServerStat::new("mirror", "http");
    mirror.set_download_speed(0);
    mirror.set_status(ServerStatStatus::A2Error);
    mirror.set_last_updated(Time::from_epoch(1210000002));
    let mirror = Rc::new(mirror);

    let mut ssm = ServerStatMan::new();
    assert!(ssm.add(localhost_http));
    assert!(ssm.add(localhost_ftp));
    assert!(ssm.add(mirror));

    let filename = out_path("testSave");
    assert!(ssm.save(&filename));

    let expected = concat!(
        "host=localhost, protocol=ftp, dl_speed=30000, sc_avg_speed=0, mc_avg_speed=0, last_updated=1210000001, counter=0, status=OK\n",
        "host=localhost, protocol=http, dl_speed=25000, sc_avg_speed=100, mc_avg_speed=101, last_updated=1210000000, counter=5, status=OK\n",
        "host=mirror, protocol=http, dl_speed=0, sc_avg_speed=0, mc_avg_speed=0, last_updated=1210000002, counter=0, status=ERROR\n",
    );
    let content = std::fs::read_to_string(&filename).expect("failed to read saved file");
    assert_eq!(content, expected);

    let _ = std::fs::remove_file(&filename);
}

/// C++ testLoad: Tests that ServerStatMan::load() reads server stats from
/// a file and populates the internal state correctly.
#[test]
fn test_load() {
    let filename = out_path("testLoad");
    let input = concat!(
        "host=localhost, protocol=ftp, dl_speed=30000, last_updated=1210000001, status=OK\n",
        "host=localhost, protocol=http, dl_speed=25000, sc_avg_speed=101, mc_avg_speed=102, last_updated=1210000000, counter=6, status=OK\n",
        "host=mirror, protocol=http, dl_speed=0, last_updated=1210000002, status=ERROR\n",
    );
    std::fs::write(&filename, input).expect("failed to write input file");

    let mut ssm = ServerStatMan::new();
    assert!(ssm.load(&filename));

    let localhost_http = ssm.find("localhost", "http").expect("localhost/http not found");
    assert_eq!(localhost_http.get_hostname(), "localhost");
    assert_eq!(localhost_http.get_protocol(), "http");
    assert_eq!(localhost_http.get_download_speed(), 25000);
    assert_eq!(localhost_http.get_single_connection_avg_speed(), 101);
    assert_eq!(localhost_http.get_multi_connection_avg_speed(), 102);
    assert_eq!(localhost_http.get_counter(), 6);
    assert_eq!(
        localhost_http.get_last_updated().get_time_from_epoch(),
        1210000000
    );
    assert_eq!(localhost_http.get_status(), ServerStatStatus::Ok);

    let mirror = ssm.find("mirror", "http").expect("mirror/http not found");
    assert_eq!(mirror.get_status(), ServerStatStatus::A2Error);

    let _ = std::fs::remove_file(&filename);
}

/// C++ testRemoveStaleServerStat: Tests that ServerStatMan::removeStaleServerStat()
/// removes entries older than the specified threshold while keeping recent ones.
#[test]
fn test_remove_stale_server_stat() {
    let now = Time::now();

    let mut localhost_http = ServerStat::new("localhost", "http");
    localhost_http.set_download_speed(25000);
    localhost_http.set_last_updated(now);
    let localhost_http = Rc::new(localhost_http);

    let mut localhost_ftp = ServerStat::new("localhost", "ftp");
    localhost_ftp.set_download_speed(30000);
    localhost_ftp.set_last_updated(Time::from_epoch(1210000001));
    let localhost_ftp = Rc::new(localhost_ftp);

    let mut mirror = ServerStat::new("mirror", "http");
    mirror.set_download_speed(0);
    mirror.set_status(ServerStatStatus::A2Error);
    mirror.set_last_updated(Time::from_epoch(1210000002));
    let mirror = Rc::new(mirror);

    let mut ssm = ServerStatMan::new();
    assert!(ssm.add(localhost_http));
    assert!(ssm.add(localhost_ftp));
    assert!(ssm.add(mirror));

    // 24 hours in seconds (C++ 24_h).
    ssm.remove_stale_server_stat(Duration::from_secs(24 * 3600));

    assert!(ssm.find("localhost", "http").is_some());
    assert!(ssm.find("localhost", "ftp").is_none());
    assert!(ssm.find("mirror", "http").is_none());
}