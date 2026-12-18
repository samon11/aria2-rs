// Migrated from aria2 test/DefaultBtAnnounceTest.cc
//
// C++ setup for every test:
//   - DownloadContext with pieceLength 256k, totalLength 4m, and a
//     TorrentAttribute with infoHash {01 23 45 67 89 ab cd ef ...}.
//   - NetStat download/upload updated to pieceLength*5 / pieceLength*6.
//   - Static peer id set to "-aria2-ultrafastdltl".
//   - MockPieceStorage with totalLength 4m and completedLength pieceLength*10.
//   - MockPeerStorage, BtRuntime, and a FixedNumberRandomizer.

use aria2_rs::bittorrent::default_bt_announce::{
    DefaultBtAnnounce, FixedNumberRandomizer, Randomizer, UDPT_ACT_ANNOUNCE, UDPT_EVT_COMPLETED,
    UDPT_EVT_STARTED, UDPT_EVT_STOPPED,
};

const PIECE_LENGTH: i64 = 256 * 1024; // 256k
const TOTAL_LENGTH: i64 = 4 * 1024 * 1024; // 4m
const INFO_HASH: [u8; 20] = [
    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
    0x01, 0x23, 0x45, 0x67,
];
const PEER_ID: &str = "-aria2-ultrafastdltl";

/// Creates a DefaultBtAnnounce instance with the standard test setup.
fn create_test_announce(announce_list: Vec<Vec<String>>) -> DefaultBtAnnounce {
    let mut bt_announce = DefaultBtAnnounce::new(
        announce_list,
        INFO_HASH.to_vec(),
        PEER_ID.to_string(),
        PIECE_LENGTH * 6, // session_upload_length
        PIECE_LENGTH * 5, // session_download_length
        String::new(),    // bt_external_ip
        false,            // bt_force_encryption
        false,            // bt_require_crypto
    );

    bt_announce.set_piece_storage_params(TOTAL_LENGTH, PIECE_LENGTH * 10);
    bt_announce.set_tcp_port(6989);
    bt_announce.set_randomizer(Box::new(FixedNumberRandomizer::new(0)));

    bt_announce
}

#[test]
fn test_get_announce_url() {
    // C++ setup: announce list contains a single tier ["http://localhost/announce"].
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    // Expects getAnnounceUrl() to produce the full query string
    let url = bt_announce.get_announce_url();
    let expected = "http://localhost/announce?info_hash=%01%23Eg%89%AB%CD%EF%01%23Eg%89%AB%CD%EF%01%23Eg&peer_id=-aria2-ultrafastdltl&uploaded=1572864&downloaded=1310720&left=1572864&compact=1&key=fastdltl&numwant=50&no_peer_id=1&port=6989&event=started&supportcrypto=1";
    assert_eq!(url, expected);

    // Also checks createUDPTrackerRequest("localhost", 80, 6989) fields
    let req = bt_announce
        .create_udp_tracker_request("localhost", 80, 6989)
        .expect("Failed to create UDP tracker request");

    assert_eq!(req.remote_addr, "localhost");
    assert_eq!(req.remote_port, 80);
    assert_eq!(req.action, UDPT_ACT_ANNOUNCE);
    assert_eq!(req.infohash, INFO_HASH.to_vec());
    assert_eq!(
        String::from_utf8_lossy(&req.peer_id),
        "-aria2-ultrafastdltl"
    );
    assert_eq!(req.downloaded, 1310720);
    assert_eq!(req.left, 1572864);
    assert_eq!(req.uploaded, 1572864);
    assert_eq!(req.event, UDPT_EVT_STARTED);
    assert_eq!(req.ip, 0);
    assert_eq!(req.num_want, 50);
    assert_eq!(req.port, 6989);
    assert_eq!(req.extensions, 0);

    // After announceSuccess(): event is empty; UDP request event is UDPT_EVT_NONE.
    bt_announce.announce_success();
    let url = bt_announce.get_announce_url();
    assert!(!url.contains("event="));

    let req = bt_announce
        .create_udp_tracker_request("localhost", 80, 6989)
        .expect("Failed to create UDP tracker request");
    assert_eq!(req.event, 0); // UDPT_EVT_NONE

    // After setting all download finished + announceSuccess(): event=completed;
    //   UDP request event is UDPT_EVT_COMPLETED.
    bt_announce.announce_success();
    bt_announce.set_all_download_finished(true);

    let url = bt_announce.get_announce_url();
    assert!(url.contains("event=completed"));

    let req = bt_announce
        .create_udp_tracker_request("localhost", 80, 6989)
        .expect("Failed to create UDP tracker request");
    assert_eq!(req.event, UDPT_EVT_COMPLETED);

    // After btRuntime setHalt(true): numwant=0&event=stopped;
    //   UDP request event is UDPT_EVT_STOPPED.
    bt_announce.announce_success();
    bt_announce.set_halt(true);

    let url = bt_announce.get_announce_url();
    assert!(url.contains("numwant=0"));
    assert!(url.contains("event=stopped"));

    let req = bt_announce
        .create_udp_tracker_request("localhost", 80, 6989)
        .expect("Failed to create UDP tracker request");
    assert_eq!(req.event, UDPT_EVT_STOPPED);
}

