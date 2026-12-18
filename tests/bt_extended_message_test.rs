// Migrated from aria2 test/BtExtendedMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bittorrent::bt_extended_message::{
    BtExtendedMessage, ExtensionMessage, ExtensionMessageFactory,
};
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::peer::Peer;

/// Mirrors the C++ `MockExtensionMessageEventCheck`.
#[derive(Default)]
struct MockExtensionMessageEventCheck {
    do_received_action_called: bool,
}

/// Mirrors the C++ `MockExtensionMessage`.
struct MockExtensionMessage {
    extension_name: String,
    extension_message_id: u8,
    data: Vec<u8>,
    evcheck: Option<Rc<RefCell<MockExtensionMessageEventCheck>>>,
}

impl MockExtensionMessage {
    fn new(
        extension_name: &str,
        extension_message_id: u8,
        data: Vec<u8>,
        evcheck: Option<Rc<RefCell<MockExtensionMessageEventCheck>>>,
    ) -> Self {
        Self {
            extension_name: extension_name.to_string(),
            extension_message_id,
            data,
            evcheck,
        }
    }
}

impl ExtensionMessage for MockExtensionMessage {
    fn get_extension_message_id(&self) -> u8 {
        self.extension_message_id
    }

    fn get_payload(&self) -> Vec<u8> {
        self.data.clone()
    }

    fn do_received_action(&mut self) -> Result<(), String> {
        if let Some(evcheck) = &self.evcheck {
            evcheck.borrow_mut().do_received_action_called = true;
        }
        Ok(())
    }

    fn to_string_repr(&self) -> String {
        self.extension_name.clone()
    }
}

/// Mirrors the C++ `MockExtensionMessageFactory`: the first byte is the
/// extension message id, the rest is the payload.
struct MockExtensionMessageFactory;

impl ExtensionMessageFactory for MockExtensionMessageFactory {
    fn create_message(
        &self,
        data: &[u8],
        data_length: usize,
    ) -> Result<Box<dyn ExtensionMessage>, String> {
        if data_length < 1 {
            return Err("Length must be greater than 0".to_string());
        }
        Ok(Box::new(MockExtensionMessage::new(
            "a2_mock",
            data[0],
            data[1..data_length].to_vec(),
            None,
        )))
    }
}

#[test]
fn test_create() {
    let mut peer = Peer::new("192.168.0.1", 6969);
    peer.allocate_session_resource(1024, 1_000_000);
    let _peer = Rc::new(RefCell::new(peer));
    let factory = MockExtensionMessageFactory;

    // payload:{4:name3:foo}->11bytes
    let payload = b"4:name3:foo";
    let mut msg = [0u8; 17]; // 6+11bytes
    helper::create_peer_message_string(&mut msg, 13, 20);
    msg[5] = 1; // Set dummy extended message ID 1
    msg[6..6 + payload.len()].copy_from_slice(payload);
    let pm = BtExtendedMessage::create(&factory, &msg[4..], 13).unwrap();
    assert_eq!(pm.get_id(), 20);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 5];
        helper::create_peer_message_string(&mut msg, 1, 20);
        BtExtendedMessage::create(&factory, &msg[4..], 1)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 6];
        helper::create_peer_message_string(&mut msg, 2, 21);
        BtExtendedMessage::create(&factory, &msg[4..], 2)
    };
    assert!(result.is_err());
}

#[test]
fn test_create_message() {
    let payload = b"4:name3:foo";
    let extended_message_id = 1u8;
    let msg = BtExtendedMessage::with_extension_message(Box::new(MockExtensionMessage::new(
        "charlie",
        extended_message_id,
        payload.to_vec(),
        None,
    )));
    let mut data = [0u8; 17];
    helper::create_peer_message_string(&mut data, 13, 20);
    data[5] = extended_message_id;
    data[6..].copy_from_slice(payload);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 17);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let evcheck = Rc::new(RefCell::new(MockExtensionMessageEventCheck::default()));
    let mut msg = BtExtendedMessage::with_extension_message(Box::new(MockExtensionMessage::new(
        "charlie",
        1,
        Vec::new(),
        Some(Rc::clone(&evcheck)),
    )));
    msg.do_received_action().unwrap();
    assert!(evcheck.borrow().do_received_action_called);
}

#[test]
fn test_to_string() {
    let payload = b"4:name3:foo";
    let extended_message_id = 1u8;
    let msg = BtExtendedMessage::with_extension_message(Box::new(MockExtensionMessage::new(
        "charlie",
        extended_message_id,
        payload.to_vec(),
        None,
    )));
    assert_eq!(msg.to_string(), "extended charlie");
}