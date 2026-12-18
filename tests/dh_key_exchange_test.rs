// Integration tests for DHKeyExchange (migrated from aria2 DHKeyExchangeTest.cc)

use aria2_rs::dh_key_exchange::DhKeyExchange;

/// Mirrors DHKeyExchangeTest::testHandshake.
#[test]
fn test_handshake() {
    let mut dh_a = DhKeyExchange::new();
    let mut dh_b = DhKeyExchange::new();

    // 768-bit MODP group (RFC 2409)
    let prime = "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA6\
                 3B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F14374FE1356D6D51C245\
                 E485B576625E7EC6F44C42E9A63A36210000000000090563";
    let prime_bits = 768;
    let generator = "2";

    dh_a.init(prime, prime_bits, generator, 160).unwrap();
    dh_b.init(prime, prime_bits, generator, 160).unwrap();

    dh_a.generate_public_key();
    dh_b.generate_public_key();

    let public_key_a = dh_a.get_public_key(96).unwrap();
    let public_key_b = dh_b.get_public_key(96).unwrap();

    let secret_a = dh_a.compute_secret(96, &public_key_b).unwrap();
    let secret_b = dh_b.compute_secret(96, &public_key_a).unwrap();

    assert_eq!(hex::encode(&secret_a), hex::encode(&secret_b));
}
