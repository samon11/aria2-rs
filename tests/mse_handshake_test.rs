// Migrated from aria2 test/MSEHandshakeTest.cc

#[cfg(test)]
mod tests {
    use aria2_rs::bittorrent::helper::TorrentAttribute;
    use aria2_rs::download_context::DownloadContext;
    use aria2_rs::mse_handshake::{
        MseHandshake, CryptoType, PREF_BT_MIN_CRYPTO_LEVEL, V_ARC4, V_PLAIN,
    };
    use aria2_rs::option::Options;
    use aria2_rs::socket_core::SocketCore;

    /// Mirrors MSEHandshakeTest::setUp: a DownloadContext whose BitTorrent
    /// attributes carry an all-zero info hash.
    fn setup_dctx() -> DownloadContext {
        let mut dctx = DownloadContext::default();
        let mut attrs = TorrentAttribute::default();
        attrs.info_hash = vec![0u8; 20];
        dctx.set_torrent_attrs(attrs);
        dctx
    }

    /// Mirrors the anonymous-namespace `createSocketPair`: a listening
    /// server socket on a random port, an initiator connected to it, and the
    /// accepted receiver side. All three are blocking.
    fn create_socket_pair() -> (SocketCore, SocketCore) {
        let mut initiator_sock = SocketCore::new();

        let mut receiver_server_sock = SocketCore::new();
        receiver_server_sock.bind(0).expect("bind failed");
        receiver_server_sock
            .begin_listen()
            .expect("begin_listen failed");
        receiver_server_sock
            .set_blocking_mode(true)
            .expect("set_blocking_mode failed");

        let endpoint = receiver_server_sock
            .get_addr_info()
            .expect("get_addr_info failed");
        initiator_sock
            .establish_connection("localhost", endpoint.port)
            .expect("establish_connection failed");
        initiator_sock
            .set_blocking_mode(true)
            .expect("set_blocking_mode failed");

        let receiver_sock = receiver_server_sock
            .accept_connection()
            .expect("accept_connection failed");
        receiver_sock
            .set_blocking_mode(true)
            .expect("set_blocking_mode failed");

        (initiator_sock, receiver_sock)
    }

    /// Mirrors the anonymous-namespace `createMSEHandshake`.
    fn create_mse_handshake(socket: SocketCore, initiator: bool, option: &Options) -> MseHandshake {
        let mut h = MseHandshake::new(1, socket, option.clone());
        h.init_encryption_facility(initiator)
            .expect("init_encryption_facility failed");
        h
    }

