//! Migrated from aria2 `MSEHandshake.h` / `MSEHandshake.cc`.
//!
//! The BitTorrent MSE (Message Stream Encryption) handshake, also known as
//! Message Stream Encryption / BitTorrent protocol encryption. An initiator
//! and a receiver exchange Diffie-Hellman public keys, derive ARC4 cipher
//! keys from the shared secret and the info hash, and then exchange the
//! encrypted negotiation steps (crypto provide/select, VC marker, pads, IA).
//!
//! The C++ class is driven by an event loop (`getWantRead`/`getWantWrite` +
//! `read`/`send`); this port keeps the same state-machine API so the migrated
//! [`MSEHandshakeTest`](../../../../tests/mse_handshake_test.rs) can drive
//! both ends over a blocking socket pair exactly like the C++ test does.
//!
//! Deviations from C++ (documented at the call sites):
//! - C++ exceptions become [`MseError`] values returned in a `Result`.
//! - The C++ `SocketBuffer` send-buffer machinery is reduced to a plain send
//!   buffer flushed with blocking writes (`write_data` writes the whole
//!   buffer or fails), which is what the blocking test flow exercises.
//! - `SimpleRandomizer::getRandomNumber` becomes `rand::thread_rng()`.
//! - The C++ `n` bignum type maps to [`DhKeyExchange`].

use std::fmt;

use rand::{Rng, RngCore};

use crate::arc4::Arc4Encryptor;
use crate::bittorrent::bt_handshake_message::BtHandshakeMessage;
use crate::dh_key_exchange::{DhError, DhKeyExchange};
use crate::download_context::DownloadContext;
use crate::message_digest::MessageDigest;
use crate::option::Options;
use crate::socket_core::SocketCore;

/// Minimum crypto level preference (C++ `PREF_BT_MIN_CRYPTO_LEVEL`).
pub const PREF_BT_MIN_CRYPTO_LEVEL: &str = "bt-min-crypto-level";
/// Force-encryption preference (C++ `PREF_BT_FORCE_ENCRYPTION`).
pub const PREF_BT_FORCE_ENCRYPTION: &str = "bt-require-crypto";
/// Value of `bt-min-crypto-level` allowing plain text (C++ `V_PLAIN`).
pub const V_PLAIN: &str = "plain";
/// Value of `bt-min-crypto-level` requiring ARC4 (C++ `V_ARC4`).
pub const V_ARC4: &str = "arc4";

/// The 768-bit MODP prime used by the C++ `MSEHandshake.cc` (RFC 2409 group
/// 1 extended to 768 bits); the hex string is ASCII, exactly as in C++.
const PRIME: &str = concat!(
    "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA63B",
    "139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F14374FE1356D6D51C245E485",
    "B576625E7EC6F44C42E9A63A36210000000000090563"
);
/// The DH generator (C++ `GENERATOR`).
const GENERATOR: &str = "2";
/// C++ `PRIME_BITS`.
const PRIME_BITS: usize = 768;
/// C++ `KEY_LENGTH` = `(PRIME_BITS + 7) / 8`.
const KEY_LENGTH: usize = (PRIME_BITS + 7) / 8;
/// C++ `MAX_BUFFER_LENGTH`: the largest buffering occurs when the receiver
/// receives the step2 handshake; IA is assumed to be at most
/// `BtHandshakeMessage::MESSAGE_LENGTH`.
const MAX_BUFFER_LENGTH: usize = 636;
/// C++ `MSEHandshake::VC_LENGTH`.
const VC_LENGTH: usize = 8;
/// Maximum pad length (C++ anonymous-namespace `MAX_PAD_LENGTH`).
const MAX_PAD_LENGTH: usize = 512;
/// C++ anonymous-namespace `CRYPTO_BITFIELD_LENGTH`.
const CRYPTO_BITFIELD_LENGTH: usize = 4;
/// Length of the info hash (C++ `INFO_HASH_LENGTH`).
const INFO_HASH_LENGTH: usize = 20;
/// Synchronization limit for the initiator when searching for the VC marker
/// (C++ `findInitiatorVCMarker`: "616 is synchronization point of
/// initiator").
const INITIATOR_SYNC_LIMIT: usize = 616;
/// Synchronization limit for the receiver when searching for the req1 hash
/// marker (C++ `findReceiverHashMarker`: "628 is synchronization limit of
/// receiver").
const RECEIVER_SYNC_LIMIT: usize = 628;