#[test]
fn test_get_announce_url_with_query() {
    // C++ setup: announce list contains a single tier
    // ["http://localhost/announce?k=v"].
    let announce_list = vec![vec!["http://localhost/announce?k=v".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    // Expects getAnnounceUrl() to keep the existing query and append tracker
    // parameters with "&"
    let url = bt_announce.get_announce_url();
    let expected = "http://localhost/announce?k=v&info_hash=%01%23Eg%89%AB%CD%EF%01%23Eg%89%AB%CD%EF%01%23Eg&peer_id=-aria2-ultrafastdltl&uploaded=1572864&downloaded=1310720&left=1572864&compact=1&key=fastdltl&numwant=50&no_peer_id=1&port=6989&event=started&supportcrypto=1";
    assert_eq!(url, expected);
}

#[test]
fn test_get_announce_url_external_ip() {
    // C++ setup: announce list contains a single tier
    // ["http://localhost/announce"]; option PREF_BT_EXTERNAL_IP = "192.168.1.1".
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = DefaultBtAnnounce::new(
        announce_list,
        INFO_HASH.to_vec(),
        PEER_ID.to_string(),
        PIECE_LENGTH * 6,
        PIECE_LENGTH * 5,
        "192.168.1.1".to_string(), // bt_external_ip
        false,
        false,
    );

    bt_announce.set_piece_storage_params(TOTAL_LENGTH, PIECE_LENGTH * 10);
    bt_announce.set_tcp_port(6989);
    bt_announce.set_randomizer(Box::new(FixedNumberRandomizer::new(0)));

    // Expects getAnnounceUrl() to end with "...&event=started&supportcrypto=1&ip=192.168.1.1"
    let url = bt_announce.get_announce_url();
    assert!(url.ends_with("&event=started&supportcrypto=1&ip=192.168.1.1"));

    // Also creates a UDPTrackerRequest and expects inetNtop(AF_INET, &req->ip, ...)
    // to return 0 and the host string to equal "192.168.1.1"
    let req = bt_announce
        .create_udp_tracker_request("localhost", 80, 6989)
        .expect("Failed to create UDP tracker request");

    // Convert IP back to string for verification
    let ip_bytes = req.ip.to_be_bytes();
    let ip_str = format!("{}.{}.{}.{}", ip_bytes[0], ip_bytes[1], ip_bytes[2], ip_bytes[3]);
    assert_eq!(ip_str, "192.168.1.1");
}

#[test]
fn test_no_more_announce() {
    // C++ setup: two announce tiers ["http://localhost/announce"] and
    // ["http://backup/announce"], tcp port 6989.
    let announce_list = vec![
        vec!["http://localhost/announce".to_string()],
        vec!["http://backup/announce".to_string()],
    ];
    let mut bt_announce = create_test_announce(announce_list);

    // Initial URL for localhost with event=started
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost/announce?"));
    assert!(url.contains("event=started"));

    bt_announce.announce_success();

    // After announceSuccess(), next URL
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost/announce?"));
    assert!(!url.contains("event="));

    bt_announce.announce_failure();

    // After announceFailure(), URL for backup
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://backup/announce?"));
    assert!(url.contains("event=started"));

    bt_announce.announce_success();

    // After setting all download finished
    bt_announce.set_all_download_finished(true);

    // completed event for localhost
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost/announce?"));
    assert!(url.contains("event=completed"));

    bt_announce.announce_success();

    // completed event for backup
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://backup/announce?"));
    assert!(url.contains("event=completed"));

    bt_announce.announce_success();

    // Set halt
    bt_announce.set_halt(true);

    // stopped event for localhost
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost/announce?"));
    assert!(url.contains("numwant=0"));
    assert!(url.contains("event=stopped"));

    bt_announce.announce_success();

    // stopped event for backup
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://backup/announce?"));
    assert!(url.contains("numwant=0"));
    assert!(url.contains("event=stopped"));

    bt_announce.announce_success();

    // After the last announceSuccess(), expects noMoreAnnounce() to return true
    assert!(bt_announce.no_more_announce());
}

#[test]
fn test_is_all_announce_failed() {
    // C++ setup: two announce tiers ["http://localhost/announce"] and
    // ["http://backup/announce"].
    let announce_list = vec![
        vec!["http://localhost/announce".to_string()],
        vec!["http://backup/announce".to_string()],
    ];
    let mut bt_announce = create_test_announce(announce_list);

    // Expects initial URL for localhost with event=started
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost/announce?"));
    assert!(url.contains("event=started"));

    // After two announceFailure() calls: isAnnounceReady() is false,
    // getAnnounceUrl() returns "", and isAllAnnounceFailed() returns true
    bt_announce.announce_failure();
    bt_announce.announce_failure();

    assert!(!bt_announce.is_announce_ready());
    assert_eq!(bt_announce.get_announce_url(), "");
    assert!(bt_announce.is_all_announce_failed());

    // After resetAnnounce(): isAllAnnounceFailed() returns false
    bt_announce.reset_announce();
    assert!(!bt_announce.is_all_announce_failed());
}

#[test]
fn test_url_order_in_stopped_event() {
    // C++ setup: single tier with two URLs ["http://localhost1/announce",
    // "http://localhost2/announce"].
    let announce_list = vec![vec![
        "http://localhost1/announce".to_string(),
        "http://localhost2/announce".to_string(),
    ]];
    let mut bt_announce = create_test_announce(announce_list);

    // Expects the initial (started) URL to use localhost1
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost1/announce?"));
    assert!(url.contains("event=started"));

    // After announceSuccess() and btRuntime setHalt(true), the stopped URL
    // still uses localhost1 (stopped events keep the current tracker)
    bt_announce.announce_success();
    bt_announce.set_halt(true);

    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost1/announce?"));
    assert!(url.contains("numwant=0"));
    assert!(url.contains("event=stopped"));

    // After announceFailure(), the URL switches to localhost2 with
    // numwant=0&event=stopped
    bt_announce.announce_failure();

    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost2/announce?"));
    assert!(url.contains("numwant=0"));
    assert!(url.contains("event=stopped"));

    bt_announce.announce_success();
}

#[test]
fn test_url_order_in_completed_event() {
    // C++ setup: single tier with two URLs ["http://localhost1/announce",
    // "http://localhost2/announce"].
    let announce_list = vec![vec![
        "http://localhost1/announce".to_string(),
        "http://localhost2/announce".to_string(),
    ]];
    let mut bt_announce = create_test_announce(announce_list);

    // Expects the initial (started) URL to use localhost1
    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost1/announce?"));
    assert!(url.contains("event=started"));

    // After announceSuccess() and marking all download finished, the
    // completed URL still uses localhost1
    bt_announce.announce_success();
    bt_announce.set_all_download_finished(true);

    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost1/announce?"));
    assert!(url.contains("event=completed"));

    // After announceFailure(), the URL switches to localhost2 with
    // event=completed
    bt_announce.announce_failure();

    let url = bt_announce.get_announce_url();
    assert!(url.starts_with("http://localhost2/announce?"));
    assert!(url.contains("event=completed"));

    bt_announce.announce_success();
}

#[test]
fn test_process_announce_response_malformed() {
    // C++ setup: DefaultBtAnnounce constructed with the shared DownloadContext.
    // Calls processAnnounceResponse() with bencode "i123e".
    // Expects an Exception to be thrown (the response is a valid bencode
    // integer but not a dictionary).
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    let response = b"i123e";
    let result = bt_announce.process_announce_response(response);

    assert!(result.is_err());
    let err_msg = result.unwrap_err();
    assert!(err_msg.contains("dictionary") || err_msg.contains("not a dictionary"));
}

#[test]
fn test_process_announce_response_failure_reason() {
    // C++ setup: DefaultBtAnnounce constructed with the shared DownloadContext.
    // Calls processAnnounceResponse() with bencode
    // "d14:failure reason11:hello worlde".
    // Expects an Exception to be thrown carrying the failure reason.
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    // The C++ fixture omits the final dictionary terminator but only asserts
    // that an exception is thrown. This migration additionally asserts the
    // extracted failure reason, so use a complete bencode dictionary.
    let response = b"d14:failure reason12:hello worldee";
    let result = bt_announce.process_announce_response(response);

    assert!(result.is_err());
    let err_msg = result.unwrap_err();
    assert!(err_msg.contains("hello worlde"));
}

#[test]
fn test_process_announce_response() {
    // C++ setup: DefaultBtAnnounce with MockPeerStorage and BtRuntime.
    // Processes a bencode dictionary response containing:
    //   warning message "hello world", tracker id "foo", interval 3000,
    //   min interval 1800, complete 100, incomplete 200, and two 6-byte
    //   compact peers: "c0a800011ae1" and "100210354527354678541237324732171ae1".
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    // Build the bencode response
    // d15:warning message11:hello world10:tracker id3:foo8:intervali3000e12:min intervali1800e8:completei100e10:incompletei200e5:peers6:c0a800011ae16:peers618:100210354527354678541237324732171ae1e

    // First peer: c0a800011ae1 = 192.168.0.1:6881
    let peer1_bytes: [u8; 6] = [0xc0, 0xa8, 0x00, 0x01, 0x1a, 0xe1];

    // Second peer: 100210354527354678541237324732171ae1 = 1002:1035:4527:3546:7854:1237:3247:3217:6881
    let peer2_bytes: [u8; 18] = [
        0x10, 0x02, 0x10, 0x35, 0x45, 0x27, 0x35, 0x46, 0x78, 0x54, 0x12, 0x37, 0x32, 0x47, 0x32,
        0x17, 0x1a, 0xe1,
    ];

    // Build bencode manually
    let mut response = Vec::new();
    response.extend_from_slice(b"d");
    response.extend_from_slice(b"15:warning message");
    response.extend_from_slice(b"11:hello world");
    response.extend_from_slice(b"10:tracker id");
    response.extend_from_slice(b"3:foo");
    response.extend_from_slice(b"8:interval");
    response.extend_from_slice(b"i3000e");
    response.extend_from_slice(b"12:min interval");
    response.extend_from_slice(b"i1800e");
    response.extend_from_slice(b"8:complete");
    response.extend_from_slice(b"i100e");
    response.extend_from_slice(b"10:incomplete");
    response.extend_from_slice(b"i200e");
    response.extend_from_slice(b"5:peers");
    response.extend_from_slice(b"6:");
    response.extend_from_slice(&peer1_bytes);
    response.extend_from_slice(b"6:peers6");
    response.extend_from_slice(b"18:");
    response.extend_from_slice(&peer2_bytes);
    response.extend_from_slice(b"e");

    let result = bt_announce.process_announce_response(&response);
    assert!(result.is_ok(), "Failed to process response: {:?}", result);

    // Expects getTrackerID() == "foo", getInterval() == 3000,
    // getMinInterval() == 1800, getComplete() == 100, getIncomplete() == 200.
    assert_eq!(bt_announce.get_tracker_id(), "foo");
    assert_eq!(bt_announce.get_interval(), 3000);
    assert_eq!(bt_announce.get_min_interval(), 1800);
    assert_eq!(bt_announce.get_complete(), 100);
    assert_eq!(bt_announce.get_incomplete(), 200);

    // Expects 2 unused peers in PeerStorage with IP addresses
    // "192.168.0.1" and "1002:1035:4527:3546:7854:1237:3247:3217"
    let peers = bt_announce.get_peers();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0].get_ip(), "192.168.0.1");
    assert_eq!(peers[1].get_ip(), "1002:1035:4527:3546:7854:1237:3247:3217");
}

