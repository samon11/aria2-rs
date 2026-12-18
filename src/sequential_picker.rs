/// Sequential piece picker for streaming downloads
/// This is a generic queue-based picker that allows picking entries in order
pub struct SequentialPicker<T> {
    queue: Vec<T>,
    picked: Option<T>,
}

impl<T> SequentialPicker<T> {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            picked: None,
        }
    }

    /// Check if an entry is currently picked
    pub fn is_picked(&self) -> bool {
        self.picked.is_some()
    }

    /// Check if there are entries in the queue
    pub fn has_next(&self) -> bool {
        !self.queue.is_empty()
    }

    /// Get the number of entries in the queue
    pub fn count_entry_in_queue(&self) -> usize {
        self.queue.len()
    }

    /// Add an entry to the queue
    pub fn push_entry(&mut self, entry: T) {
        self.queue.push(entry);
    }

    /// Pick the next entry from the queue
    pub fn pick_next(&mut self) {
        if !self.queue.is_empty() {
            self.picked = Some(self.queue.remove(0));
        }
    }

    /// Get a reference to the currently picked entry
    pub fn get_picked_entry(&self) -> Option<&T> {
        self.picked.as_ref()
    }

    /// Drop the currently picked entry
    pub fn drop_picked_entry(&mut self) {
        self.picked = None;
    }

    /// Check if any entry in the queue matches the predicate
    pub fn is_queued_with<F>(&self, predicate: F) -> bool
    where
        F: Fn(&T) -> bool,
    {
        self.queue.iter().any(|item| predicate(item))
    }

    /// Remove an entry from the queue based on predicate
    pub fn remove_if<F>(&mut self, predicate: F)
    where
        F: Fn(&T) -> bool,
    {
        self.queue.retain(|item| !predicate(item));
    }

    /// Clear all entries from the queue
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Check if the picked entry matches the predicate
    pub fn is_picked_with<F>(&self, predicate: F) -> bool
    where
        F: Fn(&T) -> bool,
    {
        self.picked.as_ref().map(|item| predicate(item)).unwrap_or(false)
    }
}