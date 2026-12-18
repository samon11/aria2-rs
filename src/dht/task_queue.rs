// DHT Task Queue - migrated from aria2 DHTTaskQueue.h

use crate::dht::task::DHTTask;

/// Trait for DHT task queues.
///
/// Mirrors the C++ `DHTTaskQueue` interface. The `Send` bound was dropped
/// (tasks hold borrowed references and are single-threaded here).
pub trait DHTTaskQueue {
    /// Enqueue a task.
    fn enqueue(&mut self, task: Box<dyn DHTTask>);
}

/// Mock DHT task queue for testing.
pub struct MockDHTTaskQueue {
    pub tasks: Vec<Box<dyn DHTTask>>,
}

impl MockDHTTaskQueue {
    pub fn new() -> Self {
        MockDHTTaskQueue { tasks: Vec::new() }
    }
}

impl Default for MockDHTTaskQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl DHTTaskQueue for MockDHTTaskQueue {
    fn enqueue(&mut self, task: Box<dyn DHTTask>) {
        self.tasks.push(task);
    }
}
