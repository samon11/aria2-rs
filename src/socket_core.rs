//! Migrated from aria2 `SocketCore.h` / `SocketCore.cc`.
//!
//! A Rust subset of the C++ `SocketCore` class built on `std::net`, plus the
//! `net::` address helpers (`get_bin_addr`, `verify_hostname`) and the
//! `inet_ntop` / `inet_pton` conversion functions declared in
//! `SocketCore.h`.
//!
//! Only the functionality exercised by the migrated `SocketCoreTest` is
//! implemented, plus the TCP stream operations (`establish_connection`,
//! `begin_listen`, `accept_connection`, `set_blocking_mode`, `read_data`,
//! `write_data`) added additively for the MSE handshake migration:
//!
//! * `SocketCore::new` / `SocketCore::new_datagram`
//! * `SocketCore::bind`
//! * `SocketCore::get_addr_info`
//! * `SocketCore::write_data_to` (C++ `writeData`)
//! * `SocketCore::read_data_from`
//! * `SocketCore::get_socket_error`
//! * `SocketCore::establish_connection` / `begin_listen` / `accept_connection`
//! * `SocketCore::set_blocking_mode` / `read_data` / `write_data`
//! * `socket_core::net::get_bin_addr`
//! * `socket_core::net::verify_hostname`
//! * `socket_core::inet_ntop`
//! * `socket_core::inet_pton`

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};

/// The socket type of a [`SocketCore`], mirroring the C++ `sockType_` member
/// (SOCK_STREAM / SOCK_DGRAM).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketType {
    /// C++ `SOCK_STREAM`.
    Stream,
    /// C++ `SOCK_DGRAM`.
    Dgram,
}

/// The underlying socket implementation chosen by [`SocketType`].
#[derive(Debug)]
enum SocketImpl {
    /// TCP sockets are represented by a [`TcpListener`]; note that unlike C++
    /// (which only calls `bind()` until `beginListen()`), the std listener is
    /// already listening. This does not affect the subset tested here.
    Stream(TcpListener),
    /// A connected TCP stream (the C++ socket after `establishConnection` or
    /// `acceptConnection`). Additive for the MSE handshake migration.
    Connected(TcpStream),
    /// UDP sockets map directly onto [`UdpSocket`].
    Dgram(UdpSocket),
}

impl SocketImpl {
    fn local_addr(&self) -> std::io::Result<SocketAddr> {
        match self {
            SocketImpl::Stream(l) => l.local_addr(),
            SocketImpl::Connected(s) => s.local_addr(),
            SocketImpl::Dgram(s) => s.local_addr(),
        }
    }
}

/// An endpoint (address, port) pair, mirroring the C++ `Endpoint` struct.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Endpoint {
    /// The numeric IP address.
    pub addr: String,
    /// The port number.
    pub port: u16,
}

impl Endpoint {
    fn from_socket_addr(addr: SocketAddr) -> Self {
        Endpoint {
            addr: addr.ip().to_string(),
            port: addr.port(),
        }
    }
}

/// The socket core, mirroring the C++ `SocketCore` class (subset).
///
/// C++ exceptions are converted to `Result::Err` values. The C++
/// out-parameter of `readDataFrom(Endpoint& sender)` becomes the second
/// element of the returned tuple.
#[derive(Debug)]
pub struct SocketCore {
    sock_type: SocketType,
    socket: Option<SocketImpl>,
}

impl SocketCore {
    /// Creates an unbound TCP socket core, mirroring the C++ default
    /// constructor `SocketCore()`.
    pub fn new() -> Self {
        SocketCore {
            sock_type: SocketType::Stream,
            socket: None,
        }
    }

    /// Creates an unbound datagram socket core, mirroring the C++
    /// `SocketCore(SOCK_DGRAM)` constructor used by the tests.
    pub fn new_datagram() -> Self {
        SocketCore {
            sock_type: SocketType::Dgram,
            socket: None,
        }
    }

