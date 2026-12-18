// DHT Routing Table Serializer - migrated from aria2 DHTRoutingTableSerializer.h/.cc

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dht::node::DHTNode;

/// Address family constant for IPv4.
pub const AF_INET: i32 = 2;
/// Address family constant for IPv6.
pub const AF_INET6: i32 = 10;

/// Length of the compact peer info for IPv4 (4-byte addr + 2-byte port).
pub const COMPACT_LEN_IPV4: usize = 6;
/// Length of the compact peer info for IPv6 (16-byte addr + 2-byte port).
pub const COMPACT_LEN_IPV6: usize = 18;

/// Error type for serialization failures.
#[derive(Debug)]
pub struct SerializeError {
    pub message: String,
}

/// Returns the compact peer info length for the given address family.
pub fn get_compact_length(family: i32) -> usize {
    if family == AF_INET6 {
        COMPACT_LEN_IPV6
    } else {
        COMPACT_LEN_IPV4
    }
}

/// Packs an IPv4 or IPv6 address and port into the compact binary form and
/// writes it into `compact`. Returns the number of bytes written (6 for IPv4,
/// 18 for IPv6) or 0 on failure (e.g. non-numerical hostname).
///
/// Mirrors the C++ `bittorrent::packcompact`.
pub fn pack_compact(compact: &mut [u8], addr: &str, port: u16) -> usize {
    // Try IPv4 first.
    if let Ok(ipv4) = addr.parse::<std::net::Ipv4Addr>() {
        if compact.len() < COMPACT_LEN_IPV4 {
            return 0;
        }
        compact[..4].copy_from_slice(&ipv4.octets());
        compact[4..6].copy_from_slice(&port.to_be_bytes());
        return COMPACT_LEN_IPV4;
    }
    // Try IPv6.
    if let Ok(ipv6) = addr.parse::<std::net::Ipv6Addr>() {
        if compact.len() < COMPACT_LEN_IPV6 {
            return 0;
        }
        compact[..16].copy_from_slice(&ipv6.octets());
        compact[16..18].copy_from_slice(&port.to_be_bytes());
        return COMPACT_LEN_IPV6;
    }
    0
}

/// Unpacks a compact address and port. `family` selects the address family:
/// `AF_INET6` reads 18 bytes (IPv6), otherwise 6 bytes (IPv4). Returns the
/// `(address, port)` pair. Returns an empty address on failure.
///
/// Mirrors the C++ `bittorrent::unpackcompact`.
pub fn unpack_compact(compact: &[u8], family: i32) -> (String, u16) {
    if family == AF_INET6 {
        if compact.len() < COMPACT_LEN_IPV6 {
            return (String::new(), 0);
        }
        let mut octets = [0u8; 16];
        octets.copy_from_slice(&compact[..16]);
        let ip = std::net::Ipv6Addr::from(octets);
        let port = u16::from_be_bytes([compact[16], compact[17]]);
        (ip.to_string(), port)
    } else {
        if compact.len() < COMPACT_LEN_IPV4 {
            return (String::new(), 0);
        }
        let mut octets = [0u8; 4];
        octets.copy_from_slice(&compact[..4]);
        let ip = std::net::Ipv4Addr::from(octets);
        let port = u16::from_be_bytes([compact[4], compact[5]]);
        (ip.to_string(), port)
    }
}

/// Serializes a DHT routing table (local node and node list) to a file.
///
/// Mirrors aria2's DHTRoutingTableSerializer, which writes the routing
/// table in a binary format (header, timestamp, local node, then one
/// entry per node with compact peer info).
pub struct DHTRoutingTableSerializer {
    family: i32,
    local_node: Option<Arc<DHTNode>>,
    nodes: Vec<Arc<DHTNode>>,
}

impl DHTRoutingTableSerializer {
    /// Create a new serializer for the given address family
    /// (`AF_INET` or `AF_INET6`).
    pub fn new(family: i32) -> Self {
        DHTRoutingTableSerializer {
            family,
            local_node: None,
            nodes: Vec::new(),
        }
    }

    /// Get the address family.
    pub fn get_family(&self) -> i32 {
        self.family
    }

    /// Set the local node.
    pub fn set_local_node(&mut self, node: Arc<DHTNode>) {
        self.local_node = Some(node);
    }

    /// Set the nodes to serialize.
    pub fn set_nodes(&mut self, nodes: Vec<Arc<DHTNode>>) {
        self.nodes = nodes;
    }

    /// Serialize the routing table to the given file.
    pub fn serialize(&self, filename: &str) -> Result<(), SerializeError> {
        let local_node = self
            .local_node
            .as_ref()
            .ok_or_else(|| SerializeError {
                message: "local node not set".to_string(),
            })?;

        let mut out: Vec<u8> = Vec::new();

        // header (8 bytes)
        out.push(0xa1);
        out.push(0xa2);
        out.push(0x02); // format ID
        out.extend_from_slice(&[0x00, 0x00, 0x00]); // reserved
        out.push(0x00); // version high
        out.push(0x03); // version low

        // save date (8 bytes, big-endian)
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        out.extend_from_slice(&(now as u64).to_be_bytes());

        // localnode: 8 bytes reserved
        out.extend_from_slice(&[0x00; 8]);
        // 20 bytes localnode ID
        out.extend_from_slice(local_node.get_id());
        // 4 bytes reserved
        out.extend_from_slice(&[0x00; 4]);

        // number of nodes (4 bytes, big-endian)
        out.extend_from_slice(&(self.nodes.len() as u32).to_be_bytes());
        // 4 bytes reserved
        out.extend_from_slice(&[0x00; 4]);

        let clen = get_compact_length(self.family);
        for node in self.nodes.iter() {
            // Write IP address + port in Compact IP-address/port info form.
            let mut compact_peer = [0u8; COMPACT_LEN_IPV6];
            let compactlen = pack_compact(&mut compact_peer, node.get_ip_address(), node.get_port());
            if compactlen != clen {
                // Non-numerical hostname (or family mismatch): zero-fill.
                for b in compact_peer.iter_mut() {
                    *b = 0;
                }
            }
            // 1 byte compact peer format length
            out.push(clen as u8);
            // 7 bytes reserved
            out.extend_from_slice(&[0x00; 7]);
            // clen bytes compact peer
            out.extend_from_slice(&compact_peer[..clen]);
            // (24 - clen) bytes reserved
            out.extend(std::iter::repeat(0x00u8).take(24 - clen));
            // 20 bytes: node ID
            out.extend_from_slice(node.get_id());
            // 4 bytes reserved
            out.extend_from_slice(&[0x00; 4]);
        }

        std::fs::write(filename, &out).map_err(|e| SerializeError {
            message: format!("Failed to save DHT routing table to {}: {}", filename, e),
        })?;
        Ok(())
    }
}