//! Native DownloadEngine command infrastructure.
//!
//! This module implements the core command system for the native download engine,
//! replacing the temporary reqwest-based transport with a native implementation
//! that mirrors the C++ aria2 architecture.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::option::Options;

/// Connection type: HTTP (plain TCP) or HTTPS (TLS-wrapped)
enum Connection {
    Http(TcpStream),
    Https(rustls::StreamOwned<rustls::ClientConnection, TcpStream>),
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Connection::Http(stream) => stream.read(buf),
            Connection::Https(tls_stream) => tls_stream.read(buf),
        }
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Connection::Http(stream) => stream.write(buf),
            Connection::Https(tls_stream) => tls_stream.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Connection::Http(stream) => stream.flush(),
            Connection::Https(tls_stream) => tls_stream.flush(),
        }
    }
}

/// Command unique identifier (C++ `cuid_t`).
pub type Cuid = i64;

/// Command execution status (C++ `Command::STATUS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandStatus {
    /// Command is in all status groups
    All,
    /// Command is inactive (not scheduled)
    Inactive,
    /// Command is active and scheduled
    Active,
    /// Command is realtime
    Realtime,
    /// Command is one-shot realtime
    OneshotRealtime,
}

/// Command execution result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandResult {
    /// Command completed successfully
    Success,
    /// Command needs to be rescheduled
    Waiting,
    /// Command encountered an error
    Error(String),
    /// Command is done and should be removed
    Done,
}

/// Base command trait mirroring C++ `Command` class.
pub trait Command {
    /// Returns the unique command identifier.
    fn cuid(&self) -> Cuid;

    /// Returns the current status.
    fn status(&self) -> CommandStatus;

    /// Sets the command status.
    fn set_status(&mut self, status: CommandStatus);

    /// Executes the command. Returns the result.
    fn execute(&mut self) -> CommandResult;

    /// Returns whether read event is enabled.
    fn read_event_enabled(&self) -> bool {
        false
    }

    /// Returns whether write event is enabled.
    fn write_event_enabled(&self) -> bool {
        false
    }

    /// Returns whether error event is enabled.
    fn error_event_enabled(&self) -> bool {
        false
    }

    /// Returns whether HUP event is enabled.
    fn hup_event_enabled(&self) -> bool {
        false
    }
}

/// Event poll abstraction for I/O multiplexing.
/// 
/// This is a simplified implementation that uses blocking I/O for now.
/// Future versions can use platform-specific I/O multiplexing (epoll/kqueue/IOCP).
pub struct EventPoll {
    /// Timeout for poll operations
    timeout: Duration,
}

impl EventPoll {
    /// Creates a new event poll instance.
    pub fn new() -> Self {
        EventPoll {
            timeout: Duration::from_millis(100),
        }
    }

    /// Sets the poll timeout.
    pub fn set_timeout(&mut self, timeout: Duration) {
        self.timeout = timeout;
    }

    /// Performs a poll operation.
    /// 
    /// In this simplified implementation, this just sleeps for the timeout duration.
    /// A full implementation would use platform-specific I/O multiplexing.
    pub fn poll(&self) -> std::io::Result<()> {
        std::thread::sleep(self.timeout);
        Ok(())
    }
}

/// DownloadEngine event loop manager.
///
/// This manages the command queue and event loop for native downloads.
pub struct EngineLoop {
    /// Command queue
    commands: VecDeque<Rc<RefCell<dyn Command>>>,
    /// Event poll instance
    poll: EventPoll,
    /// Next command ID
    next_cuid: Cuid,
    /// Whether the engine is running
    running: bool,
    /// Maximum iterations to prevent infinite loops
    max_iterations: usize,
    /// Current iteration count
    iteration_count: usize,
    /// Last error encountered (for error reporting)
    last_error: Option<String>,
}

impl EngineLoop {
    /// Creates a new engine loop.
    pub fn new() -> Self {
        EngineLoop {
            commands: VecDeque::new(),
            poll: EventPoll::new(),
            next_cuid: 1,
            running: false,
            max_iterations: 1000000, // Prevent infinite loops
            iteration_count: 0,
            last_error: None,
        }
    }

