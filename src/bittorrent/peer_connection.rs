//! Migrated from aria2 `PeerConnection.h` / `PeerConnection.cc`.
//!
//! Handles the raw socket buffer for a peer connection: incoming handshake
//! and message bytes, plus the send buffer.

/// The maximum length of the receive buffer.
///
/// If the message length (including the 4 bytes length prefix and the
/// payload) is larger than this value, the message is dropped.
///
/// Mirrors the C++ `MAX_BUFFER_CAPACITY = MAX_BLOCK_LENGTH + 128` where
/// `MAX_BLOCK_LENGTH = 64_k`.
pub const MAX_BUFFER_CAPACITY: usize = 64 * 1024 + 128;

/// A peer connection.
///
/// Mirrors the C++ `PeerConnection` class. The socket I/O parts are not
/// migrated yet; only the buffer handling required by the migrated tests
/// is implemented.
#[derive(Debug)]
pub struct PeerConnection {
    #[allow(dead_code)]
    cuid: i64,
    /// The capacity of the receive buffer.
    buffer_capacity: usize,
    /// The internal buffer of incoming handshakes and messages.
    resbuf: Vec<u8>,
    /// The number of bytes written in `resbuf`.
    resbuf_length: usize,
}

impl PeerConnection {
    /// Creates a new peer connection for the given cuid.
    ///
    /// Mirrors the C++ `PeerConnection(cuid_t cuid, ...)` constructor.
    pub fn new(cuid: i64) -> Self {
        Self {
            cuid,
            buffer_capacity: MAX_BUFFER_CAPACITY,
            resbuf: vec![0u8; MAX_BUFFER_CAPACITY],
            resbuf_length: 0,
        }
    }

    /// Presets the receive buffer with `data`.
    ///
    /// Mirrors the C++ `presetBuffer(const unsigned char* data, size_t
    /// length)`.
    pub fn preset_buffer(&mut self, data: &[u8]) {
        assert!(data.len() <= MAX_BUFFER_CAPACITY);
        self.resbuf_length = data.len();
        self.resbuf[..data.len()].copy_from_slice(data);
    }

    /// Returns the receive buffer.
    ///
    /// Mirrors the C++ `getBuffer`.
    pub fn get_buffer(&self) -> &[u8] {
        &self.resbuf
    }

    /// Returns the number of bytes written in the receive buffer.
    ///
    /// Mirrors the C++ `getBufferLength`.
    pub fn get_buffer_length(&self) -> usize {
        self.resbuf_length
    }

    /// Reserves the receive buffer with at least `min_size` bytes.
    ///
    /// Mirrors the C++ `reserveBuffer(size_t minSize)`: the buffer is only
    /// reallocated when the current capacity is smaller than `min_size`;
    /// existing bytes are preserved.
    pub fn reserve_buffer(&mut self, min_size: usize) {
        if self.buffer_capacity < min_size {
            self.buffer_capacity = min_size;
            let mut new_resbuf = vec![0u8; min_size];
            new_resbuf[..self.resbuf_length]
                .copy_from_slice(&self.resbuf[..self.resbuf_length]);
            self.resbuf = new_resbuf;
        }
    }

    /// Returns the capacity of the receive buffer.
    ///
    /// Mirrors the C++ `getBufferCapacity`.
    pub fn get_buffer_capacity(&self) -> usize {
        self.buffer_capacity
    }
}
