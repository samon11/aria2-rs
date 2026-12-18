/// BitTorrent keep-alive message (no id, length=0)
pub struct BtKeepAliveMessage {
    peer: Option<std::rc::Rc<std::cell::RefCell<super::peer::Peer>>>,
}

impl BtKeepAliveMessage {
    pub fn new() -> Self {
        Self { peer: None }
    }

    pub fn create(data: &[u8], _expected_id: u8) -> Result<Self, String> {
        if data.len() != 0 {
            return Err("Invalid payload size".to_string());
        }
        Ok(Self { peer: None })
    }

    pub fn create_message(&self) -> Vec<u8> {
        vec![0, 0, 0, 0]
    }

    pub fn get_id(&self) -> u8 {
        // C++ BtKeepAliveMessage::ID = 99 (sentinel; the wire format carries
        // no id - create_message emits 4 zero bytes like C++ createMessage).
        99
    }

    pub fn to_string_repr(&self) -> String {
        // C++ BtKeepAliveMessage::NAME
        "keep alive".to_string()
    }
}