    /// Generates a new unique command ID.
    pub fn next_cuid(&mut self) -> Cuid {
        let cuid = self.next_cuid;
        self.next_cuid += 1;
        cuid
    }

    /// Adds a command to the queue.
    pub fn add_command(&mut self, command: Rc<RefCell<dyn Command>>) {
        self.commands.push_back(command);
    }

    /// Removes a command from the queue.
    pub fn remove_command(&mut self, cuid: Cuid) {
        self.commands.retain(|cmd| cmd.borrow().cuid() != cuid);
    }

    /// Starts the engine loop.
    pub fn run(&mut self) -> std::io::Result<()> {
        self.running = true;
        self.iteration_count = 0;

        while self.running && !self.commands.is_empty() {
            if self.iteration_count >= self.max_iterations {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "Maximum iteration count exceeded",
                ));
            }

            self.iteration_count += 1;
            self.process_commands()?;
            
            if !self.commands.is_empty() {
                self.poll.poll()?;
            }
        }

        Ok(())
    }

    /// Processes all commands in the queue.
    fn process_commands(&mut self) -> std::io::Result<()> {
        let mut i = 0;
        while i < self.commands.len() {
            let cmd = self.commands[i].clone();
            let result = {
                let mut cmd_ref = cmd.borrow_mut();
                cmd_ref.execute()
            };

            match result {
                CommandResult::Success | CommandResult::Waiting => {
                    // Keep the command in the queue
                    i += 1;
                }
                CommandResult::Error(err) => {
                    // Store the error and remove the command
                    self.last_error = Some(err);
                    self.commands.remove(i);
                }
                CommandResult::Done => {
                    // Remove the command when done
                    self.commands.remove(i);
                }
            }
        }
        Ok(())
    }

    /// Stops the engine loop.
    pub fn stop(&mut self) {
        self.running = false;
    }

    /// Returns the number of pending commands.
    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    /// Returns the last error encountered, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

impl Default for EngineLoop {
    fn default() -> Self {
        Self::new()
    }
}

/// Native HTTP download command.
///
/// This command handles the complete HTTP download lifecycle:
/// 1. Establish TCP connection
/// 2. Send HTTP request
/// 3. Receive HTTP response
/// 4. Download and write data
pub struct NativeHttpDownloadCommand {
    cuid: Cuid,
    status: CommandStatus,
    uri: String,
    output_path: std::path::PathBuf,
    completed: bool,
}

impl NativeHttpDownloadCommand {
    /// Creates a new native HTTP download command.
    pub fn new(
        cuid: Cuid,
        uri: String,
        output_path: std::path::PathBuf,
        _option: Options,
    ) -> Self {
        NativeHttpDownloadCommand {
            cuid,
            status: CommandStatus::Active,
            uri,
            output_path,
            completed: false,
        }
    }

    /// Downloads a file using native TCP/TLS implementation.
    fn download_native(&mut self) -> CommandResult {
        if self.completed {
            return CommandResult::Done;
        }

        // Parse the URI to extract host, port, path, and scheme
        let (host, port, path, is_https) = match self.parse_uri(&self.uri) {
            Some(parts) => parts,
            None => return CommandResult::Error("Invalid URI".to_string()),
        };

        // Establish TCP connection
        let addr = format!("{}:{}", host, port);
        let tcp_stream = match TcpStream::connect(&addr) {
            Ok(stream) => stream,
            Err(e) => return CommandResult::Error(format!("Connection failed: {}", e)),
        };

        // Wrap in TLS if HTTPS
        let mut connection = if is_https {
            match Self::setup_tls(tcp_stream, &host) {
                Ok(tls_stream) => Connection::Https(tls_stream),
                Err(e) => return CommandResult::Error(format!("TLS setup failed: {}", e)),
            }
        } else {
            Connection::Http(tcp_stream)
        };

        // Build HTTP request
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: aria2-rs/1.37.0\r\nConnection: close\r\n\r\n",
            path, host
        );

        // Send request
        if let Err(e) = connection.write_all(request.as_bytes()) {
            return CommandResult::Error(format!("Failed to send request: {}", e));
        }

        // Read response headers
        let mut response_buf = Vec::new();
        let mut byte = [0u8; 1];
        let mut header_end_pos = None;