/// The negotiated crypto type (C++ `MSEHandshake::CRYPTO_TYPE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoType {
    /// C++ `CRYPTO_NONE`.
    None,
    /// C++ `CRYPTO_PLAIN_TEXT` (0x01).
    PlainText,
    /// C++ `CRYPTO_ARC4` (0x02).
    Arc4,
}

impl CryptoType {
    fn bit(self) -> u8 {
        match self {
            CryptoType::None => 0,
            CryptoType::PlainText => 0x01,
            CryptoType::Arc4 => 0x02,
        }
    }
}

/// The handshake type identified from the first bytes on the wire (C++
/// `MSEHandshake::HANDSHAKE_TYPE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeType {
    /// C++ `HANDSHAKE_NOT_YET`.
    NotYet,
    /// C++ `HANDSHAKE_LEGACY`: the legacy BitTorrent handshake.
    Legacy,
    /// C++ `HANDSHAKE_ENCRYPTED`: may be an encrypted BitTorrent handshake.
    Encrypted,
}

/// Errors raised during the MSE handshake (C++ `DL_ABORT_EX` /
/// `RecovableException`).
#[derive(Debug)]
pub enum MseError {
    /// Diffie-Hellman failure.
    Dh(DhError),
    /// Socket I/O failure.
    Socket(String),
    /// C++ `EX_EOF_FROM_PEER`.
    EofFromPeer,
    /// The VC marker did not decrypt to the all-zero VC.
    InvalidVc(String),
    /// The req1 hash marker did not verify.
    InvalidReq1Hash,
    /// None of the candidate download contexts matched the received
    /// `HASH('req2', SKEY) xor HASH('req3', S)`.
    UnknownInfoHash,
    /// The peer provided no supported crypto type.
    NoSupportedCryptoTypeProvided,
    /// The peer selected no supported crypto type.
    NoSupportedCryptoTypeSelected,
    /// A pad length exceeded `MAX_PAD_LENGTH`.
    TooLargePadLength(String),
    /// The IA length exceeded `BtHandshakeMessage::MESSAGE_LENGTH`.
    TooLargeIaLength(u16),
    /// The VC marker was not found within the synchronization limit.
    FailedToFindVcMarker,
    /// The req1 hash marker was not found within the synchronization limit.
    FailedToFindHashMarker,
    /// The info hash passed to [`MseHandshake::init_cipher`] was not 20 bytes.
    InfoHashLengthInvalid(usize),
}

impl fmt::Display for MseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MseError::Dh(e) => write!(f, "DH error: {}", e),
            MseError::Socket(e) => write!(f, "socket error: {}", e),
            MseError::EofFromPeer => write!(f, "Got EOF from peer."),
            MseError::InvalidVc(hex) => write!(f, "Invalid VC: {}", hex),
            MseError::InvalidReq1Hash => write!(f, "Invalid req1 hash found."),
            MseError::UnknownInfoHash => write!(f, "Unknown info hash."),
            MseError::NoSupportedCryptoTypeProvided => {
                write!(f, "No supported crypto type provided.")
            }
            MseError::NoSupportedCryptoTypeSelected => {
                write!(f, "No supported crypto type selected.")
            }
            MseError::TooLargePadLength(name) => {
                write!(f, "Too large {} length.", name)
            }
            MseError::TooLargeIaLength(len) => {
                write!(f, "Too large IA length length: {}", len)
            }
            MseError::FailedToFindVcMarker => write!(f, "Failed to find VC marker."),
            MseError::FailedToFindHashMarker => write!(f, "Failed to find hash marker."),
            MseError::InfoHashLengthInvalid(len) => {
                write!(f, "Info hash must be {} bytes, got {}", INFO_HASH_LENGTH, len)
            }
        }
    }
}

impl std::error::Error for MseError {}

impl From<DhError> for MseError {
    fn from(e: DhError) -> Self {
        MseError::Dh(e)
    }
}

impl From<String> for MseError {
    fn from(e: String) -> Self {
        MseError::Socket(e)
    }
}

/// SHA-1 of `data` through a reset [`MessageDigest`] (C++
/// `message_digest::digest(md, len, sha1_, data, len)`).
fn sha1_digest(sha1: &mut MessageDigest, data: &[u8]) -> Vec<u8> {
    sha1.reset();
    sha1.update(data);
    sha1.digest()
}

/// Discard the first `len` bytes of ARC4 output (C++ `initCipher`: the first
/// 1024 bytes of the keystream are garbage and dropped by encrypting into a
/// throwaway buffer).
fn discard_arc4_prefix(arc4: &mut Arc4Encryptor, len: usize) {
    let mut garbage = vec![0u8; len];
    arc4.encrypt_in_place(&mut garbage);
}

