// Migrated from aria2 test/UtilSecurityTest.cc

//! Test-first migration of the C++ Security tests (util_security.h).
//!
//! Exercises the constant-time comparison helpers and the HMAC/PBKDF2
//! primitives from `aria2_rs::util_security`.

use aria2_rs::util_security::{compare, compare_slice, pbkdf2, Hmac};

// ---------------------------------------------------------------------------
// testCompareByte
// ---------------------------------------------------------------------------

/// Verifies that `compare` performs a constant-time byte comparison.
#[test]
fn test_compare_byte() {
    assert!(compare(b'a', b'a'));
    assert!(compare(0, 0));
    assert!(compare(0xff, 0xff));

    assert!(!compare(b'a', b'f'));
    assert!(!compare(0xfe, b'f'));
    assert!(!compare(0, 0xff));
}

// ---------------------------------------------------------------------------
// testCompareArray
// ---------------------------------------------------------------------------

/// Verifies that `compare_slice` compares exactly `len` bytes, not
/// NUL-terminated strings.
#[test]
fn test_compare_array() {
    assert!(compare_slice(b"", b"", 0));
    assert!(compare_slice(b"a", b"a", 1));
    assert!(compare_slice(b"a", b"ab", 1));
    assert!(compare_slice(b"a\0b", b"a\0b", 3));
    assert!(compare_slice(b"a\0b\0", b"a\0b\0", 4));
    assert!(compare_slice(b"a\0", b"a\0b", 2));
    assert!(compare_slice(b"a\xff", b"a\xff", 2));

    assert!(!compare_slice(b"a", b"b", 1));
    assert!(!compare_slice(b"a", b"bb", 1));
    assert!(!compare_slice(b"a\x01b", b"a\0b", 3));
    assert!(!compare_slice(b"a\x01b\0", b"a\0b\0", 4));
    assert!(!compare_slice(b"a\x04", b"a\0b", 2));
    assert!(!compare_slice(b"a\0", b"a\xff", 2));
}

// ---------------------------------------------------------------------------
// testHMAC
// ---------------------------------------------------------------------------

/// RFC 6234 HMAC test vectors (cases 1-4, full-length results) for all five
/// supported hashes, plus the key-minus-one and equality checks.
#[test]
fn test_hmac() {
    let key1 = vec![0x0bu8; 20];
    let data1 = b"Hi There".to_vec();
    let key2 = b"Jefe".to_vec();
    let data2 = b"what do ya want for nothing?".to_vec();
    let key3 = vec![0xaau8; 20];
    let data3 = vec![0xddu8; 50];
    let key4: Vec<u8> = (1..=25u8).collect();
    let data4 = vec![0xcdu8; 50];

    let cases: &[(&[u8], &[u8])] = &[
        (&key1, &data1),
        (&key2, &data2),
        (&key3, &data3),
        (&key4, &data4),
    ];

    let expected: &[(&str, &[&str])] = &[
        (
            "sha-1",
            &[
                "B617318655057264E28BC0B6FB378C8EF146BE00",
                "EFFCDF6AE5EB2FA2D27416D5F184DF9C259A7C79",
                "125D7342B9AC11CD91A39AF48AA17B4F63F175D3",
                "4C9007F4026250C6BC8414F9BF50C86C2D7235DA",
            ],
        ),
        (
            "sha-224",
            &[
                "896FB1128ABBDF196832107CD49DF33F47B4B1169912BA4F53684B22",
                "A30E01098BC6DBBF45690F3A7E9E6D0F8BBEA2A39E6148008FD05E44",
                "7FB3CB3588C6C1F6FFA9694D7D6AD2649365B0C1F65D69D1EC8333EA",
                "6C11506874013CAC6A2ABC1BB382627CEC6A90D86EFC012DE7AFEC5A",
            ],
        ),
        (
            "sha-256",
            &[
                "B0344C61D8DB38535CA8AFCEAF0BF12B881DC200C9833DA726E9376C2E32CFF7",
                "5BDCC146BF60754E6A042426089575C75A003F089D2739839DEC58B964EC3843",
                "773EA91E36800E46854DB8EBD09181A72959098B3EF8C122D9635514CED565FE",
                "82558A389A443C0EA4CC819899F2083A85F0FAA3E578F8077A2E3FF46729665B",
            ],
        ),
        (
            "sha-384",
            &[
                "AFD03944D84895626B0825F4AB46907F15F9DADBE4101EC682AA034C7CEBC59CFAEA9EA9076EDE7F4AF152E8B2FA9CB6",
                "AF45D2E376484031617F78D2B58A6B1B9C7EF464F5A01B47E42EC3736322445E8E2240CA5E69E2C78B3239ECFAB21649",
                "88062608D3E6AD8A0AA2ACE014C8A86F0AA635D947AC9FEBE83EF4E55966144B2A5AB39DC13814B94E3AB6E101A34F27",
                "3E8A69B7783C25851933AB6290AF6CA77A9981480850009CC5577C6E1F573B4E6801DD23C4A7D679CCF8A386C674CFFB",
            ],
        ),
        (
            "sha-512",
            &[
                "87AA7CDEA5EF619D4FF0B4241A1D6CB02379F4E2CE4EC2787AD0B30545E17CDEDAA833B7D6B8A702038B274EAEA3F4E4BE9D914EEB61F1702E696C203A126854",
                "164B7A7BFCF819E2E395FBE73B56E0A387BD64222E831FD610270CD7EA2505549758BF75C05A994A6D034F65F8F0E6FDCAEAB1A34D4A6B4B636E070A38BCE737",
                "FA73B0089D56A284EFB0F0756C890BE9B1B5DBDD8EE81A3655F83E33B2279D39BF3E848279A722C806B485A47E67C807B946A337BEE8942674278859E13292FB",
                "B0BA465637458C6990E5A8C5F61D4AF7E576D97FF94B872DE76F8050361EE3DBA91CA5C11AA25EB4D679275CC5788063A5F19741120C4F2DE2ADEBEB10A298DD",
            ],
        ),
    ];

    for (algo, exps) in expected {
        assert!(Hmac::supports(algo));
        for (ci, (key, data)) in cases.iter().enumerate() {
            let h = Hmac::create(algo, key).expect("create hmac");
            let r = h.get_result(data);
            let hr = aria2_rs::util::to_upper(&r.to_hex());
            assert_eq!(hr, exps[ci], "mismatch for {} case {}", algo, ci + 1);

            // Equality: result equals itself and an equal copy.
            assert!(r == r);
            let r2 = r.clone();
            assert!(r == r2);

            // A key one byte shorter must yield a different result.
            let short_key = &key[..key.len() - 1];
            let h2 = Hmac::create(algo, short_key).expect("create short hmac");
            assert!(r != h2.get_result(data));
        }
    }
}

