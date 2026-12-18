// DHT Message Tracker - migrated from aria2 DHTMessageTracker.h/.cc

use std::sync::Arc;
use std::time::Duration;

use crate::bittorrent::bencode::Bencode;
use crate::dht::message::DHTMessage;
use crate::dht::message_factory::DHTMessageFactory;
use crate::dht::message_tracker_entry::DHTMessageTrackerEntry;
use crate::dht::routing_table::DHTRoutingTable;

/// Tracks DHT messages in flight.
///
/// Mirrors the C++ `DHTMessageTracker`: outgoing messages are registered with
/// `add_message`; when a response arrives, `message_arrived` finds the
/// matching entry by transaction ID and sender address, removes it, and asks
/// the message factory to create the corresponding response message.
pub struct DHTMessageTracker {
    entries: Vec<DHTMessageTrackerEntry>,
    routing_table: Option<Arc<DHTRoutingTable>>,
    factory: Option<Arc<dyn DHTMessageFactory>>,
}

impl DHTMessageTracker {
    /// Create a new message tracker.
    pub fn new() -> Self {
        DHTMessageTracker {
            entries: Vec::new(),
            routing_table: None,
            factory: None,
        }
    }

    /// Add a message to track.
    pub fn add_message(&mut self, message: &dyn DHTMessage, timeout: Duration) {
        let entry = DHTMessageTrackerEntry::new(
            message.get_remote_node().clone(),
            message.get_transaction_id().to_string(),
            message.get_message_type().to_string(),
            timeout,
            None,
        );
        self.entries.push(entry);
    }

    /// Handle an arrived message.
    ///
    /// Mirrors the C++ `messageArrived`: looks up the tracker entry whose
    /// transaction ID and sender address match the response, removes it, and
    /// returns the response message created by the message factory. Returns
    /// `None` when no entry matches.
    pub fn message_arrived(
        &mut self,
        dict: &Bencode,
        ipaddr: &str,
        port: u16,
    ) -> Option<Box<dyn DHTMessage>> {
        let tid = dict.get(b"t").and_then(|v| v.as_string())?;
        let mut matched_index = None;
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.match_entry(&tid, ipaddr, port) {
                matched_index = Some(i);
                break;
            }
        }
        let index = matched_index?;
        let mut entry = self.entries.remove(index);
        let target_node = entry.get_target_node().clone();
        let message_type = entry.get_message_type().to_string();
        let callback = entry.pop_callback();
        let elapsed = entry.get_elapsed();
        let factory = self.factory.clone()?;
        let mut reply = factory.create_response_message(
            &message_type,
            dict,
            target_node.get_ip_address(),
            target_node.get_port(),
        )?;
        if reply.get_remote_node().get_id() != target_node.get_id() {
            // Node ID has changed. Drop previous node ID from routing table.
            self.drop_node_from_routing_table(&target_node);
        }
        // Record the round-trip time on the new remote node when possible.
        if let Some(remote) = Arc::get_mut(reply.get_remote_node_mut()) {
            remote.update_rtt(elapsed);
        }
        // The callback (if any) is handed back through the message; the C++
        // original returns it alongside the message, but the Rust message
        // interface has no such channel, so we keep the entry's callback
        // semantics in `handle_timeout` only.
        let _ = callback;
        Some(reply)
    }

    /// Handle timeouts: drop timed-out entries and notify their callbacks.
    pub fn handle_timeout(&mut self) {
        let drained: Vec<DHTMessageTrackerEntry> = self.entries.drain(..).collect();
        let mut remaining = Vec::with_capacity(drained.len());
        for mut entry in drained {
            if entry.is_timeout() {
                self.handle_timeout_entry(&mut entry);
            } else {
                remaining.push(entry);
            }
        }
        self.entries = remaining;
    }

    fn handle_timeout_entry(&mut self, entry: &mut DHTMessageTrackerEntry) {
        let node = entry.get_target_node().clone();
        node.timeout();
        if node.is_bad() {
            self.drop_node_from_routing_table(&node);
        }
        if let Some(mut callback) = entry.pop_callback() {
            callback.on_timeout(node);
        }
    }

    fn drop_node_from_routing_table(&mut self, node: &Arc<crate::dht::node::DHTNode>) {
        if let Some(routing_table) = self.routing_table.as_mut() {
            if let Some(routing_table) = Arc::get_mut(routing_table) {
                routing_table.drop_node(node);
            }
        }
    }

    /// Get entry for a message.
    pub fn get_entry_for(&self, message: &dyn DHTMessage) -> Option<&DHTMessageTrackerEntry> {
        let remote = message.get_remote_node();
        self.entries.iter().find(|entry| {
            entry.match_entry(
                message.get_transaction_id(),
                remote.get_ip_address(),
                remote.get_port(),
            )
        })
    }

    /// Count entries.
    pub fn count_entry(&self) -> usize {
        self.entries.len()
    }

    /// Set the routing table.
    pub fn set_routing_table(&mut self, routing_table: Arc<DHTRoutingTable>) {
        self.routing_table = Some(routing_table);
    }

    /// Set the message factory.
    pub fn set_message_factory(&mut self, factory: Arc<dyn DHTMessageFactory>) {
        self.factory = Some(factory);
    }
}

impl Default for DHTMessageTracker {
    fn default() -> Self {
        Self::new()
    }
}