/// The MSE handshake state machine (C++ `MSEHandshake`).
///
/// Owns the [`SocketCore`] it handshakes over. C++ out-parameters and
/// exceptions are mapped to return values and [`MseError`].
pub struct MseHandshake {
    cuid: i64,
    socket: SocketCore,
    option: Options,
    /// Receive buffer (C++ `rbuf_` + `rbufLength_`).
    rbuf: Vec<u8>,
    /// Pending send data (C++ `socketBuffer_`).
    send_buffer: Vec<u8>,
    want_read: bool,
    negotiated_crypto_type: CryptoType,
    dh: Option<DhKeyExchange>,
    encryptor: Option<Arc4Encryptor>,
    decryptor: Option<Arc4Encryptor>,
    info_hash: [u8; INFO_HASH_LENGTH],
    secret: Vec<u8>,
    initiator: bool,
    initiator_vc_marker: [u8; VC_LENGTH],
    marker_index: usize,
    pad_length: u16,
    ia_length: u16,
    ia: Vec<u8>,
    sha1: MessageDigest,
}

impl MseHandshake {
    /// Creates a new handshake over `socket` (C++
    /// `MSEHandshake(cuid, socket, option)`).
    pub fn new(cuid: i64, socket: SocketCore, option: Options) -> Self {
        MseHandshake {
            cuid,
            socket,
            option,
            rbuf: Vec::new(),
            send_buffer: Vec::new(),
            want_read: false,
            negotiated_crypto_type: CryptoType::None,
            dh: None,
            encryptor: None,
            decryptor: None,
            info_hash: [0u8; INFO_HASH_LENGTH],
            secret: Vec::new(),
            initiator: true,
            initiator_vc_marker: [0u8; VC_LENGTH],
            marker_index: 0,
            pad_length: 0,
            ia_length: 0,
            ia: Vec::new(),
            sha1: MessageDigest::sha1(),
        }
    }

    /// Identifies the handshake type from the bytes buffered so far (C++
    /// `identifyHandshakeType`).
    pub fn identify_handshake_type(&mut self) -> HandshakeType {
        if self.rbuf.len() < 20 {
            self.want_read = true;
            return HandshakeType::NotYet;
        }
        if self.rbuf[0] == BtHandshakeMessage::PSTR_LENGTH as u8
            && self.rbuf[1..1 + BtHandshakeMessage::PSTR_LENGTH]
                == BtHandshakeMessage::BT_PSTR[..]
        {
            return HandshakeType::Legacy;
        }
        HandshakeType::Encrypted
    }

    /// Initializes the DH key exchange and records whether this end is the
    /// initiator (C++ `initEncryptionFacility`).
    pub fn init_encryption_facility(&mut self, initiator: bool) -> Result<(), MseError> {
        let mut dh = DhKeyExchange::new();
        dh.init(PRIME, PRIME_BITS, GENERATOR, 160)?;
        dh.generate_public_key();
        self.dh = Some(dh);
        self.initiator = initiator;
        Ok(())
    }

    /// Reads data from the socket into the receive buffer. If EOF is reached,
    /// returns [`MseError::EofFromPeer`] (C++ `read`, which throws
    /// `EX_EOF_FROM_PEER`).
    pub fn read(&mut self) -> Result<(), MseError> {
        if self.rbuf.len() >= MAX_BUFFER_LENGTH {
            // C++ asserts !wantRead_ here; the buffer is simply full.
            return Ok(());
        }
        let len = MAX_BUFFER_LENGTH - self.rbuf.len();
        let mut buf = vec![0u8; len];
        let n = self.socket.read_data(&mut buf)?;
        if n == 0 {
            // In blocking mode read_data returns 0 only at EOF.
            return Err(MseError::EofFromPeer);
        }
        self.rbuf.extend_from_slice(&buf[..n]);
        self.want_read = false;
        Ok(())
    }

    /// Sends the pending data in the send buffer. Returns true if all data
    /// is sent (C++ `send`).
    pub fn send(&mut self) -> Result<bool, MseError> {
        if self.send_buffer.is_empty() {
            return Ok(true);
        }
        let data = std::mem::take(&mut self.send_buffer);
        // write_data writes the whole buffer or fails, so the send buffer is
        // empty afterwards. (C++ SocketBuffer may keep a remainder on
        // EWOULDBLOCK in non-blocking mode; not exercised here.)
        self.socket.write_data(&data)?;
        Ok(true)
    }

