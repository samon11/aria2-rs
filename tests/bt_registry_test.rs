// Migrated from aria2-src/test/BtRegistryTest.cc
//
// C++ BtRegistry maps GID -> BtObject (owning a shared DownloadContext)
// and additionally resolves DownloadContext by info hash. In Rust,
// shared ownership is expressed with Arc.

use aria2_rs::bittorrent::bt_registry::{BtObject, BtRegistry, DownloadContext};
use std::sync::Arc;

fn add_two_download_context(bt_registry: &mut BtRegistry) {
    for (gid, info_hash) in [(1u32, "hash1"), (2u32, "hash2")] {
        let dctx = Arc::new(DownloadContext::new(0, 0));
        let mut bt_object = BtObject::new();
        bt_object.download_context = Some(dctx);
        bt_object.info_hash = info_hash.to_string();
        bt_registry.put(gid, bt_object);
    }
}

#[test]
fn test_get_download_context() {
    let mut bt_registry = BtRegistry::new();
    assert!(bt_registry.get_download_context(1).is_none());

    let dctx = Arc::new(DownloadContext::new(0, 0));
    let mut bt_object = BtObject::new();
    bt_object.download_context = Some(dctx.clone());
    bt_registry.put(1, bt_object);

    let got = bt_registry.get_download_context(1).unwrap();
    assert!(Arc::ptr_eq(&got, &dctx));
}

#[test]
fn test_get_download_context_info_hash() {
    let mut bt_registry = BtRegistry::new();
    add_two_download_context(&mut bt_registry);

    assert!(bt_registry.get_download_context_by_info_hash("hash1").is_some());
    let by_hash = bt_registry.get_download_context_by_info_hash("hash1").unwrap();
    let by_gid = bt_registry.get_download_context(1).unwrap();
    assert!(Arc::ptr_eq(&by_hash, &by_gid));

    assert!(bt_registry
        .get_download_context_by_info_hash("not exists")
        .is_none());
}

#[test]
fn test_get_all_download_context() {
    let mut bt_registry = BtRegistry::new();
    add_two_download_context(&mut bt_registry);

    let result = bt_registry.get_all_download_context();
    assert_eq!(result.len(), 2);
}

#[test]
fn test_remove() {
    let mut bt_registry = BtRegistry::new();
    add_two_download_context(&mut bt_registry);

    assert!(bt_registry.remove(1));
    assert!(bt_registry.get(1).is_none());
    assert!(bt_registry.get(2).is_some());
}

#[test]
fn test_remove_all() {
    let mut bt_registry = BtRegistry::new();
    add_two_download_context(&mut bt_registry);

    bt_registry.remove_all();
    assert!(bt_registry.get(1).is_none());
    assert!(bt_registry.get(2).is_none());
}