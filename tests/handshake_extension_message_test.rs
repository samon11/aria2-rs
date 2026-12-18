// Migrated from aria2 test/HandshakeExtensionMessageTest.cc

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::ExtensionMessage;
use aria2_rs::bittorrent::extension_message_registry::{UT_METADATA, UT_PEX};
use aria2_rs::bittorrent::handshake_extension_message::{
    HandshakeDownloadContext, HandshakeExtensionMessage, HandshakePeer,
};

/// Shared mutable state for the mock peer, so the test can inspect values
/// that the [`HandshakePeer`] trait does not expose getters for (notably the
/// TCP port).
#[derive(Default)]
struct PeerState {
    port: Cell<u16>,
    extensions: RefCell<HashMap<i32, u8>>,
    seeder: Cell<bool>,
}

struct MockPeer {
    state: Rc<PeerState>,
}

impl HandshakePeer for MockPeer {
    fn set_port(&mut self, port: u16) {
        self.state.port.set(port);
    }
    fn set_extension(&mut self, key: i32, id: u8) {
        self.state.extensions.borrow_mut().insert(key, id);
    }
    fn get_extension_message_id(&self, key: i32) -> u8 {
        self.state.extensions.borrow().get(&key).copied().unwrap_or(0)
    }
    fn is_seeder(&self) -> bool {
        self.state.seeder.get()
    }
    fn set_seeder(&mut self, seeder: bool) {
        self.state.seeder.set(seeder);
    }
    fn reconfigure_session_resource(&mut self, _piece_length: u64, _total_length: u64) {}
}

/// Shared mutable state for the mock download context.
#[derive(Default)]
struct DctxState {
    metadata: RefCell<Vec<u8>>,
    metadata_size: Cell<usize>,
    piece_length: Cell<u64>,
    total_length: Cell<u64>,
    knows_total_length: Cell<bool>,
}

struct MockDownloadContext {
    state: Rc<DctxState>,
}

impl HandshakeDownloadContext for MockDownloadContext {
    fn metadata(&self) -> Vec<u8> {
        self.state.metadata.borrow().clone()
    }
    fn metadata_size(&self) -> usize {
        self.state.metadata_size.get()
    }
    fn set_metadata_size(&mut self, size: usize) {
        self.state.metadata_size.set(size);
    }
    fn set_first_file_length(&mut self, _size: usize) {}
    fn piece_length(&self) -> u64 {
        self.state.piece_length.get()
    }
    fn total_length(&self) -> u64 {
        self.state.total_length.get()
    }
    fn set_total_length(&mut self, length: u64) {
        self.state.total_length.set(length);
    }
    fn knows_total_length(&self) -> bool {
        self.state.knows_total_length.get()
    }
    fn mark_total_length_known(&mut self) {
        self.state.knows_total_length.set(true);
    }
    fn init_piece_storage(&mut self) {}
    fn enter_end_game(&mut self) {}
}

// C++ test verifies that a newly created HandshakeExtensionMessage has
// extension message ID 0 by default.
#[test]
fn test_get_extension_message_id() {
    let msg = HandshakeExtensionMessage::new();
    assert_eq!(ExtensionMessage::get_extension_message_id(&msg), 0);
}

// C++ test verifies that the extension name of a HandshakeExtensionMessage is "handshake".
#[test]
fn test_get_extension_name() {
    let msg = HandshakeExtensionMessage::new();
    assert_eq!(msg.get_extension_name(), "handshake");
}

// C++ test verifies that getPayload() produces the correct bencoded data including:
// metadata_size (1024), ut_pex (1), ut_metadata (2), tcp port (6889), client version ("aria2").
// Also verifies that metadata_size is omitted from the payload when set to 0.
#[test]
fn test_get_bencoded_data() {
    let mut msg = HandshakeExtensionMessage::new();
    msg.set_client_version("aria2");
    msg.set_tcp_port(6889);
    msg.set_extension(UT_PEX, 1);
    msg.set_extension(UT_METADATA, 2);
    msg.set_metadata_size(1024);
    let expected = "d1:md11:ut_metadatai2e6:ut_pexi1ee13:metadata_sizei1024e1:pi6889e1:v5:aria2e";
    assert_eq!(msg.get_payload_string(), expected);

    msg.set_metadata_size(0);
    assert!(!msg.get_payload_string().contains("metadata_size"));
}

// C++ test verifies that toString() produces the expected string representation:
// "handshake client=aria2, tcpPort=6889, metadataSize=1024, ut_metadata=2, ut_pex=1".
#[test]
fn test_to_string() {
    let mut msg = HandshakeExtensionMessage::new();
    msg.set_client_version("aria2");
    msg.set_tcp_port(6889);
    msg.set_extension(UT_PEX, 1);
    msg.set_extension(UT_METADATA, 2);
    msg.set_metadata_size(1024);
    assert_eq!(
        msg.to_string_repr(),
        "handshake client=aria2, tcpPort=6889, metadataSize=1024, ut_metadata=2, ut_pex=1"
    );
}