    /// Returns true when there is pending data to send (C++ `getWantWrite`).
    pub fn get_want_write(&self) -> bool {
        !self.send_buffer.is_empty()
    }

    /// C++ `getWantRead`.
    pub fn get_want_read(&self) -> bool {
        self.want_read
    }

    /// C++ `setWantRead`.
    pub fn set_want_read(&mut self, want_read: bool) {
        self.want_read = want_read;
    }

    /// Pushes the DH public key plus a random pad onto the send buffer (C++
    /// `sendPublicKey`).
    pub fn send_public_key(&mut self) -> Result<(), MseError> {
        let dh = self
            .dh
            .as_ref()
            .ok_or_else(|| DhError::InternalError("init_encryption_facility not called".into()))?;
        let mut buf = dh.get_public_key(KEY_LENGTH)?;
        let pad_length = rand::thread_rng().gen_range(0..=MAX_PAD_LENGTH);
        let mut nonce = vec![0u8; pad_length];
        rand::thread_rng().fill_bytes(&mut nonce);
        buf.extend_from_slice(&nonce);
        self.send_buffer.extend_from_slice(&buf);
        Ok(())
    }

    /// Consumes the peer's public key from the receive buffer and computes
    /// the shared secret (C++ `receivePublicKey`).
    pub fn receive_public_key(&mut self) -> Result<bool, MseError> {
        if self.rbuf.len() < KEY_LENGTH {
            self.want_read = true;
            return Ok(false);
        }
        let secret = {
            let dh = self
                .dh
                .as_ref()
                .ok_or_else(|| DhError::InternalError("init_encryption_facility not called".into()))?;
            dh.compute_secret(KEY_LENGTH, &self.rbuf[..KEY_LENGTH])?
        };
        self.secret = secret;
        // shift buffer
        self.shift_buffer(KEY_LENGTH);
        Ok(true)
    }

    /// Derives the ARC4 cipher keys from the shared secret and the info hash
    /// and initializes the encryptor/decryptor (C++ `initCipher`).
    pub fn init_cipher(&mut self, info_hash: &[u8]) -> Result<(), MseError> {
        if info_hash.len() != INFO_HASH_LENGTH {
            return Err(MseError::InfoHashLengthInvalid(info_hash.len()));
        }
        self.info_hash.copy_from_slice(info_hash);
        // Initialize cipher: s = "keyA"/"keyB" + secret + info hash.
        let mut s = Vec::with_capacity(4 + KEY_LENGTH + INFO_HASH_LENGTH);
        s.extend_from_slice(if self.initiator { b"keyA" } else { b"keyB" });
        s.extend_from_slice(&self.secret);
        s.extend_from_slice(info_hash);

        let local_cipher_key = sha1_digest(&mut self.sha1, &s);
        let mut encryptor = Arc4Encryptor::new();
        encryptor.init(&local_cipher_key);
        // discard first 1024 bytes of ARC4 output.
        discard_arc4_prefix(&mut encryptor, 1024);
        self.encryptor = Some(encryptor);

        let mut s = Vec::with_capacity(4 + KEY_LENGTH + INFO_HASH_LENGTH);
        s.extend_from_slice(if self.initiator { b"keyB" } else { b"keyA" });
        s.extend_from_slice(&self.secret);
        s.extend_from_slice(info_hash);

        let peer_cipher_key = sha1_digest(&mut self.sha1, &s);
        let mut decryptor = Arc4Encryptor::new();
        decryptor.init(&peer_cipher_key);
        // discard first 1024 bytes ARC4 output.
        discard_arc4_prefix(&mut decryptor, 1024);
        self.decryptor = Some(decryptor);

        if self.initiator {
            let mut enc = Arc4Encryptor::new();
            enc.init(&peer_cipher_key);
            // discard first 1024 bytes ARC4 output.
            discard_arc4_prefix(&mut enc, 1024);
            // The VC marker is the peer keystream applied to the all-zero VC.
            let vc = [0u8; VC_LENGTH];
            let mut marker = [0u8; VC_LENGTH];
            enc.encrypt(VC_LENGTH, &mut marker, &vc);
            self.initiator_vc_marker = marker;
        }
        Ok(())
    }

    /// Encrypts `data` with the encryptor and queues it for sending (C++
    /// `encryptAndSendData`).
    fn encrypt_and_send_data(&mut self, mut data: Vec<u8>) -> Result<(), MseError> {
        let encryptor = self
            .encryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let input = data.clone();
        encryptor.encrypt(data.len(), &mut data, &input);
        self.send_buffer.extend_from_slice(&data);
        Ok(())
    }

