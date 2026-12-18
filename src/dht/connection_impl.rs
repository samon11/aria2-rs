// DHT Connection Implementation - migrated from aria2 DHTConnectionImpl.h/.cc

use std::net::{ToSocketAddrs, UdpSocket};

use crate::dht::connection::{ConnectionError, DHTConnection};
use crate::dht::constants::AF_INET;

/// UDP-based DHT connection.
///
/// Mirrors the C++ `DHTConnectionImpl`: a UDP socket bound to a random port
/// on the given address family, used to send and receive DHT datagrams.
pub struct DHTConnectionImpl {
    family: i32,
    socket: Option<UdpSocket>,
}

impl DHTConnectionImpl {
    /// Create a new connection for the given address family.
    pub fn new(family: i32) -> Self {
        DHTConnectionImpl {
            family,
            socket: None,
        }
    }

    /// Bind the socket to a random port and return the assigned port.
    ///
    /// Mirrors the C++ `bind`: an empty `ifaddr` binds to the wildcard
    /// address of the connection's family.
    pub fn bind(&mut self) -> Result<u16, ConnectionError> {
        let addr = if self.family == AF_INET {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        };
        let socket = UdpSocket::bind(addr)
            .map_err(|e| ConnectionError::new(format!("Failed to bind socket: {}", e)))?;
        let port = socket
            .local_addr()
            .map_err(|e| ConnectionError::new(format!("Failed to get local address: {}", e)))?
            .port();
        self.socket = Some(socket);
        Ok(port)
    }

    /// Bind the socket to an explicit address and return the assigned port.
    pub fn bind_to(&mut self, ifaddr: &str) -> Result<u16, ConnectionError> {
        let addr = if ifaddr.is_empty() {
            if self.family == AF_INET {
                "0.0.0.0:0".to_string()
            } else {
                "[::]:0".to_string()
            }
        } else if self.family == AF_INET {
            format!("{}:0", ifaddr)
        } else {
            format!("[{}]:0", ifaddr)
        };
        let socket = UdpSocket::bind(addr)
            .map_err(|e| ConnectionError::new(format!("Failed to bind socket: {}", e)))?;
        let port = socket
            .local_addr()
            .map_err(|e| ConnectionError::new(format!("Failed to get local address: {}", e)))?
            .port();
        self.socket = Some(socket);
        Ok(port)
    }
}

impl DHTConnection for DHTConnectionImpl {
    fn receive_message(
        &mut self,
        data: &mut [u8],
    ) -> Result<(usize, String, u16), ConnectionError> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| ConnectionError::new("Socket not bound"))?;
        let (len, addr) = socket
            .recv_from(data)
            .map_err(|e| ConnectionError::new(format!("Failed to receive message: {}", e)))?;
        Ok((len, addr.ip().to_string(), addr.port()))
    }

    fn send_message(&mut self, data: &[u8], host: &str, port: u16) -> Result<usize, ConnectionError> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| ConnectionError::new("Socket not bound"))?;
        // Try a literal socket address first; fall back to hostname
        // resolution (e.g. "localhost") via ToSocketAddrs. Resolved
        // addresses that do not match the socket's family (e.g. ::1 on an
        // AF_INET socket) are skipped.
        let want_v6 = self.family != AF_INET;
        let addrs: Vec<std::net::SocketAddr> = addr_with_family(host, port, self.family)
            .parse::<std::net::SocketAddr>()
            .map(|a| vec![a])
            .unwrap_or_else(|_| {
                (host, port)
                    .to_socket_addrs()
                    .map(|it| it.collect())
                    .unwrap_or_default()
            });
        let mut last_err = None;
        for addr in addrs {
            if addr.is_ipv6() != want_v6 {
                continue;
            }
            match socket.send_to(data, addr) {
                Ok(len) => return Ok(len),
                Err(e) => last_err = Some(e),
            }
        }
        Err(ConnectionError::new(format!(
            "Failed to send message: {}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "no usable destination address".to_string())
        )))
    }
}

fn addr_with_family(host: &str, port: u16, family: i32) -> String {
    if family == AF_INET {
        format!("{}:{}", host, port)
    } else {
        format!("[{}]:{}", host, port)
    }
}