    /// Binds the socket to the wildcard address on the given port.
    ///
    /// Mirrors the C++ `SocketCore::bind(uint16_t port, int flags)` with
    /// `AF_UNSPEC`. On failure the IPv4 wildcard is tried first and the IPv6
    /// wildcard second.
    pub fn bind(&mut self, port: u16) -> Result<(), String> {
        // Close any existing connection first, like the C++ bind() does.
        self.socket = None;
        match self.sock_type {
            SocketType::Stream => {
                let listener = TcpListener::bind(SocketAddr::new(
                    std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                    port,
                ))
                .map_err(|e| format!("Failed to bind the socket. Cause:{}", e))?;
                self.socket = Some(SocketImpl::Stream(listener));
                Ok(())
            }
            SocketType::Dgram => {
                let v4 = UdpSocket::bind(SocketAddr::new(
                    std::net::IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                    port,
                ));
                match v4 {
                    Ok(socket) => {
                        self.socket = Some(SocketImpl::Dgram(socket));
                        Ok(())
                    }
                    Err(_) => {
                        let socket = UdpSocket::bind(SocketAddr::new(
                            std::net::IpAddr::V6(Ipv6Addr::UNSPECIFIED),
                            port,
                        ))
                        .map_err(|e| {
                            format!("Failed to bind the socket. Cause:{}", e)
                        })?;
                        self.socket = Some(SocketImpl::Dgram(socket));
                        Ok(())
                    }
                }
            }
        }
    }

    /// Closes the connection, mirroring the C++ `closeConnection`. The C++
    /// destructor calls this implicitly; in Rust the `Drop` implementation of
    /// the underlying std types closes the descriptor automatically.
    pub fn close_connection(&mut self) {
        self.socket = None;
    }

    fn socket_or_err(&self) -> Result<&SocketImpl, String> {
        self.socket
            .as_ref()
            .ok_or_else(|| "SocketCore is not bound.".to_string())
    }

    fn socket_or_err_mut(&mut self) -> Result<&mut SocketImpl, String> {
        self.socket
            .as_mut()
            .ok_or_else(|| "SocketCore is not bound.".to_string())
    }

    /// Returns the local address of the socket as an [`Endpoint`].
    ///
    /// Mirrors the C++ `SocketCore::getAddrInfo()`.
    pub fn get_addr_info(&self) -> Result<Endpoint, String> {
        let socket = self.socket_or_err()?;
        let addr = socket
            .local_addr()
            .map_err(|e| format!("Failed to get the socket name. Cause:{}", e))?;
        Ok(Endpoint::from_socket_addr(addr))
    }