    /// `HASH('req1', S)` (C++ `createReq1Hash`).
    fn create_req1_hash(&self) -> Vec<u8> {
        let mut buffer = Vec::with_capacity(4 + KEY_LENGTH);
        buffer.extend_from_slice(b"req1");
        buffer.extend_from_slice(&self.secret);
        // C++ reuses the member digest with reset(); a fresh SHA-1 instance
        // is in the same state as a reset one (MessageDigest is not Clone).
        sha1_digest(&mut MessageDigest::sha1(), &buffer)
    }

    /// `HASH('req2', SKEY) xor HASH('req3', S)` (C++ `createReq23Hash`).
    fn create_req23_hash(&self, info_hash: &[u8]) -> Vec<u8> {
        let mut x = Vec::with_capacity(4 + INFO_HASH_LENGTH);
        x.extend_from_slice(b"req2");
        x.extend_from_slice(info_hash);
        let xh = sha1_digest(&mut MessageDigest::sha1(), &x);

        let mut y = Vec::with_capacity(4 + KEY_LENGTH);
        y.extend_from_slice(b"req3");
        y.extend_from_slice(&self.secret);
        let yh = sha1_digest(&mut MessageDigest::sha1(), &y);

        let mut md = vec![0u8; xh.len()];
        for i in 0..md.len() {
            md[i] = xh[i] ^ yh[i];
        }
        md
    }

    /// Decrypts a big-endian 16-bit length (C++ `decodeLength16`).
    fn decode_length16(&mut self, buffer: &[u8]) -> Result<u16, MseError> {
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let mut be = [0u8; 2];
        decryptor.encrypt(2, &mut be, &buffer[..2]);
        Ok(u16::from_be_bytes(be))
    }

    /// Sends the initiator's step2: req1 hash, req2/req3 hash, then the
    /// encrypted VC + crypto_provide + len(padC) + padC + len(IA) (C++
    /// `sendInitiatorStep2`).
    pub fn send_initiator_step2(&mut self) -> Result<(), MseError> {
        // The two hashes are pushed in plain text.
        let md = self.create_req1_hash();
        self.send_buffer.extend_from_slice(&md);
        let md = self.create_req23_hash(&self.info_hash);
        self.send_buffer.extend_from_slice(&md);
        // buffer is filled in this order:
        //   VC(VC_LENGTH bytes),
        //   crypto_provide(CRYPTO_BITFIELD_LENGTH bytes),
        //   len(padC)(2 bytes),
        //   padC(len(padC) bytes <= MAX_PAD_LENGTH),
        //   len(IA)(2 bytes)
        let mut buffer = vec![0u8; VC_LENGTH + CRYPTO_BITFIELD_LENGTH + 2 + MAX_PAD_LENGTH + 2];
        let mut ptr = VC_LENGTH;
        // crypto_provide
        let force_encryption = self.option.get_as_bool(PREF_BT_FORCE_ENCRYPTION);
        if !force_encryption && self.option.get_str(PREF_BT_MIN_CRYPTO_LEVEL) == V_PLAIN {
            buffer[ptr + 3] = CryptoType::PlainText.bit();
        }
        buffer[ptr + 3] |= CryptoType::Arc4.bit();
        ptr += CRYPTO_BITFIELD_LENGTH;
        // len(padC)
        let pad_c_length = rand::thread_rng().gen_range(0..=MAX_PAD_LENGTH) as u16;
        buffer[ptr..ptr + 2].copy_from_slice(&pad_c_length.to_be_bytes());
        ptr += 2;
        // padC (all zeroed)
        ptr += pad_c_length as usize;
        // len(IA): currently, IA is zero-length.
        let ia_length: u16 = 0;
        buffer[ptr..ptr + 2].copy_from_slice(&ia_length.to_be_bytes());
        ptr += 2;
        buffer.truncate(ptr);
        self.encrypt_and_send_data(buffer)
    }

    /// Reads until the end of the VC marker sent by the initiator is reached
    /// (C++ `findInitiatorVCMarker`).
    pub fn find_initiator_vc_marker(&mut self) -> Result<bool, MseError> {
        // 616 is synchronization point of initiator: find vc.
        if let Some(pos) =
            self.rbuf
                .windows(VC_LENGTH)
                .position(|w| w == &self.initiator_vc_marker[..])
        {
            self.marker_index = pos;
            self.verify_vc()?;
            // shift rbuf
            self.shift_buffer(self.marker_index + VC_LENGTH);
            return Ok(true);
        }
        if INITIATOR_SYNC_LIMIT - KEY_LENGTH <= self.rbuf.len() {
            Err(MseError::FailedToFindVcMarker)
        } else {
            self.want_read = true;
            Ok(false)
        }
    }

