// Migrated from aria2 test/DHTTokenTrackerTest.cc

use aria2_rs::dht::constants::DHT_ID_LENGTH;
use aria2_rs::dht::token_tracker::DHTTokenTracker;

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirrors DHTTokenTrackerTest::testGenerateToken.
    ///
    /// Generates a random 20-byte info hash. Uses IP "192.168.0.1" and
    /// port 6881. Creates a DHTTokenTracker, generates a token, then
    /// validates it (should be true). Rotates the secret via
    /// update_token_secret() and validates the original token (should
    /// still be true due to backup secret). Generates a new token, then
    /// rotates the secret again. The original token is now invalid, but
    /// the new token is still valid.
    #[test]
    fn test_generate_token() {
        let mut infohash = [0u8; DHT_ID_LENGTH];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut infohash);
        let ipaddr = "192.168.0.1";
        let port: u16 = 6881;

        let mut tracker = DHTTokenTracker::new();
        let token = tracker.generate_token(&infohash, ipaddr, port);
        assert!(tracker.validate_token(&token, &infohash, ipaddr, port));

        tracker.update_token_secret();
        assert!(tracker.validate_token(&token, &infohash, ipaddr, port));
        let newtoken = tracker.generate_token(&infohash, ipaddr, port);
        tracker.update_token_secret();
        assert!(!tracker.validate_token(&token, &infohash, ipaddr, port));
        assert!(tracker.validate_token(&newtoken, &infohash, ipaddr, port));
    }
}