// DHT Task Executor - migrated from aria2 DHTTaskExecutor.h/.cc

use std::collections::VecDeque;

use crate::dht::task::DHTTask;

/// Executes DHT tasks with a bounded concurrency.
///
/// Mirrors the C++ `DHTTaskExecutor`: `update` first drops finished tasks
/// from the executing set, then starts queued tasks while the number of
/// executing tasks is below the concurrency limit. A task that is already
/// finished right after `startup` does not occupy a slot.
pub struct DHTTaskExecutor {
    num_concurrent: usize,
    queue: VecDeque<Box<dyn DHTTask>>,
    exec_tasks: Vec<Box<dyn DHTTask>>,
}

impl DHTTaskExecutor {
    /// Create a new task executor with the given concurrency limit.
    pub fn new(num_concurrent: usize) -> Self {
        DHTTaskExecutor {
            num_concurrent,
            queue: VecDeque::new(),
            exec_tasks: Vec::new(),
        }
    }

    /// Add a task to the queue.
    pub fn add_task(&mut self, task: Box<dyn DHTTask>) {
        self.queue.push_back(task);
    }

    /// Advance the executor: drop finished tasks and start queued ones.
    pub fn update(&mut self) {
        self.exec_tasks.retain(|task| !task.finished());
        let mut r = self
            .num_concurrent
            .saturating_sub(self.exec_tasks.len());
        while r > 0 {
            match self.queue.pop_front() {
                Some(task) => {
                    let mut task = task;
                    task.startup();
                    if !task.finished() {
                        self.exec_tasks.push(task);
                        r -= 1;
                    }
                }
                None => break,
            }
        }
    }

    /// Get the number of currently executing tasks.
    pub fn get_executing_task_size(&self) -> usize {
        self.exec_tasks.len()
    }

    /// Get the number of queued tasks.
    pub fn get_queue_size(&self) -> usize {
        self.queue.len()
    }
}