    /// Decrypts and verifies the crypto_select byte and the PadD length
    /// (C++ `receiveInitiatorCryptoSelectAndPadDLength`).
    pub fn receive_initiator_crypto_select_and_pad_d_length(&mut self) -> Result<bool, MseError> {
        if CRYPTO_BITFIELD_LENGTH + 2 /* PadD length*/ > self.rbuf.len() {
            self.want_read = true;
            return Ok(false);
        }
        // verifyCryptoSelect
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let head: Vec<u8> = self.rbuf[..CRYPTO_BITFIELD_LENGTH].to_vec();
        decryptor.encrypt(CRYPTO_BITFIELD_LENGTH, &mut self.rbuf[..CRYPTO_BITFIELD_LENGTH], &head);
        let select = self.rbuf[3];
        let force_encryption = self.option.get_as_bool(PREF_BT_FORCE_ENCRYPTION);
        // NOTE: C++ uses two independent `if`s here (unlike the receiver
        // path's if/else-if), so ARC4 wins when both bits are present.
        if select & CryptoType::PlainText.bit() != 0
            && !force_encryption
            && self.option.get_str(PREF_BT_MIN_CRYPTO_LEVEL) == V_PLAIN
        {
            self.negotiated_crypto_type = CryptoType::PlainText;
        }
        if select & CryptoType::Arc4.bit() != 0 {
            self.negotiated_crypto_type = CryptoType::Arc4;
        }
        if self.negotiated_crypto_type == CryptoType::None {
            return Err(MseError::NoSupportedCryptoTypeSelected);
        }
        // padD length
        // Copy the two bytes out first: verify_pad_length takes &mut self, so
        // passing a slice of self.rbuf directly would conflict.
        let pad_d_len: [u8; 2] = self.rbuf[CRYPTO_BITFIELD_LENGTH..CRYPTO_BITFIELD_LENGTH + 2]
            .try_into()
            .expect("rbuf holds the crypto select field plus PadD length");
        let pad_length = self.verify_pad_length(&pad_d_len, "PadD")?;
        self.pad_length = pad_length;
        // shift rbuf
        self.shift_buffer(CRYPTO_BITFIELD_LENGTH + 2 /* PadD length*/);
        Ok(true)
    }

    /// Decrypts and consumes the pad (C++ `receivePad`).
    pub fn receive_pad(&mut self) -> Result<bool, MseError> {
        if self.pad_length as usize > self.rbuf.len() {
            self.want_read = true;
            return Ok(false);
        }
        if self.pad_length == 0 {
            return Ok(true);
        }
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let len = self.pad_length as usize;
        let head: Vec<u8> = self.rbuf[..len].to_vec();
        decryptor.encrypt(len, &mut self.rbuf[..len], &head);
        // shift rbuf_
        self.shift_buffer(len);
        Ok(true)
    }

    /// Reads until the `HASH('req1', S)` marker sent by the initiator is
    /// found (C++ `findReceiverHashMarker`).
    pub fn find_receiver_hash_marker(&mut self) -> Result<bool, MseError> {
        // 628 is synchronization limit of receiver.
        // find hash('req1', S), S is secret_.
        let md = self.create_req1_hash();
        if let Some(pos) = self.rbuf.windows(md.len()).position(|w| w == &md[..]) {
            self.marker_index = pos;
            self.verify_req1_hash()?;
            // shift rbuf_
            self.shift_buffer(self.marker_index + md.len());
            return Ok(true);
        }
        if RECEIVER_SYNC_LIMIT - KEY_LENGTH <= self.rbuf.len() {
            Err(MseError::FailedToFindHashMarker)
        } else {
            self.want_read = true;
            Ok(false)
        }
    }

