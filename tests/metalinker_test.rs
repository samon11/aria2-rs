// Integration tests for Metalinker (migrated from aria2 MetalinkerTest.cc)

use aria2_rs::metalink::{Metalinker, MetalinkEntry};

#[test]
fn test_query_entry() {
    let mut metalinker = Metalinker::new();
    
    let mut entry1 = MetalinkEntry::new();
    entry1.version = "0.5.2".to_string();
    entry1.languages.push("en-US".to_string());
    entry1.oses.push("Linux-x86".to_string());
    
    let mut entry2 = MetalinkEntry::new();
    entry2.version = "0.5.1".to_string();
    entry2.languages.push("ja-JP".to_string());
    entry2.oses.push("Linux-m68k".to_string());
    
    metalinker.add_entry(entry1);
    metalinker.add_entry(entry2);

    // Query with specific version, language, and OS
    let result = metalinker.query_entry("0.5.1", "ja-JP", "Linux-m68k");
    assert_eq!(1, result.len());
    assert_eq!("0.5.1", result[0].version);
    assert_eq!("ja-JP", result[0].languages[0]);
    assert_eq!("Linux-m68k", result[0].oses[0]);

    // Query with non-existent version
    let result = metalinker.query_entry("0.6.0", "", "");
    assert_eq!(0, result.len());

    // Query with specific version but no language/OS filter
    let result = metalinker.query_entry("0.5.2", "", "");
    assert_eq!(1, result.len());
    assert_eq!("0.5.2", result[0].version);
    assert_eq!("en-US", result[0].languages[0]);
    assert_eq!("Linux-x86", result[0].oses[0]);
}