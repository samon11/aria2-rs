// Integration tests for MetalinkEntry (migrated from aria2 MetalinkEntryTest.cc)

use aria2_rs::metalink::{MetalinkEntry, MetalinkResource, ResourceType};

fn create_test_entry() -> MetalinkEntry {
    let mut entry = MetalinkEntry::new();

    let mut res1 = MetalinkResource::new();
    res1.url = "ftp://myhost/aria2.tar.bz2".to_string();
    res1.rtype = ResourceType::Ftp;
    res1.location = "ro".to_string();
    res1.priority = 50;

    let mut res2 = MetalinkResource::new();
    res2.url = "http://myhost/aria2.tar.bz2".to_string();
    res2.rtype = ResourceType::Http;
    res2.location = "at".to_string();
    res2.priority = 1;

    let mut res3 = MetalinkResource::new();
    res3.url = "http://myhost/aria2.torrent".to_string();
    res3.rtype = ResourceType::Bittorrent;
    res3.location = "al".to_string();
    res3.priority = 40;

    let mut res4 = MetalinkResource::new();
    res4.url = "http://myhost/aria2.ext".to_string();
    res4.rtype = ResourceType::NotSupported;
    res4.location = "ad".to_string();
    res4.priority = 90;

    let mut res5 = MetalinkResource::new();
    res5.url = "https://myhost/aria2.tar.bz2".to_string();
    res5.rtype = ResourceType::Https;
    res5.location = "jp".to_string();
    res5.priority = 10;

    entry.resources.push(res1);
    entry.resources.push(res2);
    entry.resources.push(res3);
    entry.resources.push(res4);
    entry.resources.push(res5);

    entry
}

#[test]
fn test_drop_unsupported_resource() {
    let mut entry = create_test_entry();

    entry.drop_unsupported_resource();

    // In Rust version, we keep all supported types (Ftp, Http, Https, Bittorrent)
    // NotSupported is dropped
    assert_eq!(4, entry.resources.len());
    assert_eq!(ResourceType::Ftp, entry.resources[0].rtype);
    assert_eq!(ResourceType::Http, entry.resources[1].rtype);
    assert_eq!(ResourceType::Bittorrent, entry.resources[2].rtype);
    assert_eq!(ResourceType::Https, entry.resources[3].rtype);
}

#[test]
fn test_reorder_resources_by_priority() {
    let mut entry = create_test_entry();

    entry.reorder_resources_by_priority();

    assert_eq!(1, entry.resources[0].priority);
    assert_eq!(10, entry.resources[1].priority);
    assert_eq!(40, entry.resources[2].priority);
    assert_eq!(50, entry.resources[3].priority);
    assert_eq!(90, entry.resources[4].priority);
}

#[test]
fn test_set_location_priority() {
    let mut entry = create_test_entry();

    let locations = vec!["jp".to_string(), "al".to_string(), "ro".to_string()];

    entry.set_location_priority(&locations, -100);

    assert_eq!("ro", entry.resources[0].location);
    assert_eq!(-50, entry.resources[0].priority);
    assert_eq!("at", entry.resources[1].location);
    assert_eq!(1, entry.resources[1].priority);
    assert_eq!("al", entry.resources[2].location);
    assert_eq!(-60, entry.resources[2].priority);
    assert_eq!("ad", entry.resources[3].location);
    assert_eq!(90, entry.resources[3].priority);
    assert_eq!("jp", entry.resources[4].location);
    assert_eq!(-90, entry.resources[4].priority);
}

#[test]
fn test_set_protocol_priority() {
    let mut entry = create_test_entry();
    entry.set_protocol_priority("http", -1);

    assert_eq!(50, entry.resources[0].priority); // ftp
    assert_eq!(0, entry.resources[1].priority); // http, -1
    assert_eq!(40, entry.resources[2].priority); // bittorrent
    assert_eq!(90, entry.resources[3].priority); // not supported
    assert_eq!(10, entry.resources[4].priority); // https
}