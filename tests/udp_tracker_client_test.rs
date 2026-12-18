// Migrated from aria2 test/UDPTrackerClientTest.cc
//
// The C++ test drives the UDPTrackerClient state machine directly with
// synthetic reply buffers. The Rust tests mirror that state-machine flow
// 1:1, and additionally exercise the full workflow and the error-reply path
// over a real localhost UDP socket pair (std::net::UdpSocket bound to
// 127.0.0.1 port 0), as the migration brief requires.

use std::cell::RefCell;
use std::net::UdpSocket;
use std::rc::Rc;
use std::time::Duration;

use aria2_rs::bittorrent::helper::{get_int_param, get_short_int_param, pack_compact, set_int_param};
use aria2_rs::timer::Timer;
use aria2_rs::udp_tracker_client::{
    create_udp_tracker_announce, create_udp_tracker_connect, get_ll_int_param, set_ll_int_param,
    SharedUdpTrackerRequest, UdpTrackerAction, UdpTrackerClient, UdpTrackerError,
    UdpTrackerEvent, UdpTrackerRequest, UdpTrackerState, UDPT_INITIAL_CONNECTION_ID,
};

/// Builds an ANNOUNCE request with the distinctive field values used by the
/// C++ test (mirrors the field assignments in the C++ `createAnnounce`
/// helper; the C++ helper returns a shared pointer, here a plain struct that
/// callers wrap in `Rc<RefCell<_>>` as needed).
fn announce_request(remote_addr: &str, remote_port: u16, transaction_id: u32) -> UdpTrackerRequest {
    let mut req = UdpTrackerRequest::new();
    req.connection_id = u64::MAX;
    req.action = UdpTrackerAction::Announce;
    req.remote_addr = remote_addr.to_string();
    req.remote_port = remote_port;
    req.transaction_id = transaction_id;
    req.infohash = "bittorrent-infohash-".to_string();
    req.peer_id = "bittorrent-peer-id--".to_string();
    req.downloaded = i64::MAX - 1;
    req.left = i64::MAX - 2;
    req.uploaded = i64::MAX - 3;
    req.event = UdpTrackerEvent::Started;
    req.ip = 0;
    req.key = 1000000007;
    req.num_want = 50;
    req.port = 6889;
    req.extensions = 0;
    req
}

/// Mirrors the C++ anonymous-namespace `createAnnounce` helper: a shared
/// ANNOUNCE request with distinctive field values.
fn create_announce(
    remote_addr: &str,
    remote_port: u16,
    transaction_id: u32,
) -> SharedUdpTrackerRequest {
    Rc::new(RefCell::new(announce_request(
        remote_addr,
        remote_port,
        transaction_id,
    )))
}

/// Mirrors the C++ `createErrorReply` helper: an ERROR reply packet.
/// Returns the packet length.
fn create_error_reply(data: &mut [u8], transaction_id: u32, error_string: &str) -> usize {
    set_int_param(data, 0, UdpTrackerAction::Error.as_i32() as u32);
    set_int_param(data, 4, transaction_id);
    data[8..8 + error_string.len()].copy_from_slice(error_string.as_bytes());
    8 + error_string.len()
}

/// Mirrors the C++ `createConnectReply` helper: a CONNECT reply packet.
/// Returns the packet length (16).
fn create_connect_reply(data: &mut [u8], connection_id: u64, transaction_id: u32) -> usize {
    set_int_param(data, 0, UdpTrackerAction::Connect.as_i32() as u32);
    set_int_param(data, 4, transaction_id);
    set_ll_int_param(data, 8, connection_id);
    16
}

/// Mirrors the C++ `createAnnounceReply` helper: an ANNOUNCE reply with
/// `num_peers` compact peers 192.168.0.1:6990, 192.168.0.2:6991, ...
/// Returns the packet length.
fn create_announce_reply(data: &mut [u8], transaction_id: u32, num_peers: usize) -> usize {
    set_int_param(data, 0, UdpTrackerAction::Announce.as_i32() as u32);
    set_int_param(data, 4, transaction_id);
    set_int_param(data, 8, 1800);
    set_int_param(data, 12, 100);
    set_int_param(data, 16, 256);
    for i in 0..num_peers {
        let addr = format!("192.168.0.{}", i + 1);
        let port = (6990 + i) as u16;
        let n = pack_compact(&mut data[20 + 6 * i..], &addr, port);
        assert_eq!(n, 6);
    }
    20 + 6 * num_peers
}

