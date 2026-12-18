// Migrated from aria2 test/DHTConnectionImplTest.cc
//
// Tests DHTConnectionImpl: bind to a random UDP port, send a datagram to
// "localhost", and receive it on the second connection.

use aria2_rs::dht::connection::DHTConnection;
use aria2_rs::dht::connection_impl::DHTConnectionImpl;
use aria2_rs::dht::constants::AF_INET;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTConnectionImplTest::testWriteAndReadData.
    ///
    /// Creates two DHTConnectionImpl instances bound to random ports on
    /// AF_INET. Sends a message ("hello world.") from con1 to con2 using
    /// localhost as the hostname. Waits for the socket to become readable,
    /// then receives and verifies the message content and length match.
    #[test]
    fn test_write_and_read_data() {
        let mut con1 = DHTConnectionImpl::new(AF_INET);
        let con1port = con1.bind().expect("con1 bind failed");
        assert!(con1port > 0);

        let mut con2 = DHTConnectionImpl::new(AF_INET);
        let con2port = con2.bind().expect("con2 bind failed");
        assert!(con2port > 0);

        let message1: &[u8] = b"hello world.";
        // The hostname must be "localhost", not 127.0.0.1 (as in the C++
        // test, which failed on Mac OSX 10.5 with the literal address).
        let sent = con1
            .send_message(message1, "localhost", con2port)
            .expect("send_message failed");
        assert_eq!(sent, message1.len());

        // UDP datagrams are queued by the OS, so the blocking receive
        // simply waits for con2's datagram to arrive.
        let mut readbuffer = [0u8; 100];
        let (rlength, _remote_host, _remote_port) = con2
            .receive_message(&mut readbuffer)
            .expect("receive_message failed");

        assert_eq!(rlength, message1.len());
        assert_eq!(&readbuffer[..rlength], message1);
    }
}