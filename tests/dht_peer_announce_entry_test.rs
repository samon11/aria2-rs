// Migrated from aria2 test/DHTPeerAnnounceEntryTest.cc

use std::sync::Arc;
use std::time::Duration;

use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::peer_addr_entry::PeerAddrEntry;
use aria2_rs::dht::peer_announce_entry::DHTPeerAnnounceEntry;
use aria2_rs::dht::timer::Timer;

fn infohash() -> [u8; DHT_ID_LENGTH] {
    [0xffu8; DHT_ID_LENGTH]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTPeerAnnounceEntryTest::testRemoveStalePeerAddrEntry.
    #[test]
    fn test_remove_stale_peer_addr_entry() {
        let mut entry = DHTPeerAnnounceEntry::new(&infohash());

        entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.1", 6881));
        entry.add_peer_addr_entry(PeerAddrEntry::new_with_last_updated(
            "192.168.0.2",
            6882,
            Timer::zero(),
        ));
        entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.3", 6883));
        entry.add_peer_addr_entry(PeerAddrEntry::new_with_last_updated(
            "192.168.0.4",
            6884,
            Timer::zero(),
        ));

        entry.remove_stale_peer_addr_entry(Duration::from_secs(10));

        assert_eq!(entry.count_peer_addr_entry(), 2);

        let peer_addr_entries = entry.get_peer_addr_entries();
        assert_eq!(peer_addr_entries[0].get_ip_address(), "192.168.0.1");
        assert_eq!(peer_addr_entries[1].get_ip_address(), "192.168.0.3");
    }

    /// Mirrors DHTPeerAnnounceEntryTest::testEmpty.
    #[test]
    fn test_empty() {
        {
            let mut entry = DHTPeerAnnounceEntry::new(&infohash());
            entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.1", 6881));
            assert!(!entry.empty());
        }
        {
            let entry = DHTPeerAnnounceEntry::new(&infohash());
            assert!(entry.empty());
        }
    }

    /// Mirrors DHTPeerAnnounceEntryTest::testAddPeerAddrEntry.
    #[test]
    fn test_add_peer_addr_entry() {
        let mut entry = DHTPeerAnnounceEntry::new(&infohash());

        entry.add_peer_addr_entry(PeerAddrEntry::new_with_last_updated(
            "192.168.0.1",
            6881,
            Timer::zero(),
        ));
        entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.1", 6882));

        assert_eq!(entry.count_peer_addr_entry(), 2);

        entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.1", 6881));

        assert_eq!(entry.count_peer_addr_entry(), 2);
        assert!(!entry.get_peer_addr_entries()[0]
            .get_last_updated()
            .is_zero());
    }

    /// Mirrors DHTPeerAnnounceEntryTest::testGetPeers.
    #[test]
    fn test_get_peers() {
        let mut entry = DHTPeerAnnounceEntry::new(&infohash());
        {
            let peers: Vec<Arc<Peer>> = Vec::new();
            // get_peers with no entries appends nothing.
            let mut peers = peers;
            entry.get_peers(&mut peers);
            assert_eq!(peers.len(), 0);
        }

        entry.add_peer_addr_entry(PeerAddrEntry::new_with_last_updated(
            "192.168.0.1",
            6881,
            Timer::zero(),
        ));
        entry.add_peer_addr_entry(PeerAddrEntry::new("192.168.0.2", 6882));

        {
            let mut peers: Vec<Arc<Peer>> = Vec::new();
            entry.get_peers(&mut peers);
            assert_eq!(peers.len(), 2);
            assert_eq!(peers[0].get_ip(), "192.168.0.1");
            assert_eq!(peers[0].get_port(), 6881);
            assert_eq!(peers[1].get_ip(), "192.168.0.2");
            assert_eq!(peers[1].get_port(), 6882);
        }
    }
}