// DHT Task - migrated from aria2 DHTTask.h

/// Trait for DHT tasks.
///
/// Mirrors the C++ `DHTTask` interface: a task is started with `startup` and
/// reports completion through `finished`.
pub trait DHTTask {
    /// Start the task.
    fn startup(&mut self);

    /// Check if the task is finished.
    fn finished(&self) -> bool;
}

/// Mock DHT task for testing.
///
/// Mirrors the C++ `MockDHTTask`: a task with a target node ID and a
/// `finished` flag that the test controls directly.
pub struct MockDHTTask {
    pub finished: bool,
    pub target_id: [u8; crate::dht::constants::DHT_ID_LENGTH],
}

impl MockDHTTask {
    pub fn new() -> Self {
        MockDHTTask {
            finished: false,
            target_id: [0u8; crate::dht::constants::DHT_ID_LENGTH],
        }
    }

    pub fn set_target_id(&mut self, target_id: &[u8; crate::dht::constants::DHT_ID_LENGTH]) {
        self.target_id = *target_id;
    }
}

impl Default for MockDHTTask {
    fn default() -> Self {
        Self::new()
    }
}

impl DHTTask for MockDHTTask {
    fn startup(&mut self) {
        // No-op for mock
    }

    fn finished(&self) -> bool {
        self.finished
    }
}