/// Binds a client/server UDP socket pair on 127.0.0.1 with ephemeral ports
/// and a short read timeout so a broken test cannot hang the suite.
fn udp_socket_pair() -> (UdpSocket, UdpSocket) {
    let server = UdpSocket::bind("127.0.0.1:0").expect("bind server socket");
    let client = UdpSocket::bind("127.0.0.1:0").expect("bind client socket");
    client
        .connect(server.local_addr().expect("server local addr"))
        .expect("connect client socket");
    let timeout = Some(Duration::from_secs(5));
    server.set_read_timeout(timeout).expect("server read timeout");
    client.set_read_timeout(timeout).expect("client read timeout");
    (client, server)
}

/// C++ testCreateUDPTrackerConnect: Tests that createUDPTrackerConnect()
/// produces a 16-byte CONNECT request packet with the correct initial
/// connection ID, action, and transaction ID fields.
#[test]
fn test_create_udp_tracker_connect() {
    let mut data = [0u8; 16];
    let mut req = UdpTrackerRequest::new();
    req.action = UdpTrackerAction::Connect;
    req.remote_addr = "192.168.0.1".to_string();
    req.remote_port = 6991;
    req.transaction_id = 1000000009;
    let addr =
        create_udp_tracker_connect(&mut data, &req).expect("16-byte buffer is large enough");
    assert_eq!(addr.addr, req.remote_addr);
    assert_eq!(addr.port, req.remote_port);
    assert_eq!(get_ll_int_param(&data, 0), UDPT_INITIAL_CONNECTION_ID);
    assert_eq!(
        get_int_param(&data, 8) as i32,
        req.action.as_i32(),
        "action at offset 8"
    );
    assert_eq!(get_int_param(&data, 12), req.transaction_id);
    // Too-small buffers are rejected instead of writing out of bounds.
    let mut small = [0u8; 15];
    assert!(create_udp_tracker_connect(&mut small, &req).is_none());
}

/// C++ testCreateUDPTrackerAnnounce: Tests that createUDPTrackerAnnounce()
/// produces a 100-byte ANNOUNCE request packet with all fields (connection
/// ID, action, transaction ID, infohash, peer ID, downloaded, left,
/// uploaded, event, IP, key, num_want, port, extensions) correctly packed.
#[test]
fn test_create_udp_tracker_announce() {
    let mut data = [0u8; 100];
    let req = announce_request("192.168.0.1", 6991, 1000000009);
    let addr =
        create_udp_tracker_announce(&mut data, &req).expect("100-byte buffer is large enough");
    assert_eq!(addr.addr, req.remote_addr);
    assert_eq!(addr.port, req.remote_port);
    assert_eq!(get_ll_int_param(&data, 0), req.connection_id);
    assert_eq!(
        get_int_param(&data, 8) as i32,
        req.action.as_i32(),
        "action at offset 8"
    );
    assert_eq!(get_int_param(&data, 12), req.transaction_id);
    assert_eq!(&data[16..36], req.infohash.as_bytes());
    assert_eq!(&data[36..56], req.peer_id.as_bytes());
    assert_eq!(get_ll_int_param(&data, 56), req.downloaded as u64);
    assert_eq!(get_ll_int_param(&data, 64), req.left as u64);
    assert_eq!(get_ll_int_param(&data, 72), req.uploaded as u64);
    assert_eq!(
        get_int_param(&data, 80) as i32,
        req.event.as_i32(),
        "event at offset 80"
    );
    assert_eq!(get_int_param(&data, 84), req.ip);
    assert_eq!(get_int_param(&data, 88), req.key);
    assert_eq!(
        get_int_param(&data, 92) as i32,
        req.num_want,
        "num_want at offset 92"
    );
    assert_eq!(get_short_int_param(&data, 96), req.port);
    assert_eq!(get_short_int_param(&data, 98), req.extensions);
    // Too-small buffers are rejected instead of writing out of bounds.
    let mut small = [0u8; 99];
    assert!(create_udp_tracker_announce(&mut small, &req).is_none());
}

