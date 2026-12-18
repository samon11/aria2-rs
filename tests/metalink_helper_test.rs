// Integration tests for MetalinkHelper (migrated from aria2 MetalinkHelperTest.cc)

use aria2_rs::metalink::helper::PREF_METALINK_VERSION;
use aria2_rs::metalink::{
    group_entry_by_metaurl_name, parse_and_query, MetalinkEntry, MetalinkMetaurl,
};
use aria2_rs::option::Options;

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

#[test]
fn test_parse_and_query() {
    let option = Options::new();
    let result = parse_and_query(&test_dir("test.xml"), &option).unwrap();
    assert_eq!(5, result.len());
}

#[test]
fn test_parse_and_query_version() {
    let mut option = Options::new();
    option.put(PREF_METALINK_VERSION, "0.5.1");
    let result = parse_and_query(&test_dir("test.xml"), &option).unwrap();
    assert_eq!(1, result.len());
    assert_eq!("aria2-0.5.1.tar.bz2", result[0].get_path());
}

#[test]
fn test_group_entry_by_metaurl_name() {
    let mut entries: Vec<MetalinkEntry> = Vec::new();

    let mut e1 = MetalinkEntry::new();
    e1.version = "1".to_string();
    e1.size_known = true;
    // no name
    e1.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1".to_string(),
        "torrent".to_string(),
        String::new(),
        1,
    ));
    entries.push(e1);

    let mut e2 = MetalinkEntry::new();
    e2.version = "2".to_string();
    e2.size_known = true;
    entries.push(e2);

    let mut e3 = MetalinkEntry::new();
    e3.version = "3".to_string();
    e3.size_known = true;
    e3.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta2".to_string(),
        "torrent".to_string(),
        "f3".to_string(),
        1,
    ));
    entries.push(e3);

    let mut e4 = MetalinkEntry::new();
    e4.version = "4".to_string();
    e4.size_known = true;
    e4.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1".to_string(),
        "torrent".to_string(),
        "f4".to_string(),
        1,
    ));
    entries.push(e4);

    let mut e5 = MetalinkEntry::new();
    e5.version = "5".to_string();
    // no size
    e5.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1".to_string(),
        "torrent".to_string(),
        "f5".to_string(),
        1,
    ));
    entries.push(e5);

    let mut e6 = MetalinkEntry::new();
    e6.version = "6".to_string();
    e6.size_known = true;
    e6.metaurls.push(MetalinkMetaurl::with_params(
        "http://meta1".to_string(),
        "torrent".to_string(),
        "f6".to_string(),
        1,
    ));
    entries.push(e6);

    let result = group_entry_by_metaurl_name(&entries);

    assert_eq!("http://meta1", result[0].0);
    assert_eq!("1", result[0].1[0].version);
    assert_eq!("", result[1].0);
    assert_eq!("2", result[1].1[0].version);
    assert_eq!("http://meta2", result[2].0);
    assert_eq!("3", result[2].1[0].version);
    assert_eq!("http://meta1", result[3].0);
    assert_eq!("4", result[3].1[0].version);
    // e6 merges into e4's group (same metaurl URL, named metaurl, size known)
    assert_eq!("6", result[3].1[1].version);
}