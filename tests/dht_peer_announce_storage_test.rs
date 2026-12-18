// Migrated from aria2 test/DHTPeerAnnounceStorageTest.cc

use std::sync::Arc;

use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::peer_announce_storage::DHTPeerAnnounceStorage;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTPeerAnnounceStorageTest::testAddAnnounce.
    #[test]
    fn test_add_announce() {
        let mut infohash1 = [0u8; DHT_ID_LENGTH];
        for b in infohash1.iter_mut() {
            *b = 0xff;
        }
        let mut infohash2 = [0u8; DHT_ID_LENGTH];
        for b in infohash2.iter_mut() {
            *b = 0xf0;
        }

        let mut storage = DHTPeerAnnounceStorage::new();
        storage.add_peer_announce(&infohash1, "192.168.0.1", 6881);
        storage.add_peer_announce(&infohash1, "192.168.0.2", 6882);
        storage.add_peer_announce(&infohash2, "192.168.0.3", 6883);
        storage.add_peer_announce(&infohash2, "192.168.0.4", 6884);

        assert!(storage.contains(&infohash2));

        let mut peers: Vec<Arc<Peer>> = Vec::new();
        storage.get_peers(&mut peers, &infohash2);
        assert_eq!(peers.len(), 2);
        assert_eq!(peers[0].get_ip(), "192.168.0.3");
        assert_eq!(peers[0].get_port(), 6883);
        assert_eq!(peers[1].get_ip(), "192.168.0.4");
        assert_eq!(peers[1].get_port(), 6884);
    }
}