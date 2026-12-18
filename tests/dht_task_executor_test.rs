// Migrated from aria2 test/DHTTaskExecutorTest.cc
//
// Tests DHTTaskExecutor: bounded concurrency, queue draining, and finished
// task reclamation.
//
// The C++ test holds shared_ptr<MockDHTTask> and flips `finished_` after the
// task is already owned by the executor. The Rust executor owns
// Box<dyn DHTTask>, so this test wraps each task's `finished` flag in a
// shared Arc<AtomicBool>: the executor sees a task through its trait object,
// while the test flips the same flag through the Arc.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use aria2_rs::dht::task::DHTTask;
use aria2_rs::dht::task_executor::DHTTaskExecutor;

/// A DHTTask whose finished state is externally mutable via the shared flag.
struct SharedTask {
    finished: Arc<AtomicBool>,
}

impl DHTTask for SharedTask {
    fn startup(&mut self) {
        // No-op, mirroring MockDHTTask::startup in C++.
    }

    fn finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTTaskExecutorTest::testUpdate.
    ///
    /// Creates a DHTTaskExecutor with concurrency limit of 2. Adds 4
    /// mock tasks, marking task[1] as finished. Asserts executing_task_size
    /// is 0 and queue_size is 4. Calls update(); asserts executing_task_size
    /// is 2 and queue_size is 1 (task[1] was already finished, so 2 tasks
    /// start executing, 1 remains in queue). Marks tasks[0], [2], [3] as
    /// finished. Calls update() again; asserts executing_task_size is 0
    /// and queue_size is 0.
    #[test]
    fn test_update() {
        let mut executor = DHTTaskExecutor::new(2);

        // Four shared task flags; task[1] starts out finished.
        let flags: Vec<Arc<AtomicBool>> = (0..4)
            .map(|_| Arc::new(AtomicBool::new(false)))
            .collect();
        flags[1].store(true, Ordering::SeqCst);

        for flag in &flags {
            executor.add_task(Box::new(SharedTask {
                finished: flag.clone(),
            }));
        }

        assert_eq!(executor.get_executing_task_size(), 0);
        assert_eq!(executor.get_queue_size(), 4);

        executor.update();
        assert_eq!(executor.get_executing_task_size(), 2);
        assert_eq!(executor.get_queue_size(), 1);

        flags[0].store(true, Ordering::SeqCst);
        flags[2].store(true, Ordering::SeqCst);
        flags[3].store(true, Ordering::SeqCst);
        executor.update();
        assert_eq!(executor.get_executing_task_size(), 0);
        assert_eq!(executor.get_queue_size(), 0);
    }
}