    /// Resolves the info hash against `contexts`, initializes the cipher and
    /// verifies the VC, crypto_provide and PadC length (C++
    /// `receiveReceiverHashAndPadCLength`).
    pub fn receive_receiver_hash_and_pad_c_length(
        &mut self,
        contexts: &[DownloadContext],
    ) -> Result<bool, MseError> {
        if 20 + VC_LENGTH + CRYPTO_BITFIELD_LENGTH + 2 /*PadC length*/ > self.rbuf.len() {
            self.want_read = true;
            return Ok(false);
        }
        // resolve info hash: pointing to the position of
        // HASH('req2', SKEY) xor HASH('req3', S)
        let mut matched_info_hash: Option<Vec<u8>> = None;
        for ctx in contexts {
            let info_hash = match ctx.get_torrent_attrs() {
                Some(attrs) => attrs.info_hash.clone(),
                None => continue,
            };
            let md = self.create_req23_hash(&info_hash);
            if md == self.rbuf[..20] {
                matched_info_hash = Some(info_hash);
                break;
            }
        }
        let info_hash = matched_info_hash.ok_or(MseError::UnknownInfoHash)?;
        self.init_cipher(&info_hash)?;
        // decrypt VC
        self.verify_vc_at(20)?;
        // decrypt crypto_provide
        let offset = 20 + VC_LENGTH;
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let head: Vec<u8> = self.rbuf[offset..offset + CRYPTO_BITFIELD_LENGTH].to_vec();
        decryptor.encrypt(
            CRYPTO_BITFIELD_LENGTH,
            &mut self.rbuf[offset..offset + CRYPTO_BITFIELD_LENGTH],
            &head,
        );
        let provide = self.rbuf[offset + 3];
        let force_encryption = self.option.get_as_bool(PREF_BT_FORCE_ENCRYPTION);
        // TODO choose the crypto type based on the preference. For now,
        // mirror the C++ if/else-if: plaintext wins when offered and
        // allowed, ARC4 otherwise.
        if provide & CryptoType::PlainText.bit() != 0
            && !force_encryption
            && self.option.get_str(PREF_BT_MIN_CRYPTO_LEVEL) == V_PLAIN
        {
            self.negotiated_crypto_type = CryptoType::PlainText;
        } else if provide & CryptoType::Arc4.bit() != 0 {
            self.negotiated_crypto_type = CryptoType::Arc4;
        }
        if self.negotiated_crypto_type == CryptoType::None {
            return Err(MseError::NoSupportedCryptoTypeProvided);
        }
        // decrypt PadC length
        // Copy the two bytes out first: verify_pad_length takes &mut self, so
        // passing a slice of self.rbuf directly would conflict.
        let len_offset = offset + CRYPTO_BITFIELD_LENGTH;
        let pad_c_len: [u8; 2] = self.rbuf[len_offset..len_offset + 2]
            .try_into()
            .expect("rbuf holds the VC, crypto provide field and PadC length");
        let pad_length = self.verify_pad_length(&pad_c_len, "PadC")?;
        self.pad_length = pad_length;
        // shift rbuf_
        self.shift_buffer(20 + VC_LENGTH + CRYPTO_BITFIELD_LENGTH + 2 /*PadC length*/);
        Ok(true)
    }

    /// Reads the receiver's IA length (C++ `receiveReceiverIALength`).
    pub fn receive_receiver_ia_length(&mut self) -> Result<bool, MseError> {
        if 2 > self.rbuf.len() {
            self.want_read = true;
            return Ok(false);
        }
        // Copy the two bytes out first: decode_length16 takes &mut self, so
        // passing a slice of self.rbuf directly would conflict.
        let be: [u8; 2] = self.rbuf[..2]
            .try_into()
            .expect("rbuf holds at least 2 bytes");
        self.ia_length = self.decode_length16(&be)?;
        if self.ia_length > BtHandshakeMessage::MESSAGE_LENGTH as u16 {
            return Err(MseError::TooLargeIaLength(self.ia_length));
        }
        // shift rbuf_
        self.shift_buffer(2);
        Ok(true)
    }

    /// Reads the receiver's IA (C++ `receiveReceiverIA`).
    pub fn receive_receiver_ia(&mut self) -> Result<bool, MseError> {
        if self.ia_length == 0 {
            return Ok(true);
        }
        if self.ia_length as usize > self.rbuf.len() {
            self.want_read = true;
            return Ok(false);
        }
        let len = self.ia_length as usize;
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let mut ia = vec![0u8; len];
        decryptor.encrypt(len, &mut ia, &self.rbuf[..len]);
        self.ia = ia;
        // shift rbuf_
        self.shift_buffer(len);
        Ok(true)
    }

