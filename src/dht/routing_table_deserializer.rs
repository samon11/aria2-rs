// DHT Routing Table Deserializer - migrated from aria2 DHTRoutingTableDeserializer.h/.cc

use std::sync::Arc;

use crate::dht::node::DHTNode;
use crate::dht::routing_table_serializer::{get_compact_length, unpack_compact};

/// Error type for deserialization failures.
#[derive(Debug)]
pub struct DeserializeError {
    pub message: String,
}

/// Reads `n` bytes from `data` at `*pos`, advancing `pos`.
fn read_bytes<'a>(
    data: &'a [u8],
    n: usize,
    pos: &mut usize,
) -> Result<&'a [u8], DeserializeError> {
    if *pos + n > data.len() {
        return Err(DeserializeError {
            message: "Failed to load DHT routing table: unexpected end of file".to_string(),
        });
    }
    let slice = &data[*pos..*pos + n];
    *pos += n;
    Ok(slice)
}

/// Deserializes a DHT routing table from a file written by
/// DHTRoutingTableSerializer.
///
/// Mirrors aria2's DHTRoutingTableDeserializer: entries whose address is
/// not in numerical form are skipped.
pub struct DHTRoutingTableDeserializer {
    family: i32,
    local_node: Option<Arc<DHTNode>>,
    nodes: Vec<Arc<DHTNode>>,
}

impl DHTRoutingTableDeserializer {
    /// Create a new deserializer for the given address family
    /// (`AF_INET` or `AF_INET6`).
    pub fn new(family: i32) -> Self {
        DHTRoutingTableDeserializer {
            family,
            local_node: None,
            nodes: Vec::new(),
        }
    }

    /// Get the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }

    /// Deserialize the routing table from the given file.
    pub fn deserialize(&mut self, filename: &str) -> Result<(), DeserializeError> {
        let data = std::fs::read(filename).map_err(|e| DeserializeError {
            message: format!("Failed to load DHT routing table from {}: {}", filename, e),
        })?;

        let mut pos = 0usize;

        // header (8 bytes)
        let _header = read_bytes(&data, 8, &mut pos)?;
        // (version 3 assumed; the writer only produces version 3)

        // time (8 bytes)
        let _time = read_bytes(&data, 8, &mut pos)?;

        // localnode: 8 bytes reserved
        let _reserved = read_bytes(&data, 8, &mut pos)?;
        // 20 bytes localnode ID
        let id_bytes = read_bytes(&data, crate::dht::constants::DHT_ID_LENGTH, &mut pos)?;
        let mut local_id = [0u8; crate::dht::constants::DHT_ID_LENGTH];
        local_id.copy_from_slice(id_bytes);
        let local_node = Arc::new(DHTNode::new_with_id(local_id));
        // 4 bytes reserved
        let _reserved = read_bytes(&data, 4, &mut pos)?;

        // number of nodes (4 bytes, big-endian)
        let num_bytes = read_bytes(&data, 4, &mut pos)?;
        let num_nodes =
            u32::from_be_bytes([num_bytes[0], num_bytes[1], num_bytes[2], num_bytes[3]]) as usize;
        // 4 bytes reserved
        let _reserved = read_bytes(&data, 4, &mut pos)?;

        let mut nodes: Vec<Arc<DHTNode>> = Vec::new();
        let compactlen = get_compact_length(self.family);
        for _ in 0..num_nodes {
            // 1 byte compact peer info length
            let peer_info_len = read_bytes(&data, 1, &mut pos)?[0] as usize;
            if peer_info_len != compactlen {
                // skip this entry: 7 + 48 bytes
                let _skip = read_bytes(&data, 7 + 48, &mut pos)?;
                continue;
            }
            // 7 bytes reserved
            let _reserved = read_bytes(&data, 7, &mut pos)?;
            // compactlen bytes compact peer info
            let compact = read_bytes(&data, compactlen, &mut pos)?;
            // Skip if the compact peer is all zeros (non-numerical hostname).
            if compact.iter().all(|&b| b == 0) {
                let _skip = read_bytes(&data, 48 - compactlen, &mut pos)?;
                continue;
            }
            let (ip, port) = unpack_compact(compact, self.family);
            if ip.is_empty() {
                let _skip = read_bytes(&data, 48 - compactlen, &mut pos)?;
                continue;
            }
            // (24 - compactlen) bytes reserved
            let _reserved = read_bytes(&data, 24 - compactlen, &mut pos)?;
            // 20 bytes node ID
            let id_bytes = read_bytes(&data, crate::dht::constants::DHT_ID_LENGTH, &mut pos)?;
            let mut id = [0u8; crate::dht::constants::DHT_ID_LENGTH];
            id.copy_from_slice(id_bytes);
            let mut node = DHTNode::new_with_id(id);
            node.set_ip_address(&ip);
            node.set_port(port);
            // 4 bytes reserved
            let _reserved = read_bytes(&data, 4, &mut pos)?;
            nodes.push(Arc::new(node));
        }

        self.local_node = Some(local_node);
        self.nodes = nodes;
        Ok(())
    }

    /// Get the local node.
    pub fn get_local_node(&self) -> Option<&Arc<DHTNode>> {
        self.local_node.as_ref()
    }

    /// Get the deserialized nodes.
    pub fn get_nodes(&self) -> &Vec<Arc<DHTNode>> {
        &self.nodes
    }
}