    /// Sends `data` to `host`:`port` using `sendto`.
    ///
    /// Mirrors the C++ `SocketCore::writeData`. Like the C++ code, which
    /// iterates over the `getaddrinfo` results and stops at the first
    /// successful send, this tries every resolved address. Addresses whose
    /// family matches the local socket's family are tried first so that a
    /// datagram is not silently dropped by sending it to an address family
    /// the bound socket cannot reach.
    pub fn write_data_to(&self, data: &[u8], host: &str, port: u16) -> Result<usize, String> {
        let socket = self.socket_or_err()?;
        let socket_impl = match socket {
            SocketImpl::Dgram(s) => s,
            SocketImpl::Stream(_) | SocketImpl::Connected(_) => {
                return Err("write_data_to requires a datagram socket.".to_string())
            }
        };
        let addrs: Vec<SocketAddr> = (host, port)
            .to_socket_addrs()
            .map_err(|e| format!("Failed to send data. Cause:{}", e))?
            .collect();
        if addrs.is_empty() {
            return Err(format!("Failed to send data. Cause:host {} not resolved", host));
        }
        let local_family_is_v4 = socket_impl
            .local_addr()
            .map(|a| a.is_ipv4())
            .unwrap_or(true);
        let (preferred, others): (Vec<SocketAddr>, Vec<SocketAddr>) =
            addrs.into_iter().partition(|a| a.is_ipv4() == local_family_is_v4);
        let mut last_err: Option<std::io::Error> = None;
        for addr in preferred.into_iter().chain(others) {
            match socket_impl.send_to(data, addr) {
                Ok(n) => return Ok(n),
                Err(e) => last_err = Some(e),
            }
        }
        Err(format!(
            "Failed to send data. Cause:{}",
            last_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "no address available".to_string())
        ))
    }

    /// Receives up to `len` bytes and returns the data together with the
    /// sender's [`Endpoint`].
    ///
    /// Mirrors the C++ `SocketCore::readDataFrom`; the C++ out-parameter
    /// `Endpoint& sender` becomes the second element of the returned tuple.
    pub fn read_data_from(&self, len: usize) -> Result<(Vec<u8>, Endpoint), String> {
        let socket = self.socket_or_err()?;
        let socket_impl = match socket {
            SocketImpl::Dgram(s) => s,
            SocketImpl::Stream(_) | SocketImpl::Connected(_) => {
                return Err("read_data_from requires a datagram socket.".to_string())
            }
        };
        let mut buf = vec![0u8; len];
        let (n, sender) = socket_impl
            .recv_from(&mut buf)
            .map_err(|e| format!("Failed to receive data. Cause:{}", e))?;
        buf.truncate(n);
        Ok((buf, Endpoint::from_socket_addr(sender)))
    }

    /// Returns the pending socket error as a string, or the empty string when
    /// there is no error.
    ///
    /// Mirrors the C++ `SocketCore::getSocketError`, which calls
    /// `getsockopt(SOL_SOCKET, SO_ERROR)`.
    pub fn get_socket_error(&self) -> Result<String, String> {
        let socket = self.socket_or_err()?;
        let raw = raw_socket(socket);
        unsafe {
            let mut error: i32 = 0;
            #[cfg(windows)]
            {
                let mut optlen: i32 = std::mem::size_of::<i32>() as i32;
                if getsockopt(raw, sockopt::SOL_SOCKET, sockopt::SO_ERROR, &mut error, &mut optlen)
                    == -1
                {
                    return Err(format!(
                        "Failed to get socket error: {}",
                        std::io::Error::last_os_error()
                    ));
                }
            }
            #[cfg(unix)]
            {
                let mut optlen: usize = std::mem::size_of::<i32>();
                if getsockopt(
                    raw as i32,
                    sockopt::SOL_SOCKET,
                    sockopt::SO_ERROR,
                    &mut error,
                    &mut optlen,
                ) == -1
                {
                    return Err(format!(
                        "Failed to get socket error: {}",
                        std::io::Error::last_os_error()
                    ));
                }
            }
            if error != 0 {
                return Ok(std::io::Error::from_raw_os_error(error).to_string());
            }
        }
        Ok(String::new())
    }

    // -----------------------------------------------------------------------
    // TCP stream operations (additive for the MSE handshake migration)
    // -----------------------------------------------------------------------

    /// Connects to `host`:`port`, mirroring the C++
    /// `SocketCore::establishConnection`. The socket must not be bound yet
    /// (C++ closes any existing connection first).
    pub fn establish_connection(&mut self, host: &str, port: u16) -> Result<(), String> {
        self.socket = None;
        match self.sock_type {
            SocketType::Stream => {
                let stream = TcpStream::connect((host, port))
                    .map_err(|e| format!("Failed to establish connection. Cause:{}", e))?;
                self.socket = Some(SocketImpl::Connected(stream));
                Ok(())
            }
            SocketType::Dgram => {
                // C++ establishConnection only handles SOCK_STREAM.
                Err("establish_connection requires a stream socket.".to_string())
            }
        }
    }

    /// Starts listening, mirroring the C++ `SocketCore::beginListen`. The std
    /// [`TcpListener`] is already listening after `bind`, so this only
    /// verifies that a listener exists.
    pub fn begin_listen(&self) -> Result<(), String> {
        match self.socket {
            Some(SocketImpl::Stream(_)) => Ok(()),
            _ => Err("begin_listen requires a bound stream socket.".to_string()),
        }
    }

    /// Accepts an incoming connection, mirroring the C++
    /// `SocketCore::acceptConnection`. The returned [`SocketCore`] owns the
    /// accepted stream and is blocking by default (like the C++ socket, which
    /// the caller then puts into blocking mode).
    pub fn accept_connection(&self) -> Result<SocketCore, String> {
        let listener = match self.socket {
            Some(SocketImpl::Stream(ref l)) => l,
            _ => return Err("accept_connection requires a listening socket.".to_string()),
        };
        let (stream, _addr) = listener
            .accept()
            .map_err(|e| format!("Failed to accept connection. Cause:{}", e))?;
        Ok(SocketCore {
            sock_type: SocketType::Stream,
            socket: Some(SocketImpl::Connected(stream)),
        })
    }

    /// Sets blocking (true) or non-blocking (false) mode, mirroring the C++
    /// `SocketCore::setBlockingMode` / `setNonBlockingMode`. Std sockets are
    /// blocking by default, so this is mostly a no-op for the default mode.
    pub fn set_blocking_mode(&self, blocking: bool) -> Result<(), String> {
        match self.socket {
            Some(SocketImpl::Stream(ref l)) => l
                .set_nonblocking(!blocking)
                .map_err(|e| format!("Failed to set blocking mode. Cause:{}", e)),
            Some(SocketImpl::Connected(ref s)) => s
                .set_nonblocking(!blocking)
                .map_err(|e| format!("Failed to set blocking mode. Cause:{}", e)),
            Some(SocketImpl::Dgram(ref s)) => s
                .set_nonblocking(!blocking)
                .map_err(|e| format!("Failed to set blocking mode. Cause:{}", e)),
            None => Err("SocketCore is not bound.".to_string()),
        }
    }

    /// Reads up to `buf.len()` bytes from the connected stream and returns
    /// the number of bytes read; 0 signals EOF. Mirrors the C++
    /// `SocketCore::readData` (blocking: reads at least one byte unless EOF).
    pub fn read_data(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let socket = self.socket_or_err_mut()?;
        match socket {
            SocketImpl::Connected(s) => s
                .read(buf)
                .map_err(|e| format!("Failed to read data. Cause:{}", e)),
            _ => Err("read_data requires a connected stream socket.".to_string()),
        }
    }

    /// Writes all of `data` to the connected stream and returns the number of
    /// bytes written. Mirrors the C++ `SocketCore::writeData` (blocking: the
    /// whole buffer is written or an error is returned).
    pub fn write_data(&mut self, data: &[u8]) -> Result<usize, String> {
        let socket = self.socket_or_err_mut()?;
        let stream = match socket {
            SocketImpl::Connected(s) => s,
            _ => return Err("write_data requires a connected stream socket.".to_string()),
        };
        let mut written = 0usize;
        while written < data.len() {
            let n = stream
                .write(&data[written..])
                .map_err(|e| format!("Failed to write data. Cause:{}", e))?;
            if n == 0 {
                return Err("Failed to write data. Cause:zero bytes written".to_string());
            }
            written += n;
        }
        Ok(written)
    }
}