#[test]
fn test_process_udp_tracker_response() {
    // C++ setup: builds a UDPTrackerRequest with action UDPT_ACT_ANNOUNCE and
    // a UDPTrackerReply with interval 1800, leechers 200, seeders 100, and
    // 2 peers: ("192.168.0.1", 6890) and ("192.168.0.2", 6891).
    let announce_list = vec![vec!["http://localhost/announce".to_string()]];
    let mut bt_announce = create_test_announce(announce_list);

    // Process the UDP tracker response with the reply data
    let peers = vec![
        ("192.168.0.1".to_string(), 6890u16),
        ("192.168.0.2".to_string(), 6891u16),
    ];

    bt_announce.process_udp_tracker_response_with_reply(1800, 200, 100, peers);

    // Expects getInterval() == 1800, getMinInterval() == 1800,
    // getComplete() == 100, getIncomplete() == 200.
    assert_eq!(bt_announce.get_interval(), 1800);
    assert_eq!(bt_announce.get_min_interval(), 1800);
    assert_eq!(bt_announce.get_complete(), 100);
    assert_eq!(bt_announce.get_incomplete(), 200);

    // Expects 2 unused peers in PeerStorage with those IPs and ports 6890/6891.
    let result_peers = bt_announce.get_peers();
    assert_eq!(result_peers.len(), 2);
    assert_eq!(result_peers[0].get_ip(), "192.168.0.1");
    assert_eq!(result_peers[0].get_port(), 6890);
    assert_eq!(result_peers[1].get_ip(), "192.168.0.2");
    assert_eq!(result_peers[1].get_port(), 6891);
}