// ---------------------------------------------------------------------------
// testHMACRandom
// ---------------------------------------------------------------------------

/// Verifies `Hmac::create_random` produces consistent results and that random
/// keys actually vary.
#[test]
fn test_hmac_random() {
    let h = Hmac::create_random("sha-1").expect("random hmac");
    assert!(h.get_result(b"abc") == h.get_result(b"abc"));
    let r = h.get_result(b"def");
    assert!(r == h.get_result(b"def"));

    let mut diff = 0;
    for _ in 0..10 {
        let h1 = Hmac::create_random("sha-1").unwrap();
        let h2 = Hmac::create_random("sha-1").unwrap();
        let h3 = Hmac::create("sha-1", b"").unwrap();
        assert!(h1.get_result(b"abc") == h1.get_result(b"abc"));
        assert!(h2.get_result(b"abc") == h2.get_result(b"abc"));
        if h1.get_result(b"abc") != h2.get_result(b"abc")
            && h1.get_result(b"abc") != h3.get_result(b"abc")
            && h2.get_result(b"abc") != h3.get_result(b"abc")
        {
            diff += 1;
        }
    }
    assert!(diff > 3);
}

// ---------------------------------------------------------------------------
// testPBKDF2
// ---------------------------------------------------------------------------

/// Verifies PBKDF2 against the RFC 6070-style vectors.
#[test]
fn test_pbkdf2() {
    let vectors: Vec<(&'static [u8], &'static [u8], usize, usize, Vec<u8>)> = vec![
        (
            b"password",
            b"salt",
            1,
            20,
            vec![
                0x0c, 0x60, 0xc8, 0x0f, 0x96, 0x1f, 0x0e, 0x71, 0xf3, 0xa9, 0xb5, 0x24, 0xaf,
                0x60, 0x12, 0x06, 0x2f, 0xe0, 0x37, 0xa6,
            ],
        ),
        (
            b"password",
            b"salt",
            1,
            0,
            vec![
                0x0c, 0x60, 0xc8, 0x0f, 0x96, 0x1f, 0x0e, 0x71, 0xf3, 0xa9, 0xb5, 0x24, 0xaf,
                0x60, 0x12, 0x06, 0x2f, 0xe0, 0x37, 0xa6,
            ],
        ),
        (
            b"password",
            b"salt",
            2,
            20,
            vec![
                0xea, 0x6c, 0x01, 0x4d, 0xc7, 0x2d, 0x6f, 0x8c, 0xcd, 0x1e, 0xd9, 0x2a, 0xce,
                0x1d, 0x41, 0xf0, 0xd8, 0xde, 0x89, 0x57,
            ],
        ),
        (
            b"password",
            b"salt",
            4096,
            20,
            vec![
                0x4b, 0x00, 0x79, 0x01, 0xb7, 0x65, 0x48, 0x9a, 0xbe, 0xad, 0x49, 0xd9, 0x26,
                0xf7, 0x21, 0xd0, 0x65, 0xa4, 0x29, 0xc1,
            ],
        ),
        (
            b"passwordPASSWORDpassword",
            b"saltSALTsaltSALTsaltSALTsaltSALTsalt",
            4096,
            25,
            vec![
                0x3d, 0x2e, 0xec, 0x4f, 0xe4, 0x1c, 0x84, 0x9b, 0x80, 0xc8, 0xd8, 0x36, 0x62,
                0xc0, 0xe4, 0x4a, 0x8b, 0x29, 0x1a, 0x96, 0x4c, 0xf2, 0xf0, 0x70, 0x38,
            ],
        ),
        (
            b"pass\0word",
            b"sa\0lt",
            4096,
            16,
            vec![
                0x56, 0xfa, 0x6a, 0xa7, 0x55, 0x48, 0x09, 0x9d, 0xcc, 0x37, 0xd7, 0xf0, 0x34,
                0x25, 0xe0, 0xc3,
            ],
        ),
    ];

    for (pass, salt, iterations, key_len, expected) in vectors {
        let h = Hmac::create("sha-1", pass).expect("hmac");
        let r = pbkdf2(&h, salt, iterations, key_len);
        let kl = if key_len != 0 { key_len } else { r.length() };
        assert_eq!(kl, expected.len());
        assert!(r == aria2_rs::util_security::HmacResult::new(expected.clone()));
        assert_eq!(r.get_bytes(), &expected[..]);
    }
}