/// C++ testConnectFollowedByAnnounce: Tests the full UDP tracker workflow:
/// adding announce requests, creating a CONNECT request first, receiving
/// the connect reply, then creating and sending ANNOUNCE requests, and
/// processing announce replies with peer lists. Also tests that stale
/// connection IDs are detected after timeout.
#[test]
fn test_connect_followed_by_announce() {
    // ------------------------------------------------------------------
    // Part 1: state-machine flow, mirroring the C++ test 1:1.
    // ------------------------------------------------------------------
    let mut tr = UdpTrackerClient::new();
    let now = Timer::from_secs(0);
    let mut data = [0u8; 100];

    let req1 = create_announce("192.168.0.1", 6991, 0);
    let req2 = create_announce("192.168.0.1", 6991, 0);
    req2.borrow_mut().infohash = "bittorrent-infohash2".to_string();

    tr.add_request(req1.clone());
    tr.add_request(req2.clone());
    assert_eq!(tr.get_pending_requests().len(), 2);
    let created = tr.create_request(&now).expect("CONNECT packet");
    // CONNECT request was inserted
    assert_eq!(tr.get_pending_requests().len(), 3);
    assert_eq!(created.data.len(), 16);
    assert_eq!(created.remote_addr, req1.borrow().remote_addr);
    assert_eq!(created.remote_port, req1.borrow().remote_port);
    assert_eq!(get_ll_int_param(&created.data, 0), UDPT_INITIAL_CONNECTION_ID);
    let transaction_id = get_int_param(&created.data, 12);
    let created2 = tr.create_request(&now).expect("duplicate CONNECT");
    // Duplicate CONNECT request was not inserted
    assert_eq!(tr.get_pending_requests().len(), 3);
    assert_eq!(created2.data.len(), 16);

    tr.request_sent(&now);
    // CONNECT request was moved to inflight
    assert_eq!(tr.get_pending_requests().len(), 2);
    // Now all pending requests were moved to connect
    assert!(tr.create_request(&now).is_none());
    assert!(tr.get_pending_requests().is_empty());

    let connection_id: u64 = 12345;
    let rv = create_connect_reply(&mut data, connection_id, transaction_id);
    let recv_req = tr
        .receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
        .expect("valid CONNECT reply");
    assert_eq!(recv_req.borrow().action, UdpTrackerAction::Connect);
    // Now 2 requests get back to pending
    assert_eq!(tr.get_pending_requests().len(), 2);

    let created = tr.create_request(&now).expect("announce for req1");
    // Creates announce for req1
    assert_eq!(created.data.len(), 100);
    assert_eq!(tr.get_pending_requests().len(), 2);
    assert_eq!(get_ll_int_param(&created.data, 0), connection_id);
    assert_eq!(
        get_int_param(&created.data, 8) as i32,
        UdpTrackerAction::Announce.as_i32()
    );
    assert_eq!(&created.data[16..36], req1.borrow().infohash.as_bytes());

    let created = tr.create_request(&now).expect("duplicate announce data");
    // Don't duplicate same request data
    assert_eq!(created.data.len(), 100);
    assert_eq!(tr.get_pending_requests().len(), 2);
    let transaction_id1 = get_int_param(&created.data, 12);

    tr.request_sent(&now);
    assert_eq!(tr.get_pending_requests().len(), 1);

    let created = tr.create_request(&now).expect("announce for req2");
    let transaction_id2 = get_int_param(&created.data, 12);
    // Creates announce for req2
    assert_eq!(created.data.len(), 100);
    assert_eq!(tr.get_pending_requests().len(), 1);
    assert_eq!(get_ll_int_param(&created.data, 0), connection_id);
    assert_eq!(
        get_int_param(&created.data, 8) as i32,
        UdpTrackerAction::Announce.as_i32()
    );
    assert_eq!(&created.data[16..36], req2.borrow().infohash.as_bytes());

    tr.request_sent(&now);
    // Now all requests are inflight
    assert_eq!(tr.get_pending_requests().len(), 0);

    // Reply for req2
    let rv = create_announce_reply(&mut data, transaction_id2, 0);
    let recv_req = tr
        .receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
        .expect("valid ANNOUNCE reply");
    assert_eq!(recv_req.borrow().action, UdpTrackerAction::Announce);
    assert_eq!(req2.borrow().state, UdpTrackerState::Complete);
    assert_eq!(req2.borrow().error, UdpTrackerError::Success);

    // Reply for req1
    let rv = create_announce_reply(&mut data, transaction_id1, 2);
    let recv_req = tr
        .receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
        .expect("valid ANNOUNCE reply");
    assert_eq!(recv_req.borrow().action, UdpTrackerAction::Announce);
    assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
    assert_eq!(req1.borrow().error, UdpTrackerError::Success);
    let peers = req1
        .borrow()
        .reply
        .as_ref()
        .expect("req1 reply")
        .peers
        .clone();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0], ("192.168.0.1".to_string(), 6990));
    assert_eq!(peers[1], ("192.168.0.2".to_string(), 6991));

    // Since we have connection ID, next announce request can be sent
    // immediately
    let req3 = create_announce("192.168.0.1", 6991, 0);
    req3.borrow_mut().infohash = "bittorrent-infohash3".to_string();
    tr.add_request(req3.clone());
    let created = tr.create_request(&now).expect("announce for req3");
    assert_eq!(created.data.len(), 100);
    assert_eq!(&created.data[16..36], req3.borrow().infohash.as_bytes());

    tr.request_sent(&now);

    let req4 = create_announce("192.168.0.1", 6991, 0);
    req4.borrow_mut().infohash = "bittorrent-infohash4".to_string();
    tr.add_request(req4.clone());
    let mut future = now;
    future.advance(Duration::from_secs(3600)); // 1 hour
    let created = tr
        .create_request(&future)
        .expect("stale connection ID -> new CONNECT");
    // connection ID is stale because of the timeout
    assert_eq!(created.data.len(), 16);
    assert_eq!(get_ll_int_param(&created.data, 0), UDPT_INITIAL_CONNECTION_ID);

    // ------------------------------------------------------------------
    // Part 2: the same CONNECT/ANNOUNCE workflow over a real localhost
    // UDP socket pair.
    // ------------------------------------------------------------------
    let (client_sock, server_sock) = udp_socket_pair();
    let server_addr = server_sock.local_addr().expect("server addr");

    let mut tr2 = UdpTrackerClient::new();
    let req = create_announce("127.0.0.1", server_addr.port(), 0);
    tr2.add_request(req.clone());
    let created = tr2.create_request(&now).expect("CONNECT packet");
    assert_eq!(created.data.len(), 16);
    client_sock
        .send(&created.data)
        .expect("send CONNECT to server");
    tr2.request_sent(&now);

    let mut buf = [0u8; 100];
    let n = server_sock.recv(&mut buf).expect("server recv CONNECT");
    assert_eq!(n, 16);
    // CONNECT request layout: connection_id@0 (8B), action@8, tid@12.
    assert_eq!(get_ll_int_param(&buf, 0), UDPT_INITIAL_CONNECTION_ID);
    assert_eq!(
        get_int_param(&buf, 8) as i32,
        UdpTrackerAction::Connect.as_i32()
    );
    let tid = get_int_param(&buf, 12);

    // Server answers with a CONNECT reply carrying a fresh connection ID.
    let fresh_connection_id: u64 = 0xdeadbeef_cafe;
    let mut reply = [0u8; 16];
    let rlen = create_connect_reply(&mut reply, fresh_connection_id, tid);
    server_sock
        .send_to(&reply[..rlen], client_sock.local_addr().unwrap())
        .expect("server send CONNECT reply");
    let mut rbuf = [0u8; 16];
    let n = client_sock.recv(&mut rbuf).expect("client recv CONNECT reply");
    assert_eq!(n, 16);
    let recv_req = tr2
        .receive_reply(&rbuf[..n], "127.0.0.1", server_addr.port(), &now)
        .expect("valid CONNECT reply over socket");
    assert_eq!(recv_req.borrow().action, UdpTrackerAction::Connect);

    // Now the ANNOUNCE goes out over the socket with the fresh ID.
    let created = tr2.create_request(&now).expect("ANNOUNCE packet");
    assert_eq!(created.data.len(), 100);
    assert_eq!(get_ll_int_param(&created.data, 0), fresh_connection_id);
    assert_eq!(
        get_int_param(&created.data, 8) as i32,
        UdpTrackerAction::Announce.as_i32()
    );
    client_sock
        .send(&created.data)
        .expect("send ANNOUNCE to server");
    tr2.request_sent(&now);
    let n = server_sock.recv(&mut buf).expect("server recv ANNOUNCE");
    assert_eq!(n, 100);
    let tid2 = get_int_param(&buf, 12);

    // Server answers with an ANNOUNCE reply containing 2 peers.
    let mut areply = [0u8; 64];
    let alen = create_announce_reply(&mut areply, tid2, 2);
    server_sock
        .send_to(&areply[..alen], client_sock.local_addr().unwrap())
        .expect("server send ANNOUNCE reply");
    let mut arbuf = [0u8; 64];
    let n = client_sock
        .recv(&mut arbuf)
        .expect("client recv ANNOUNCE reply");
    let recv_req = tr2
        .receive_reply(&arbuf[..n], "127.0.0.1", server_addr.port(), &now)
        .expect("valid ANNOUNCE reply over socket");
    assert_eq!(recv_req.borrow().action, UdpTrackerAction::Announce);
    assert_eq!(req.borrow().state, UdpTrackerState::Complete);
    assert_eq!(req.borrow().error, UdpTrackerError::Success);
    let peers = req
        .borrow()
        .reply
        .as_ref()
        .expect("announce reply")
        .peers
        .clone();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0], ("192.168.0.1".to_string(), 6990));
    assert_eq!(peers[1], ("192.168.0.2".to_string(), 6991));
}

