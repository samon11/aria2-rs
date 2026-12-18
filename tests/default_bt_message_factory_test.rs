// Migrated from aria2 test/DefaultBtMessageFactoryTest.cc
//
// C++ setup for every test:
//   - DownloadContext (default).
//   - Peer "192.168.0.1:6969" with a session resource for pieceLength 1k and
//     totalLength 1m, extended messaging enabled.
//   - MockExtensionMessageFactory.
//   - DefaultBtMessageFactory wired with the DownloadContext, Peer, and
//     extension message factory.
//
// The C++ test builds wire messages with bittorrent::createPeerMessageString;
// here the equivalent bytes are assembled directly (4-byte length prefix, id
// byte, then payload), and create_bt_message is handed the bytes starting at
// the id byte, exactly as createBtMessage(msg + 4, len - 4) does in C++.

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::{ExtensionMessage, ExtensionMessageFactory};
use aria2_rs::bittorrent::bt_extended_message::BtExtendedMessage;
use aria2_rs::bittorrent::bt_port_message::BtPortMessage;
use aria2_rs::bittorrent::default_bt_message_factory::DefaultBtMessageFactory;
use aria2_rs::bittorrent::peer::Peer;

const K: i64 = 1024;
const M: i64 = 1024 * 1024;

/// A dummy extension message; the test only checks that the enclosing
/// BtExtendedMessage is created, not the payload contents.
struct MockExtensionMessage {
    id: u8,
}

impl ExtensionMessage for MockExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.id
    }
    fn get_payload(&self) -> Vec<u8> {
        Vec::new()
    }
    fn do_received_action(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn to_string_repr(&self) -> String {
        format!("mock extension message id={}", self.id)
    }
}

/// Mirrors MockExtensionMessageFactory: wraps the payload after the extension
/// message id byte.
struct MockExtensionMessageFactory;

impl ExtensionMessageFactory for MockExtensionMessageFactory {
    fn create_message(
        &self,
        data: &[u8],
        _data_length: usize,
    ) -> Result<Box<dyn ExtensionMessage>, String> {
        let id = data.first().copied().unwrap_or(0);
        Ok(Box::new(MockExtensionMessage { id }))
    }
}

fn make_factory(peer: &Rc<RefCell<Peer>>) -> DefaultBtMessageFactory {
    let mut factory = DefaultBtMessageFactory::new();
    factory.set_peer(Rc::clone(peer));
    factory.set_extension_message_factory(Box::new(MockExtensionMessageFactory));
    factory
}

fn make_peer() -> Rc<RefCell<Peer>> {
    let mut peer = Peer::new("192.168.0.1", 6969);
    peer.allocate_session_resource(K as usize, M as usize);
    peer.set_extended_messaging_enabled(true);
    Rc::new(RefCell::new(peer))
}

/// Mirrors DefaultBtMessageFactoryTest::testCreateBtMessage_BtExtendedMessage.
#[test]
fn test_create_bt_message_bt_extended_message() {
    let peer = make_peer();
    let factory = make_factory(&peer);

    // payload:{4:name3:foo} -> 11 bytes. The frame after the 4-byte length
    // prefix is: id(20), extended message id(1), payload(11) = 13 bytes.
    let mut data = vec![BtExtendedMessage::ID, 1u8];
    data.extend_from_slice(b"4:name3:foo");
    assert_eq!(data.len(), 13);

    let m = factory
        .create_bt_message(&data, data.len())
        .expect("extended message");
    assert_eq!(m.get_id(), BtExtendedMessage::ID);

    // Disable extended messaging: creating the message must now fail.
    peer.borrow_mut().set_extended_messaging_enabled(false);
    assert!(factory.create_bt_message(&data, data.len()).is_err());
}

/// Mirrors DefaultBtMessageFactoryTest::testCreatePortMessage.
#[test]
fn test_create_port_message() {
    let peer = make_peer();
    let factory = make_factory(&peer);

    // A 7-byte frame: [len=3][id=9][port hi][port lo]. create_bt_message is
    // handed the 3 bytes starting at the id byte.
    let mut data = vec![BtPortMessage::ID, 0x1a, 0xe1]; // 6881
    let r = factory
        .create_bt_message(&data, data.len())
        .expect("port message");
    assert_eq!(r.get_id(), BtPortMessage::ID);
    assert_eq!(r.get_port(), Some(6881));

    let m = factory.create_port_message(6881);
    assert_eq!(m.get_port(), 6881);
}