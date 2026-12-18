// Integration tests for Signature (migrated from aria2 SignatureTest.cc)

use aria2_rs::signature::Signature;
use std::fs;
use std::path::Path;

/// Mirrors SignatureTest::testSave.
#[test]
fn test_save() {
    let mut sig = Signature::new();
    sig.set_body("SIGNATURE");

    let filepath = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/output/aria2_SignatureTest_testSave");
    let path = Path::new(filepath);

    // Ensure output directory exists
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }

    // Clean up if file exists
    if path.exists() {
        fs::remove_file(filepath).unwrap();
    }

    // Save should succeed
    assert!(sig.save(filepath));

    // Verify file content
    {
        use std::io::Read;
        let mut file = fs::File::open(filepath).unwrap();
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        assert_eq!(sig.get_body(), content);
    }

    // Second attempt to save should fail because file already exists
    assert!(!sig.save(filepath));

    // Clean up
    fs::remove_file(filepath).unwrap();
}