/// C++ testRequestFailure: Tests error handling in UDPTrackerClient for
/// network errors, tracker errors on CONNECT, and tracker errors on ANNOUNCE.
/// Verifies that failed requests are properly reported and state is cleaned up.
#[test]
fn test_request_failure() {
    let now = Timer::from_secs(0);

    // Block 1: network error while a CONNECT is pending fails every request.
    {
        let mut tr = UdpTrackerClient::new();
        let req1 = create_announce("192.168.0.1", 6991, 0);
        let req2 = create_announce("192.168.0.1", 6991, 0);

        tr.add_request(req1.clone());
        tr.add_request(req2.clone());
        let created = tr.create_request(&now).expect("CONNECT packet");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        tr.request_fail(UdpTrackerError::Network);
        assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req1.borrow().error, UdpTrackerError::Network);
        assert_eq!(req2.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req2.borrow().error, UdpTrackerError::Network);
        assert!(tr.get_connect_requests().is_empty());
        assert!(tr.get_pending_requests().is_empty());
        assert!(tr.get_inflight_requests().is_empty());
    }
    // Block 2: tracker ERROR reply to a CONNECT fails the CONNECT and every
    // request waiting for that connection ID. Exercised over a real UDP
    // socket pair.
    {
        let (client_sock, server_sock) = udp_socket_pair();
        let server_addr = server_sock.local_addr().unwrap();
        let mut tr = UdpTrackerClient::new();
        let req1 = create_announce("127.0.0.1", server_addr.port(), 0);
        let req2 = create_announce("127.0.0.1", server_addr.port(), 0);

        tr.add_request(req1.clone());
        tr.add_request(req2.clone());
        let created = tr.create_request(&now).expect("CONNECT packet");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        client_sock.send(&created.data).unwrap();
        let mut buf = [0u8; 100];
        let n = server_sock.recv(&mut buf).unwrap();
        assert_eq!(n, 16);
        let transaction_id = get_int_param(&buf, 12);
        tr.request_sent(&now);

        let mut data = [0u8; 100];
        let rv = create_error_reply(&mut data, transaction_id, "error");
        server_sock
            .send_to(&data[..rv], client_sock.local_addr().unwrap())
            .unwrap();
        let mut rbuf = [0u8; 100];
        let n = client_sock.recv(&mut rbuf).unwrap();
        let recv_req = tr
            .receive_reply(&rbuf[..n], "127.0.0.1", server_addr.port(), &now)
            .expect("valid ERROR reply over socket");
        assert_eq!(recv_req.borrow().action, UdpTrackerAction::Connect);
        assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req1.borrow().error, UdpTrackerError::Tracker);
        assert_eq!(req2.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req2.borrow().error, UdpTrackerError::Tracker);
        assert!(tr.get_connect_requests().is_empty());
        assert!(tr.get_pending_requests().is_empty());
        assert!(tr.get_inflight_requests().is_empty());
    }
    // Block 3: tracker ERROR reply to an ANNOUNCE fails just that request.
    {
        let mut tr = UdpTrackerClient::new();
        let req1 = create_announce("192.168.0.1", 6991, 0);

        tr.add_request(req1.clone());
        let created = tr.create_request(&now).expect("CONNECT packet");
        assert_eq!(created.data.len(), 16);
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        let mut transaction_id = get_int_param(&created.data, 12);
        tr.request_sent(&now);

        let mut data = [0u8; 100];
        let connection_id: u64 = 12345;
        let rv = create_connect_reply(&mut data, connection_id, transaction_id);
        tr.receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
            .expect("valid CONNECT reply");

        let created = tr.create_request(&now).expect("ANNOUNCE packet");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Announce.as_i32()
        );
        transaction_id = get_int_param(&created.data, 12);
        tr.request_sent(&now);

        let rv = create_error_reply(&mut data, transaction_id, "announce error");
        tr.receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
            .expect("valid ERROR reply");
        assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req1.borrow().error, UdpTrackerError::Tracker);
        assert!(tr.get_connect_requests().is_empty());
        assert!(tr.get_pending_requests().is_empty());
        assert!(tr.get_inflight_requests().is_empty());
    }
}

