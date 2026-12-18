// Migrated from aria2 FtpConnectionTest.cc
//
// The C++ tests use a real socket pair; the Rust port feeds raw response
// bytes into FtpConnection via feed_data() (mirroring the socket reads of
// bulkReceiveResponse) and inspects outgoing commands via take_sent_data(),
// all in memory without sockets.

use aria2_rs::auth_config::AuthConfig;
use aria2_rs::ftp_connection::{FtpConnection, FtpError};

const ONE_K: usize = 1024;

/// Mirrors the C++ setUp: uri "ftp://localhost/dir%20sp/hello%20world.img"
/// -> file "hello%20world.img" (percent-encoded; decoded when commands are
/// sent). The auth config is unused by the tests themselves.
fn create_ftp_connection() -> FtpConnection {
    let auth_config = AuthConfig::new("aria2user".to_string(), "aria2passwd".to_string());
    FtpConnection::new(1, auth_config, "hello%20world.img")
}

#[cfg(test)]
mod tests {
    use super::*;

    // CPPUNIT_TEST(testReceiveResponse);
    #[test]
    fn test_receive_response() {
        let mut ftp = create_ftp_connection();

        ftp.feed_data(b"100").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b" single line response").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b"\r\n").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 100);

        // 2 responses in the buffer
        ftp.feed_data(b"101 single1\r\n102 single2\r\n").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 101);
        assert_eq!(ftp.receive_response().unwrap(), 102);

        ftp.feed_data(b"103-multi line response\r\n").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b"103-line2\r\n").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b"103").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b" ").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 0);
        ftp.feed_data(b"last\r\n").unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 103);

        ftp.feed_data(b"104-multi\r\n104 \r\n105-multi\r\n105 \r\n")
            .unwrap();
        assert_eq!(ftp.receive_response().unwrap(), 104);
        assert_eq!(ftp.receive_response().unwrap(), 105);
    }

    // CPPUNIT_TEST(testReceiveResponse_overflow);
    #[test]
    fn test_receive_response_overflow() {
        let mut ftp = create_ftp_connection();

        let mut data = vec![0u8; ONE_K];
        data[0..4].copy_from_slice(b"213 ");
        for _ in 0..64 {
            ftp.feed_data(&data).unwrap();
            assert_eq!(ftp.receive_response().unwrap(), 0);
        }
        // The 65th block would push the buffer past MAX_RECV_BUFFER (64 KiB).
        match ftp.feed_data(&data) {
            Err(FtpError::Retry(_)) => {} // success
            other => panic!("DlRetryEx must be thrown, got {:?}", other),
        }
    }

    // CPPUNIT_TEST(testSendMdtm);
    #[test]
    fn test_send_mdtm() {
        let mut ftp = create_ftp_connection();
        ftp.send_mdtm();
        let sent = ftp.take_sent_data();
        assert_eq!(String::from_utf8_lossy(&sent), "MDTM hello world.img\r\n");
    }

    // CPPUNIT_TEST(testReceiveMdtmResponse);
    #[test]
    fn test_receive_mdtm_response() {
        let mut ftp = create_ftp_connection();

        {
            // The response arrives in two chunks.
            ftp.feed_data(b"213 20080908124312").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 0);
            assert_eq!(ts, None);

            ftp.feed_data(b"\r\n").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 213);
            // 2008-09-08 12:43:12 UTC
            assert_eq!(ts, Some(1220877792));
        }

        {
            // see milli second part is ignored
            ftp.feed_data(b"213 20080908124312.014\r\n").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 213);
            assert_eq!(ts, Some(1220877792));
        }

        {
            // hhmmss part is missing
            ftp.feed_data(b"213 20080908\r\n").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 213);
            assert_eq!(ts, None);
        }

        {
            // invalid month: 19
            ftp.feed_data(b"213 20081908124312\r\n").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 213);
            // timegm normalizes: Wed Jul 8 12:43:12 2009
            assert_eq!(ts, Some(1247056992));
        }

        {
            ftp.feed_data(b"550 File Not Found\r\n").unwrap();
            let (status, ts) = ftp.receive_mdtm_response().unwrap();
            assert_eq!(status, 550);
            assert_eq!(ts, None);
        }
    }

    // CPPUNIT_TEST(testSendPwd);
    #[test]
    fn test_send_pwd() {
        let mut ftp = create_ftp_connection();
        ftp.send_pwd();
        let sent = ftp.take_sent_data();
        assert_eq!(sent.len(), 5);
        assert_eq!(String::from_utf8_lossy(&sent), "PWD\r\n");
    }

    // CPPUNIT_TEST(testReceivePwdResponse);
    #[test]
    fn test_receive_pwd_response() {
        let mut ftp = create_ftp_connection();

        ftp.feed_data(b"257 ").unwrap();
        let (status, pwd) = ftp.receive_pwd_response().unwrap();
        assert_eq!(status, 0);
        assert!(pwd.is_empty());

        ftp.feed_data(b"\"/dir/to\" is your directory.\r\n")
            .unwrap();
        let (status, pwd) = ftp.receive_pwd_response().unwrap();
        assert_eq!(status, 257);
        assert_eq!(pwd, "/dir/to");
    }

    // CPPUNIT_TEST(testReceivePwdResponse_unquotedResponse);
    #[test]
    fn test_receive_pwd_response_unquoted_response() {
        let mut ftp = create_ftp_connection();
        ftp.feed_data(b"257 /dir/to\r\n").unwrap();
        match ftp.receive_pwd_response() {
            Err(FtpError::Abort(_)) => {} // success (C++ throws DlAbortEx)
            other => panic!("DlAbortEx must be thrown, got {:?}", other),
        }
    }

    // CPPUNIT_TEST(testReceivePwdResponse_badStatus);
    #[test]
    fn test_receive_pwd_response_bad_status() {
        let mut ftp = create_ftp_connection();
        ftp.feed_data(b"500 failed\r\n").unwrap();
        let (status, pwd) = ftp.receive_pwd_response().unwrap();
        assert_eq!(status, 500);
        assert!(pwd.is_empty());
    }

    // CPPUNIT_TEST(testSendCwd);
    #[test]
    fn test_send_cwd() {
        let mut ftp = create_ftp_connection();
        ftp.send_cwd("%2Fdir%20sp");
        let sent = ftp.take_sent_data();
        assert_eq!(String::from_utf8_lossy(&sent), "CWD /dir sp\r\n");
    }

    // CPPUNIT_TEST(testSendSize);
    #[test]
    fn test_send_size() {
        let mut ftp = create_ftp_connection();
        ftp.send_size();
        let sent = ftp.take_sent_data();
        assert_eq!(String::from_utf8_lossy(&sent), "SIZE hello world.img\r\n");
    }

    // CPPUNIT_TEST(testReceiveSizeResponse);
    #[test]
    fn test_receive_size_response() {
        let mut ftp = create_ftp_connection();
        ftp.feed_data(b"213 4294967296\r\n").unwrap();
        let mut size: i64 = 0;
        let status = ftp.receive_size_response(&mut size).unwrap();
        assert_eq!(status, 213);
        assert_eq!(size, 4294967296);
    }

    // CPPUNIT_TEST(testSendRetr);
    #[test]
    fn test_send_retr() {
        let mut ftp = create_ftp_connection();
        ftp.send_retr();
        let sent = ftp.take_sent_data();
        assert_eq!(String::from_utf8_lossy(&sent), "RETR hello world.img\r\n");
    }

    // CPPUNIT_TEST(testReceiveEpsvResponse);
    #[test]
    fn test_receive_epsv_response() {
        let mut ftp = create_ftp_connection();

        ftp.feed_data(b"229 Success (|||12000|)\r\n").unwrap();
        let (status, port) = ftp.receive_epsv_response().unwrap();
        assert_eq!(status, 229);
        assert_eq!(port, 12000);

        // Malformed variants must leave the port at 0.
        let malformed: [&[u8]; 5] = [
            b"229 Success |||12000|)\r\n",
            b"229 Success (|||12000|\r\n",
            b"229 Success ()|||12000|\r\n",
            b"229 Success )(|||12000|)\r\n",
            b"229 Success )(||12000|)\r\n",
        ];
        for data in malformed {
            ftp.feed_data(data).unwrap();
            let (status, port) = ftp.receive_epsv_response().unwrap();
            assert_eq!(status, 229);
            assert_eq!(port, 0);
        }
    }
}