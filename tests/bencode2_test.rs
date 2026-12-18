// Migrated from aria2-src/test/Bencode2Test.cc

use aria2_rs::bencode::{encode, BencodeValue};

#[test]
fn test_encode() {
    let attrs = vec![(
        "license".to_string(),
        BencodeValue::String("GPL".to_string()),
    )];
    let dict = BencodeValue::Dict(vec![
        ("name".to_string(), BencodeValue::String("aria2".to_string())),
        ("loc".to_string(), BencodeValue::Integer(80000)),
        (
            "files".to_string(),
            BencodeValue::List(vec![BencodeValue::String("aria2c".to_string())]),
        ),
        ("attrs".to_string(), BencodeValue::Dict(attrs)),
    ]);

    // Keys are sorted in byte order: attrs, files, loc, name.
    assert_eq!(
        encode(&dict),
        "d5:attrsd7:license3:GPLe5:filesl6:aria2ce3:loci80000e4:name5:aria2e"
    );
}