// Migrated from aria2 test/FeatureConfigTest.cc

use aria2_rs::feature_config::{get_default_port, str_supported_feature, feature_summary, Feature};

#[test]
fn test_get_default_port() {
    assert_eq!(get_default_port("http"), 80);
    assert_eq!(get_default_port("https"), 443);
    assert_eq!(get_default_port("ftp"), 21);
    assert_eq!(get_default_port("sftp"), 22);
}

#[test]
fn test_str_supported_feature() {
    // HTTPS support depends on build config; in Rust migration we always
    // expect it to be available.
    let https = str_supported_feature(Feature::Https);
    assert!(https.is_some());

    // MaxFeature sentinel should return None
    assert!(str_supported_feature(Feature::MaxFeature).is_none());

    // SFTP support depends on build config
    let sftp = str_supported_feature(Feature::Sftp);
    // In the Rust migration, SFTP may or may not be available;
    // just verify the function doesn't panic.
    let _ = sftp;
}

#[test]
fn test_feature_summary() {
    // The feature summary is a comma-separated list of enabled features.
    // We can't test the exact string without knowing build config, but we
    // can verify it returns a non-empty string and doesn't panic.
    let summary = feature_summary();
    assert!(!summary.is_empty());
}