        // Read until we find the end of headers (\r\n\r\n)
        loop {
            match connection.read(&mut byte) {
                Ok(0) => break, // EOF
                Ok(_) => {
                    response_buf.push(byte[0]);
                    if response_buf.len() >= 4 {
                        let len = response_buf.len();
                        if &response_buf[len-4..] == b"\r\n\r\n" {
                            header_end_pos = Some(len);
                            break;
                        }
                    }
                }
                Err(e) => return CommandResult::Error(format!("Failed to read response: {}", e)),
            }
        }

        let header_end_pos = match header_end_pos {
            Some(pos) => pos,
            None => return CommandResult::Error("Incomplete headers".to_string()),
        };

        // Parse status code
        let headers_str = String::from_utf8_lossy(&response_buf[..header_end_pos]);
        let status_line = headers_str.lines().next().unwrap_or("");
        let status_code: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);

        if status_code < 200 || status_code >= 300 {
            return CommandResult::Error(format!("HTTP error: {}", status_code));
        }

        // Create output file
        if let Some(parent) = self.output_path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return CommandResult::Error(format!("Failed to create directory: {}", e));
                }
            }
        }

        let mut file = match std::fs::File::create(&self.output_path) {
            Ok(file) => file,
            Err(e) => return CommandResult::Error(format!("Failed to create file: {}", e)),
        };

        // Write remaining data to file
        let mut buffer = [0u8; 8192];
        loop {
            match connection.read(&mut buffer) {
                Ok(0) => break, // EOF
                Ok(n) => {
                    if let Err(e) = file.write_all(&buffer[..n]) {
                        return CommandResult::Error(format!("Failed to write file: {}", e));
                    }
                }
                Err(e) => {
                    // Handle TLS close_notify gracefully - this is expected when server closes connection
                    let err_msg = e.to_string();
                    if err_msg.contains("peer closed connection without sending TLS close_notify") 
                        || err_msg.contains("unexpected_eof")
                        || err_msg.contains("Connection reset") {
                        // This is a normal end-of-data condition, not an error
                        break;
                    }
                    return CommandResult::Error(format!("Failed to read data: {}", e));
                }
            }
        }

        self.completed = true;
        CommandResult::Done
    }

    /// Sets up TLS for HTTPS connection.
    fn setup_tls(stream: TcpStream, hostname: &str) -> std::io::Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>> {
        // Build TLS configuration with webpki roots
        let mut root_store = rustls::RootCertStore::empty();
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

        let config = rustls::ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth();

        // Create TLS client connection
        let server_name = rustls::pki_types::ServerName::try_from(hostname.to_string())
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;

        let client = rustls::ClientConnection::new(Arc::new(config), server_name)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        // Wrap the TCP stream in TLS
        let tls_stream = rustls::StreamOwned::new(client, stream);

        Ok(tls_stream)
    }

    /// Parses a URI into host, port, path, and scheme components.
    fn parse_uri(&self, uri: &str) -> Option<(String, u16, String, bool)> {
        // Determine scheme and strip it
        let (scheme, without_scheme) = if uri.starts_with("https://") {
            ("https", &uri[8..])
        } else if uri.starts_with("http://") {
            ("http", &uri[7..])
        } else {
            return None;
        };

        let parts: Vec<&str> = without_scheme.splitn(2, '/').collect();
        
        if parts.is_empty() {
            return None;
        }

        let host_port = parts[0];
        let path = if parts.len() > 1 {
            format!("/{}", parts[1])
        } else {
            "/".to_string()
        };

        let default_port = if scheme == "https" { 443 } else { 80 };
        let (host, port) = if host_port.contains(':') {
            let mut hp = host_port.splitn(2, ':');
            let host = hp.next()?.to_string();
            let port = hp.next()?.parse().ok()?;
            (host, port)
        } else {
            (host_port.to_string(), default_port)
        };

        Some((host, port, path, scheme == "https"))
    }
}

impl Command for NativeHttpDownloadCommand {
    fn cuid(&self) -> Cuid {
        self.cuid
    }

    fn status(&self) -> CommandStatus {
        self.status
    }

    fn set_status(&mut self, status: CommandStatus) {
        self.status = status;
    }

    fn execute(&mut self) -> CommandResult {
        self.download_native()
    }
}
