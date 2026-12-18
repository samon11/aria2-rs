// Migrated from aria2 test/BtPortMessageTest.cc
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use aria2_rs::bittorrent::bt_port_message::BtPortMessage;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::node::DHTNode;
use aria2_rs::dht::routing_table::DHTRoutingTable;
use aria2_rs::dht::task::MockDHTTask;
use aria2_rs::dht::task::DHTTask;
use aria2_rs::dht::task_factory::DHTTaskFactory;
use aria2_rs::dht::task_queue::DHTTaskQueue;

/// Shared state of the port-message task queue mock.
#[derive(Default)]
struct PortTaskQueueState {
    enqueue_count: usize,
}

/// Mirrors the C++ `MockDHTTaskQueue`: counts the enqueued tasks.
struct MockPortTaskQueue {
    state: Rc<RefCell<PortTaskQueueState>>,
}

impl DHTTaskQueue for MockPortTaskQueue {
    fn enqueue(&mut self, _task: Box<dyn DHTTask>) {
        self.state.borrow_mut().enqueue_count += 1;
    }
}

/// Shared state of the port-message task factory mock.
#[derive(Default)]
struct PortTaskFactoryState {
    ping_nodes: Vec<Arc<DHTNode>>,
    node_lookup_ids: Vec<[u8; DHT_ID_LENGTH]>,
}

/// Mirrors the C++ `MockDHTTaskFactory2`: records the ping node and the
/// node lookup target ID (the Rust [`DHTTask`] trait cannot expose them).
struct MockPortTaskFactory {
    state: Rc<RefCell<PortTaskFactoryState>>,
}

impl DHTTaskFactory for MockPortTaskFactory {
    fn create_ping_task(
        &self,
        remote_node: Arc<DHTNode>,
        _num_retry: i32,
    ) -> Option<Box<dyn DHTTask>> {
        self.state.borrow_mut().ping_nodes.push(remote_node);
        Some(Box::new(MockDHTTask::new()))
    }

    fn create_node_lookup_task(
        &self,
        target_id: &[u8; DHT_ID_LENGTH],
    ) -> Option<Box<dyn DHTTask>> {
        self.state.borrow_mut().node_lookup_ids.push(*target_id);
        Some(Box::new(MockDHTTask::new()))
    }
}

#[test]
fn test_create() {
    let mut msg = [0u8; 7];
    helper::create_peer_message_string(&mut msg, 3, 9);
    helper::set_short_int_param(&mut msg, 5, 12345);
    let pm = BtPortMessage::create(&msg[4..], 3).unwrap();
    assert_eq!(pm.get_id(), 9);
    assert_eq!(pm.get_port(), 12345);

    // case: payload size is wrong
    let result = {
        let mut msg = [0u8; 8];
        helper::create_peer_message_string(&mut msg, 4, 9);
        BtPortMessage::create(&msg[4..], 4)
    };
    assert!(result.is_err());

    // case: id is wrong
    let result = {
        let mut msg = [0u8; 7];
        helper::create_peer_message_string(&mut msg, 3, 10);
        BtPortMessage::create(&msg[4..], 3)
    };
    assert!(result.is_err());
}

#[test]
fn test_to_string() {
    let msg = BtPortMessage::new(1);
    assert_eq!(msg.to_string(), "port port=1");
}

#[test]
fn test_create_message() {
    let msg = BtPortMessage::new(6881);
    let mut data = [0u8; 7];
    helper::create_peer_message_string(&mut data, 3, 9);
    helper::set_short_int_param(&mut data, 5, 6881);
    let rawmsg = msg.create_message();
    assert_eq!(rawmsg.len(), 7);
    assert_eq!(&rawmsg[..], &data[..]);
}

#[test]
fn test_do_received_action() {
    let local_id = [0u8; DHT_ID_LENGTH];
    let local_node = Arc::new(DHTNode::new_with_id(local_id));

    // 9 nodes to create at least 2 buckets.
    let mut routing_table = DHTRoutingTable::new(Arc::clone(&local_node));
    for i in 0..9 {
        let mut id = [0u8; DHT_ID_LENGTH];
        id[DHT_ID_LENGTH - 1] = (i + 1) as u8;
        assert!(routing_table.add_node(Arc::new(DHTNode::new_with_id(id))));
    }

    let peer = Rc::new(RefCell::new(Peer::new("192.168.0.1", 6881)));
    let queue_state = Rc::new(RefCell::new(PortTaskQueueState::default()));
    let task_queue: Rc<RefCell<dyn DHTTaskQueue>> = Rc::new(RefCell::new(MockPortTaskQueue {
        state: Rc::clone(&queue_state),
    }));
    let factory_state = Rc::new(RefCell::new(PortTaskFactoryState::default()));
    let task_factory: Rc<RefCell<dyn DHTTaskFactory>> =
        Rc::new(RefCell::new(MockPortTaskFactory {
            state: Rc::clone(&factory_state),
        }));

    let mut msg = BtPortMessage::new(6881);
    msg.set_local_node(Arc::clone(&local_node));
    msg.set_routing_table(Rc::new(RefCell::new(routing_table)));
    msg.set_task_queue(task_queue);
    msg.set_task_factory(task_factory);
    msg.set_peer(peer);

    msg.do_received_action().unwrap();

    // The routing table has at least 2 buckets, so only the ping task is
    // enqueued (no bootstrap node lookup).
    assert_eq!(queue_state.borrow().enqueue_count, 1);
    assert_eq!(factory_state.borrow().ping_nodes.len(), 1);
    let node = &factory_state.borrow().ping_nodes[0];
    assert_eq!(node.get_ip_address(), "192.168.0.1");
    assert_eq!(node.get_port(), 6881);
}

#[test]
fn test_do_received_action_bootstrap() {
    let mut local_id = [0u8; DHT_ID_LENGTH];
    local_id[0] = 0xff;
    let local_node = Arc::new(DHTNode::new_with_id(local_id));
    let routing_table = DHTRoutingTable::new(Arc::clone(&local_node)); // no nodes, 1 bucket

    let peer = Rc::new(RefCell::new(Peer::new("192.168.0.1", 6881)));
    let queue_state = Rc::new(RefCell::new(PortTaskQueueState::default()));
    let task_queue: Rc<RefCell<dyn DHTTaskQueue>> = Rc::new(RefCell::new(MockPortTaskQueue {
        state: Rc::clone(&queue_state),
    }));
    let factory_state = Rc::new(RefCell::new(PortTaskFactoryState::default()));
    let task_factory: Rc<RefCell<dyn DHTTaskFactory>> =
        Rc::new(RefCell::new(MockPortTaskFactory {
            state: Rc::clone(&factory_state),
        }));

    let mut msg = BtPortMessage::new(6881);
    msg.set_local_node(Arc::clone(&local_node));
    msg.set_routing_table(Rc::new(RefCell::new(routing_table)));
    msg.set_task_queue(task_queue);
    msg.set_task_factory(task_factory);
    msg.set_peer(peer);

    msg.do_received_action().unwrap();

    // Too few buckets: ping task plus the bootstrap node lookup task.
    assert_eq!(queue_state.borrow().enqueue_count, 2);
    let node = &factory_state.borrow().ping_nodes[0];
    assert_eq!(node.get_ip_address(), "192.168.0.1");
    assert_eq!(node.get_port(), 6881);
    assert_eq!(factory_state.borrow().node_lookup_ids.len(), 1);
    assert_eq!(factory_state.borrow().node_lookup_ids[0], local_id);
}