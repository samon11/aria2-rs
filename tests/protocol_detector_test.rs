// Migrated from aria2 ProtocolDetectorTest.cc

use aria2_rs::protocol_detector::ProtocolDetector;

#[test]
fn test_is_stream_protocol() {
    let detector = ProtocolDetector::new();
    assert!(detector.is_stream_protocol("http://localhost/index.html"));
    assert!(detector.is_stream_protocol("ftp://localhost/index.html"));
    assert!(!detector.is_stream_protocol("/home/web/localhost/index.html"));
}

#[test]
fn test_guess_torrent_file() {
    let detector = ProtocolDetector::new();
    // The C++ test uses the real fixture files from A2_TEST_DIR
    // (test.torrent starts with the bencode dictionary opener 'd',
    // test.xml starts with "<?xml"). Here equivalent temporary fixtures
    // are created so the test is hermetic.
    let torrent_path =
        std::env::temp_dir().join("aria2-rs-test-guess-torrent-file.torrent");
    let xml_path =
        std::env::temp_dir().join("aria2-rs-test-guess-torrent-file.xml");
    std::fs::write(&torrent_path, b"d8:announce36:http://example.com/announce")
        .unwrap();
    std::fs::write(&xml_path, b"<?xml version=\"1.0\"?>\n").unwrap();

    // A local .torrent file should be detected
    assert!(detector.guess_torrent_file(torrent_path.to_str().unwrap()));
    // An HTTP URL should not be detected as a local torrent file
    assert!(!detector.guess_torrent_file("http://localhost/test.torrent"));
    // A non-torrent file should not be detected
    assert!(!detector.guess_torrent_file(xml_path.to_str().unwrap()));

    let _ = std::fs::remove_file(&torrent_path);
    let _ = std::fs::remove_file(&xml_path);
}

#[test]
fn test_guess_torrent_magnet() {
    let detector = ProtocolDetector::new();
    // A valid magnet link should be detected
    assert!(detector.guess_torrent_magnet(
        "magnet:?xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c"
    ));
    // A bare "magnet:?" without info should not be detected
    assert!(!detector.guess_torrent_magnet("magnet:?"));
}

#[test]
fn test_guess_metalink_file() {
    let detector = ProtocolDetector::new();
    // The C++ test uses the real fixture files from A2_TEST_DIR
    // (test.xml starts with "<?xml", test.torrent starts with 'd').
    // Here equivalent temporary fixtures are created so the test is
    // hermetic.
    let xml_path =
        std::env::temp_dir().join("aria2-rs-test-guess-metalink-file.xml");
    let torrent_path = std::env::temp_dir()
        .join("aria2-rs-test-guess-metalink-file.torrent");
    std::fs::write(&xml_path, b"<?xml version=\"1.0\"?>\n").unwrap();
    std::fs::write(&torrent_path, b"d8:announce36:http://example.com/announce")
        .unwrap();

    // A local .xml file could be a metalink
    assert!(detector.guess_metalink_file(xml_path.to_str().unwrap()));
    // An HTTP URL should not be detected as a local metalink file
    assert!(!detector.guess_metalink_file("http://localhost/test.xml"));
    // A .torrent file should not be detected as metalink
    assert!(!detector.guess_metalink_file(torrent_path.to_str().unwrap()));

    let _ = std::fs::remove_file(&xml_path);
    let _ = std::fs::remove_file(&torrent_path);
}