    /// Mirrors MSEHandshakeTest::doHandshake: drives the full MSE handshake
    /// over the blocking socket pair, in the exact C++ call order.
    fn do_handshake(
        initiator: &mut MseHandshake,
        receiver: &mut MseHandshake,
        dctx: &DownloadContext,
    ) {
        // Initiator sends its public key and flushes.
        initiator.send_public_key().expect("send_public_key failed");
        while initiator.get_want_write() {
            initiator.send().expect("send failed");
        }
        // Receiver consumes it.
        while !receiver.receive_public_key().expect("receive_public_key failed") {
            receiver.read().expect("read failed");
        }
        // Receiver sends its public key and flushes.
        receiver.send_public_key().expect("send_public_key failed");
        while receiver.get_want_write() {
            receiver.send().expect("send failed");
        }
        // Initiator consumes it, derives the ciphers and sends step2.
        while !initiator.receive_public_key().expect("receive_public_key failed") {
            initiator.read().expect("read failed");
        }
        let info_hash = dctx
            .get_torrent_attrs()
            .map(|attrs| attrs.info_hash.clone())
            .unwrap_or_default();
        initiator.init_cipher(&info_hash).expect("init_cipher failed");
        initiator
            .send_initiator_step2()
            .expect("send_initiator_step2 failed");
        while initiator.get_want_write() {
            initiator.send().expect("send failed");
        }

        // Receiver locates the req1 hash marker, resolves the info hash,
        // decrypts the VC/crypto_provide/PadC length, consumes the pad and
        // the (zero-length) IA, then sends its own step2.
        while !receiver
            .find_receiver_hash_marker()
            .expect("find_receiver_hash_marker failed")
        {
            receiver.read().expect("read failed");
        }
        let contexts = vec![dctx.clone()];
        while !receiver
            .receive_receiver_hash_and_pad_c_length(&contexts)
            .expect("receive_receiver_hash_and_pad_c_length failed")
        {
            receiver.read().expect("read failed");
        }
        while !receiver.receive_pad().expect("receive_pad failed") {
            receiver.read().expect("read failed");
        }
        while !receiver
            .receive_receiver_ia_length()
            .expect("receive_receiver_ia_length failed")
        {
            receiver.read().expect("read failed");
        }
        while !receiver.receive_receiver_ia().expect("receive_receiver_ia failed") {
            receiver.read().expect("read failed");
        }
        receiver
            .send_receiver_step2()
            .expect("send_receiver_step2 failed");
        while receiver.get_want_write() {
            receiver.send().expect("send failed");
        }

        // Initiator finds the VC marker, decrypts the crypto_select/PadD
        // length and consumes the pad.
        while !initiator
            .find_initiator_vc_marker()
            .expect("find_initiator_vc_marker failed")
        {
            initiator.read().expect("read failed");
        }
        while !initiator
            .receive_initiator_crypto_select_and_pad_d_length()
            .expect("receive_initiator_crypto_select_and_pad_d_length failed")
        {
            initiator.read().expect("read failed");
        }
        while !initiator.receive_pad().expect("receive_pad failed") {
            initiator.read().expect("read failed");
        }
    }

    /// Mirrors MSEHandshakeTest::testHandshake.
    ///
    /// Tests the full MSE (Message Stream Encryption) handshake between an
    /// initiator and a receiver over a connected socket pair. The test
    /// runs two scenarios:
    ///
    /// 1. With PREF_BT_MIN_CRYPTO_LEVEL set to V_PLAIN: performs the full
    ///    handshake (send/receive public key, DH exchange, encrypt/decrypt
    ///    steps, VC marker, crypto select). Asserts both sides negotiate
    ///    CRYPTO_PLAIN_TEXT.
    ///
    /// 2. With PREF_BT_MIN_CRYPTO_LEVEL set to V_ARC4: performs the same
    ///    handshake. Asserts both sides negotiate CRYPTO_ARC4.
    #[test]
    fn test_handshake() {
        // Scenario 1: bt-min-crypto-level=plain -> both sides select plain text.
        {
            let mut op = Options::new();
            op.put(PREF_BT_MIN_CRYPTO_LEVEL, V_PLAIN);

            let dctx = setup_dctx();
            let (init_sock, recv_sock) = create_socket_pair();
            let mut initiator = create_mse_handshake(init_sock, true, &op);
            let mut receiver = create_mse_handshake(recv_sock, false, &op);

            do_handshake(&mut initiator, &mut receiver, &dctx);

            assert_eq!(
                initiator.get_negotiated_crypto_type(),
                CryptoType::PlainText
            );
            assert_eq!(
                receiver.get_negotiated_crypto_type(),
                CryptoType::PlainText
            );
        }
        // Scenario 2: bt-min-crypto-level=arc4 -> both sides select ARC4.
        {
            let mut op = Options::new();
            op.put(PREF_BT_MIN_CRYPTO_LEVEL, V_ARC4);

            let dctx = setup_dctx();
            let (init_sock, recv_sock) = create_socket_pair();
            let mut initiator = create_mse_handshake(init_sock, true, &op);
            let mut receiver = create_mse_handshake(recv_sock, false, &op);

            do_handshake(&mut initiator, &mut receiver, &dctx);

            assert_eq!(
                initiator.get_negotiated_crypto_type(),
                CryptoType::Arc4
            );
            assert_eq!(receiver.get_negotiated_crypto_type(), CryptoType::Arc4);
        }
    }
}