    /// Sends the receiver's step2: VC + crypto_select + len(padD) + padD,
    /// encrypted (C++ `sendReceiverStep2`).
    pub fn send_receiver_step2(&mut self) -> Result<(), MseError> {
        // buffer is filled in this order:
        //   VC(VC_LENGTH bytes),
        //   cryptoSelect(CRYPTO_BITFIELD_LENGTH bytes),
        //   len(padD)(2bytes),
        //   padD(len(padD)bytes <= MAX_PAD_LENGTH)
        let mut buffer = vec![0u8; VC_LENGTH + CRYPTO_BITFIELD_LENGTH + 2 + MAX_PAD_LENGTH];
        let mut ptr = VC_LENGTH;
        // crypto_select
        buffer[ptr + 3] = self.negotiated_crypto_type.bit();
        ptr += CRYPTO_BITFIELD_LENGTH;
        // len(padD)
        let pad_d_length = rand::thread_rng().gen_range(0..=MAX_PAD_LENGTH) as u16;
        buffer[ptr..ptr + 2].copy_from_slice(&pad_d_length.to_be_bytes());
        ptr += 2;
        // padD, all zeroed
        ptr += pad_d_length as usize;
        buffer.truncate(ptr);
        self.encrypt_and_send_data(buffer)
    }

    /// Decodes and range-checks a pad length (C++ `verifyPadLength`).
    fn verify_pad_length(&mut self, padlenbuf: &[u8], pad_name: &str) -> Result<u16, MseError> {
        let pad_length = self.decode_length16(padlenbuf)?;
        if pad_length > MAX_PAD_LENGTH as u16 {
            return Err(MseError::TooLargePadLength(pad_name.to_string()));
        }
        Ok(pad_length)
    }

    /// Decrypts the VC at [`marker_index`](self::MseHandshake::marker_index)
    /// and verifies it is all zero (C++ `verifyVC`).
    fn verify_vc(&mut self) -> Result<(), MseError> {
        self.verify_vc_at(self.marker_index)
    }

    /// Decrypts the VC at `offset` and verifies it is all zero.
    fn verify_vc_at(&mut self, offset: usize) -> Result<(), MseError> {
        let decryptor = self
            .decryptor
            .as_mut()
            .ok_or_else(|| DhError::InternalError("init_cipher not called".into()))?;
        let end = offset + VC_LENGTH;
        let head: Vec<u8> = self.rbuf[offset..end].to_vec();
        decryptor.encrypt(VC_LENGTH, &mut self.rbuf[offset..end], &head);
        if self.rbuf[offset..end].iter().all(|&b| b == 0) {
            Ok(())
        } else {
            Err(MseError::InvalidVc(hex::encode(&self.rbuf[offset..end])))
        }
    }

    /// Verifies the req1 hash at [`marker_index`](self::MseHandshake::marker_index)
    /// (C++ `verifyReq1Hash`).
    fn verify_req1_hash(&mut self) -> Result<(), MseError> {
        let md = self.create_req1_hash();
        let end = self.marker_index + md.len();
        if md == self.rbuf[self.marker_index..end] {
            Ok(())
        } else {
            Err(MseError::InvalidReq1Hash)
        }
    }

    /// Drops `offset` bytes from the front of the receive buffer (C++
    /// `shiftBuffer`).
    fn shift_buffer(&mut self, offset: usize) {
        self.rbuf.drain(..offset);
    }

    /// Returns the plain-text IA received from the peer (C++ `getIA`).
    pub fn get_ia(&self) -> &[u8] {
        &self.ia
    }

    /// Returns the length of the IA (C++ `getIALength`).
    pub fn get_ia_length(&self) -> usize {
        self.ia_length as usize
    }

    /// Returns the info hash used for this handshake (C++ `getInfoHash`).
    pub fn get_info_hash(&self) -> &[u8; INFO_HASH_LENGTH] {
        &self.info_hash
    }

    /// Returns the negotiated crypto type (C++ `getNegotiatedCryptoType`).
    pub fn get_negotiated_crypto_type(&self) -> CryptoType {
        self.negotiated_crypto_type
    }

    /// Takes ownership of the encryptor (C++ `popEncryptor`).
    pub fn pop_encryptor(&mut self) -> Option<Arc4Encryptor> {
        self.encryptor.take()
    }

    /// Takes ownership of the decryptor (C++ `popDecryptor`).
    pub fn pop_decryptor(&mut self) -> Option<Arc4Encryptor> {
        self.decryptor.take()
    }

    /// Returns the current receive buffer contents (C++ `getBuffer`).
    pub fn get_buffer(&self) -> &[u8] {
        &self.rbuf
    }

    /// Returns the current receive buffer length (C++ `getBufferLength`).
    pub fn get_buffer_length(&self) -> usize {
        self.rbuf.len()
    }
}