//! Migrated from aria2 `BtPortMessage.h` / `BtPortMessage.cc`.
//!
//! The DHT port message notifies the remote peer of the port for subsequent
//! communication for DHT.
//!
//! Message format:
//! ```text
//! len  --- 5, 4bytes
//! id   --- 9, 1byte
//! port --- port number, 2bytes
//! ```

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use crate::bittorrent::peer::Peer;
use crate::dht::node::DHTNode;
use crate::dht::routing_table::DHTRoutingTable;
use crate::dht::task_factory::DHTTaskFactory;
use crate::dht::task_queue::DHTTaskQueue;

/// BitTorrent DHT port message (id=9).
pub struct BtPortMessage {
    id: u8,
    port: u16,
    peer: Option<Rc<RefCell<Peer>>>,
    local_node: Option<Arc<DHTNode>>,
    routing_table: Option<Rc<RefCell<DHTRoutingTable>>>,
    task_queue: Option<Rc<RefCell<dyn DHTTaskQueue>>>,
    task_factory: Option<Rc<RefCell<dyn DHTTaskFactory>>>,
}

impl BtPortMessage {
    /// The message id of the DHT port message.
    pub const ID: u8 = 9;

    /// The total message length including the length prefix.
    pub const MESSAGE_LENGTH: usize = 7;

    /// Creates a new DHT port message for the given port.
    pub fn new(port: u16) -> Self {
        Self {
            id: Self::ID,
            port,
            peer: None,
            local_node: None,
            routing_table: None,
            task_queue: None,
            task_factory: None,
        }
    }

    /// Creates a DHT port message from raw data.
    ///
    /// `data` points at the message id byte and `data_length` is the number
    /// of bytes available (`data_length` must be 3). Mirrors the C++
    /// `BtPortMessage::create`.
    pub fn create(data: &[u8], data_length: usize) -> Result<Self, String> {
        if data_length != 3 {
            return Err("Length must be equal to 3".to_string());
        }
        if data[0] != Self::ID {
            return Err(format!(
                "id must be {} but {}",
                Self::ID,
                data[0]
            ));
        }
        let port = u16::from_be_bytes([data[1], data[2]]);
        Ok(Self {
            id: Self::ID,
            port,
            peer: None,
            local_node: None,
            routing_table: None,
            task_queue: None,
            task_factory: None,
        })
    }

    /// Returns the message id.
    pub fn get_id(&self) -> u8 {
        self.id
    }

    /// Returns the port number.
    pub fn get_port(&self) -> u16 {
        self.port
    }

    /// Sets the peer this message belongs to.
    ///
    /// Mirrors the C++ `setPeer(std::shared_ptr<Peer>)`.
    pub fn set_peer(&mut self, peer: Rc<RefCell<Peer>>) {
        self.peer = Some(peer);
    }

    /// Sets the local DHT node.
    ///
    /// Mirrors the C++ `setLocalNode(DHTNode* localNode)`.
    pub fn set_local_node(&mut self, local_node: Arc<DHTNode>) {
        self.local_node = Some(local_node);
    }

    /// Sets the DHT routing table.
    ///
    /// Mirrors the C++ `setRoutingTable(DHTRoutingTable* routingTable)`.
    pub fn set_routing_table(&mut self, routing_table: Rc<RefCell<DHTRoutingTable>>) {
        self.routing_table = Some(routing_table);
    }

    /// Sets the DHT task queue.
    ///
    /// Mirrors the C++ `setTaskQueue(DHTTaskQueue* taskQueue)`.
    pub fn set_task_queue(&mut self, task_queue: Rc<RefCell<dyn DHTTaskQueue>>) {
        self.task_queue = Some(task_queue);
    }

    /// Sets the DHT task factory.
    ///
    /// Mirrors the C++ `setTaskFactory(DHTTaskFactory* taskFactory)`.
    pub fn set_task_factory(&mut self, task_factory: Rc<RefCell<dyn DHTTaskFactory>>) {
        self.task_factory = Some(task_factory);
    }

    /// Handles the received DHT port message.
    ///
    /// Mirrors the C++ `doReceivedAction`: enqueues a ping task for the
    /// remote node, and a node lookup task (bootstrap) when the routing
    /// table has too few buckets. Port 0 is ignored.
    pub fn do_received_action(&mut self) -> Result<(), String> {
        if let (Some(task_factory), Some(task_queue)) = (&self.task_factory, &self.task_queue) {
            if self.port == 0 {
                // Ignored port 0.
                return Ok(());
            }
            // node id is random at this point. When ping reply received, new
            // DHTNode instance created with proper node ID and is added to a
            // routing table.
            let mut node = DHTNode::new();
            if let Some(peer) = &self.peer {
                node.set_ip_address(peer.borrow().get_ip());
            }
            node.set_port(self.port);
            if let Some(task) = task_factory.borrow().create_ping_task(Arc::new(node), 1) {
                task_queue.borrow_mut().enqueue(task);
            }
            let too_few_buckets = self
                .routing_table
                .as_ref()
                .map_or(false, |rt| rt.borrow().get_num_bucket() == 1);
            if too_few_buckets {
                // initiate bootstrap
                if let Some(local_node) = &self.local_node {
                    if let Some(task) =
                        task_factory.borrow().create_node_lookup_task(local_node.get_id())
                    {
                        task_queue.borrow_mut().enqueue(task);
                    }
                }
            }
        }
        Ok(())
    }

    /// Serializes this message into the raw wire format.
    pub fn create_message(&self) -> Vec<u8> {
        let mut msg = vec![0u8; Self::MESSAGE_LENGTH];
        msg[0..4].copy_from_slice(&3u32.to_be_bytes());
        msg[4] = Self::ID;
        msg[5..7].copy_from_slice(&self.port.to_be_bytes());
        msg
    }
}

impl fmt::Display for BtPortMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "port port={}", self.port)
    }
}