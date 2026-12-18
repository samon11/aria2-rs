// Integration tests for ARC4 (migrated from aria2 ARC4Test.cc)

use aria2_rs::arc4::Arc4Encryptor;

/// Mirrors ARC4Test::testEncrypt.
#[test]
fn test_encrypt() {
    let mut enc = Arc4Encryptor::new();
    let mut dec = Arc4Encryptor::new();

    let len = 20;
    let mut key = vec![0u8; len];

    // Generate random key
    use rand::Rng;
    rand::thread_rng().fill(&mut key[..]);

    enc.init(&key);
    dec.init(&key);

    let mut encrypted = vec![0u8; len];
    let mut decrypted = vec![0u8; len];

    // Encrypt
    enc.encrypt(len, &mut encrypted, &key);
    assert_ne!(key, encrypted);

    // Decrypt
    dec.encrypt(len, &mut decrypted, &encrypted);
    assert_eq!(key, decrypted);

    // Once more
    enc.encrypt(len, &mut encrypted, &key);
    assert_ne!(key, encrypted);

    dec.encrypt(len, &mut decrypted, &encrypted);
    assert_eq!(key, decrypted);
}