// C++ test verifies that doReceivedAction() correctly updates peer state:
// sets peer TCP port, extension message IDs for ut_pex and ut_metadata,
// marks peer as seeder when metadata is available, and updates DownloadContext
// with metadata size. Also verifies that peer is NOT marked as seeder when
// attrs->metadata is not empty.
#[test]
fn test_do_received_action() {
    let peer_state = Rc::new(PeerState::default());
    let dctx_state = Rc::new(DctxState {
        piece_length: Cell::new(16 * 1024),
        ..Default::default()
    });
    let peer: Rc<RefCell<dyn HandshakePeer>> =
        Rc::new(RefCell::new(MockPeer {
            state: Rc::clone(&peer_state),
        }));
    let dctx: Rc<RefCell<dyn HandshakeDownloadContext>> =
        Rc::new(RefCell::new(MockDownloadContext {
            state: Rc::clone(&dctx_state),
        }));

    let mut msg = HandshakeExtensionMessage::new();
    msg.set_client_version("aria2");
    msg.set_tcp_port(6889);
    msg.set_extension(UT_PEX, 1);
    msg.set_extension(UT_METADATA, 3);
    msg.set_metadata_size(1024);
    msg.set_peer(Rc::clone(&peer));
    msg.set_download_context(Rc::clone(&dctx));

    msg.do_received_action().expect("do_received_action");

    assert_eq!(peer_state.port.get(), 6889);
    assert_eq!(peer_state.extensions.borrow().get(&UT_PEX).copied(), Some(1));
    assert_eq!(
        peer_state.extensions.borrow().get(&UT_METADATA).copied(),
        Some(3)
    );
    assert!(peer_state.seeder.get());
    assert_eq!(dctx_state.metadata_size.get(), 1024);
    assert_eq!(dctx_state.total_length.get(), 1024);
    assert!(dctx_state.knows_total_length.get());

    // See Peer is not marked as seeder if !attrs->metadata.empty().
    // Model peer->allocateSessionResource(1_k, 1_m) re-initializing the
    // session resource (clearing the seeder state set by the first handshake).
    peer_state.seeder.set(false);
    *dctx_state.metadata.borrow_mut() = vec![b'0'; 1024];
    msg.do_received_action().expect("do_received_action with metadata");
    assert!(!peer_state.seeder.get());
}

// C++ test verifies that HandshakeExtensionMessage::create() correctly parses
// bencoded handshake payload and extracts client version ("aria2"), TCP port (6881),
// extension message ID for ut_pex (1), and metadata size (1024).
// Also verifies that bad payload format, malformed dencoded message, and 0-length
// data all cause exceptions.
#[test]
fn test_create() {
    // Keys are emitted in sorted order (m, metadata_size, p, v) because the
    // Rust bencode decoder enforces the BEP 3 sorted-key requirement, unlike
    // the lenient C++ decoder. The parsed values are identical to the C++ test.
    let input = "0d1:md6:ut_pexi1ee13:metadata_sizei1024e1:pi6881e1:v5:aria2ee";
    let m = HandshakeExtensionMessage::create(input.as_bytes()).expect("create should succeed");
    assert_eq!(m.get_client_version(), "aria2");
    assert_eq!(m.get_tcp_port(), 6881);
    assert_eq!(m.get_extension_message_id(UT_PEX), 1);
    assert_eq!(m.get_metadata_size(), 1024);

    // bad payload format: the body decodes to a byte string, not a dictionary.
    assert!(HandshakeExtensionMessage::create(b"011:hello world").is_err());

    // malformed dencoded message: truncated byte string.
    assert!(HandshakeExtensionMessage::create(b"011:hello").is_err());

    // 0 length data.
    assert!(HandshakeExtensionMessage::create(b"").is_err());
}

// C++ test verifies that string-encoded port numbers and extension IDs are
// rejected: when port is given as string "6881" it returns 0, and when extension
// ID is given as string "1" it returns 0.
#[test]
fn test_create_stringnum() {
    // Sorted keys (m, p, v); port and extension ID are byte strings, which the
    // parser must reject (leaving port 0 and extension ID 0).
    let input = "0d1:md6:ut_pex1:1e1:p4:68811:v5:aria2ee";
    let m = HandshakeExtensionMessage::create(input.as_bytes()).expect("create should succeed");
    assert_eq!(m.get_client_version(), "aria2");
    // port number in string is not allowed
    assert_eq!(m.get_tcp_port(), 0);
    // extension ID in string is not allowed
    assert_eq!(m.get_extension_message_id(UT_PEX), 0);
}