/// C++ testTimeout: Tests timeout handling in UDPTrackerClient for both
/// 1st stage and 2nd stage timeouts on both CONNECT and ANNOUNCE requests.
/// Verifies that timed-out requests are marked as COMPLETE with ERR_TIMEOUT
/// status.
///
/// Note: the C++ code resends after 5s and fails after 10s (the migrated
/// doc comment's "15s/60s" labels do not match the C++ source); the test
/// advances the clock by 20s/65s as the C++ test does, so both thresholds
/// are satisfied either way.
#[test]
fn test_timeout() {
    let mut now = Timer::from_secs(0);
    let mut data = [0u8; 100];

    // Block 1: CONNECT timeout on both stages.
    {
        let mut tr = UdpTrackerClient::new();
        let req1 = create_announce("192.168.0.1", 6991, 0);
        let req2 = create_announce("192.168.0.1", 6991, 0);

        tr.add_request(req1.clone());
        tr.add_request(req2.clone());
        let created = tr.create_request(&now).expect("CONNECT packet");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        tr.request_sent(&now);
        now.advance(Duration::from_secs(20));
        // 1st stage timeout passed: the CONNECT is resent.
        tr.handle_timeout(&now);
        assert!(tr.get_connect_requests().is_empty());
        assert_eq!(tr.get_pending_requests().len(), 3);
        assert!(tr.get_inflight_requests().is_empty());

        let created = tr.create_request(&now).expect("resent CONNECT");
        // CONNECT request was inserted
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        tr.request_sent(&now);
        now.advance(Duration::from_secs(65));
        // 2nd stage timeout passed: everything fails with ERR_TIMEOUT.
        tr.handle_timeout(&now);
        assert!(tr.get_connect_requests().is_empty());
        assert!(tr.get_pending_requests().is_empty());
        assert!(tr.get_inflight_requests().is_empty());
        assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req1.borrow().error, UdpTrackerError::Timeout);
        assert_eq!(req2.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req2.borrow().error, UdpTrackerError::Timeout);
    }
    // Block 2: ANNOUNCE timeout on both stages.
    {
        let mut tr = UdpTrackerClient::new();
        let req1 = create_announce("192.168.0.1", 6991, 0);

        tr.add_request(req1.clone());
        let created = tr.create_request(&now).expect("CONNECT packet");
        assert_eq!(created.data.len(), 16);
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Connect.as_i32()
        );
        let transaction_id = get_int_param(&created.data, 12);
        tr.request_sent(&now);

        let connection_id: u64 = 12345;
        let rv = create_connect_reply(&mut data, connection_id, transaction_id);
        tr.receive_reply(&data[..rv], "192.168.0.1", 6991, &now)
            .expect("valid CONNECT reply");

        let created = tr.create_request(&now).expect("ANNOUNCE packet");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Announce.as_i32()
        );
        tr.request_sent(&now);
        now.advance(Duration::from_secs(20));
        // 1st stage timeout passed: the ANNOUNCE is resent.
        tr.handle_timeout(&now);
        assert!(tr.get_connect_requests().is_empty());
        assert_eq!(tr.get_pending_requests().len(), 1);
        assert!(tr.get_inflight_requests().is_empty());

        let created = tr.create_request(&now).expect("resent ANNOUNCE");
        assert_eq!(
            get_int_param(&created.data, 8) as i32,
            UdpTrackerAction::Announce.as_i32()
        );
        tr.request_sent(&now);
        now.advance(Duration::from_secs(65));
        // 2nd stage timeout passed: the request fails with ERR_TIMEOUT.
        tr.handle_timeout(&now);
        assert!(tr.get_connect_requests().is_empty());
        assert!(tr.get_pending_requests().is_empty());
        assert!(tr.get_inflight_requests().is_empty());
        assert_eq!(req1.borrow().state, UdpTrackerState::Complete);
        assert_eq!(req1.borrow().error, UdpTrackerError::Timeout);
    }
}