impl Default for SocketCore {
    fn default() -> Self {
        SocketCore::new()
    }
}

// ---------------------------------------------------------------------------
// getsockopt(SOL_SOCKET, SO_ERROR) FFI
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod sockopt {
    pub const SOL_SOCKET: i32 = 0xffff;
    /// WSAGETSELECTERROR on Windows.
    pub const SO_ERROR: i32 = 0x1007;
}

#[cfg(unix)]
mod sockopt {
    pub const SOL_SOCKET: i32 = 1;
    pub const SO_ERROR: i32 = 4;
}

#[cfg(windows)]
#[link(name = "ws2_32")]
extern "system" {
    fn getsockopt(
        s: isize,
        level: i32,
        optname: i32,
        optval: *mut i32,
        optlen: *mut i32,
    ) -> i32;
}

#[cfg(unix)]
extern "C" {
    fn getsockopt(s: i32, level: i32, optname: i32, optval: *mut i32, optlen: *mut usize) -> i32;
}

#[cfg(windows)]
fn raw_socket(socket: &SocketImpl) -> isize {
    use std::os::windows::io::AsRawSocket;
    match socket {
        SocketImpl::Stream(l) => l.as_raw_socket() as isize,
        SocketImpl::Connected(s) => s.as_raw_socket() as isize,
        SocketImpl::Dgram(s) => s.as_raw_socket() as isize,
    }
}

#[cfg(unix)]
fn raw_socket(socket: &SocketImpl) -> isize {
    use std::os::unix::io::AsRawFd;
    match socket {
        SocketImpl::Stream(l) => l.as_raw_fd() as isize,
        SocketImpl::Connected(s) => s.as_raw_fd() as isize,
        SocketImpl::Dgram(s) => s.as_raw_fd() as isize,
    }
}

// ---------------------------------------------------------------------------
// inet_ntop / inet_pton
// ---------------------------------------------------------------------------

/// The maximum host string length, mirroring the C++ `NI_MAXHOST`.
pub const NI_MAXHOST: usize = 1025;

/// The address family argument of [`inet_ntop`] / [`inet_pton`], mirroring
/// the C++ `AF_INET` / `AF_INET6` constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFamily {
    /// C++ `AF_INET`.
    Inet,
    /// C++ `AF_INET6`.
    Inet6,
}

