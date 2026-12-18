// DHT Connection - migrated from aria2 DHTConnection.h

/// Error type for DHT connection operations.
#[derive(Debug)]
pub struct ConnectionError {
    pub message: String,
}

impl ConnectionError {
    /// Create a new connection error.
    pub fn new(message: impl Into<String>) -> Self {
        ConnectionError {
            message: message.into(),
        }
    }
}

/// Trait for DHT connections.
///
/// Mirrors the C++ `DHTConnection` interface: send a datagram to a host/port
/// and receive a datagram, reporting the sender's address.
pub trait DHTConnection {
    /// Receive a message into `data` (up to `data.len()` bytes), returning
    /// the number of bytes read and the sender's host/port.
    fn receive_message(
        &mut self,
        data: &mut [u8],
    ) -> Result<(usize, String, u16), ConnectionError>;

    /// Send `data` to the given host/port, returning the number of bytes
    /// written.
    fn send_message(&mut self, data: &[u8], host: &str, port: u16) -> Result<usize, ConnectionError>;
}