/// Converts a numeric address to its string form.
///
/// Mirrors the C++ `inetNtop`: `src` holds the raw address bytes (4 for
/// [`AddressFamily::Inet`], 16 for [`AddressFamily::Inet6`]) and the
/// NUL-terminated string is written to `dst`. Returns 0 on success, -1 on
/// error.
pub fn inet_ntop(af: AddressFamily, src: &[u8], dst: &mut [u8]) -> i32 {
    let s: String = match af {
        AddressFamily::Inet => {
            if src.len() < 4 {
                return -1;
            }
            Ipv4Addr::new(src[0], src[1], src[2], src[3]).to_string()
        }
        AddressFamily::Inet6 => {
            if src.len() < 16 {
                return -1;
            }
            let mut a = [0u8; 16];
            a.copy_from_slice(&src[..16]);
            Ipv6Addr::from(a).to_string()
        }
    };
    let bytes = s.as_bytes();
    if dst.len() < bytes.len() + 1 {
        return -1;
    }
    dst[..bytes.len()].copy_from_slice(bytes);
    dst[bytes.len()] = 0;
    0
}

/// Parses a string address into its binary form.
///
/// Mirrors the C++ `inetPton`: returns 0 on success and -1 when `src` is not
/// a numeric address of the family selected by `af` (host names are
/// rejected).
pub fn inet_pton(af: AddressFamily, src: &str, dst: &mut [u8]) -> i32 {
    let mut binaddr = [0u8; 16];
    let len = net::get_bin_addr(&mut binaddr, src);
    match af {
        AddressFamily::Inet => {
            if len != 4 || dst.len() < 4 {
                return -1;
            }
            dst[..4].copy_from_slice(&binaddr[..4]);
            0
        }
        AddressFamily::Inet6 => {
            if len != 16 || dst.len() < 16 {
                return -1;
            }
            dst[..16].copy_from_slice(&binaddr[..16]);
            0
        }
    }
}

// ---------------------------------------------------------------------------
// net:: helpers
// ---------------------------------------------------------------------------

/// Address helpers, mirroring the C++ `net::` namespace in `SocketCore.cc`.
pub mod net {
    use std::net::{Ipv4Addr, Ipv6Addr};

    use crate::util;

    /// Converts a numeric IP address string to its binary form and writes it
    /// to `dest`, returning the number of bytes written (4 for IPv4, 16 for
    /// IPv6, 0 when `ip` is not a numeric address).
    ///
    /// Mirrors the C++ `net::getBinAddr`, which uses `getaddrinfo` with
    /// `AI_NUMERICHOST`; the std address parsers provide the same
    /// numeric-only behavior.
    pub fn get_bin_addr(dest: &mut [u8], ip: &str) -> usize {
        if let Ok(v4) = ip.parse::<Ipv4Addr>() {
            if dest.len() >= 4 {
                dest[..4].copy_from_slice(&v4.octets());
                return 4;
            }
            return 0;
        }
        if let Ok(v6) = ip.parse::<Ipv6Addr>() {
            if dest.len() >= 16 {
                dest[..16].copy_from_slice(&v6.octets());
                return 16;
            }
            return 0;
        }
        0
    }

    /// Verifies that `hostname` matches the certificate names.
    ///
    /// Mirrors the C++ `net::verifyHostname`. `ip_addrs` holds raw binary
    /// address bytes (the C++ `std::string` can contain NUL bytes), hence
    /// `Vec<u8>` rather than `String`.
    pub fn verify_hostname(
        hostname: &str,
        dns_names: &[String],
        ip_addrs: &[Vec<u8>],
        common_name: &str,
    ) -> bool {
        if util::is_numeric_host(hostname) {
            if ip_addrs.is_empty() {
                return common_name == hostname;
            }
            // We need max 16 bytes to store IPv6 address.
            let mut bin_addr = [0u8; 16];
            let addr_len = get_bin_addr(&mut bin_addr, hostname);
            if addr_len == 0 {
                return false;
            }
            for ip_addr in ip_addrs {
                if addr_len == ip_addr.len() && bin_addr[..addr_len] == ip_addr[..addr_len] {
                    return true;
                }
            }
            return false;
        }

        if dns_names.is_empty() {
            return util::tls_hostname_match(common_name, hostname);
        }
        for dns_name in dns_names {
            if util::tls_hostname_match(dns_name, hostname) {
                return true;
            }
        }
        false
    }
}