// Integration tests for MetalinkParserController (migrated from aria2 MetalinkParserControllerTest.cc)

use aria2_rs::metalink::{MetalinkParserController, ResourceType};

#[test]
fn test_entry_transaction() {
    let mut ctrl = MetalinkParserController::new();

    ctrl.new_entry_transaction();
    ctrl.set_file_name_of_entry("aria2.tar.bz2");
    ctrl.set_file_length_of_entry(1_000_000);
    ctrl.set_version_of_entry("1.0");
    ctrl.set_language_of_entry("ja_JP");
    ctrl.set_os_of_entry("Linux");
    ctrl.commit_entry_transaction();
    
    ctrl.new_entry_transaction();
    ctrl.cancel_entry_transaction();
    
    let m = ctrl.get_result();
    assert_eq!(1, m.get_entries().len());
    
    let e = &m.get_entries()[0];
    assert_eq!("aria2.tar.bz2", e.get_path());
    assert_eq!(1_000_000, e.get_length());
    assert_eq!("1.0", e.version);
    assert_eq!("ja_JP", e.languages[0]);
    assert_eq!("Linux", e.oses[0]);
}

#[test]
fn test_resource_transaction() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_resource_transaction();
    ctrl.set_url_of_resource("http://mirror/aria2.tar.bz2");
    ctrl.set_type_of_resource("http");
    ctrl.set_location_of_resource("US");
    ctrl.set_priority_of_resource(100);
    ctrl.set_max_connections_of_resource(1);
    ctrl.commit_entry_transaction();
    
    ctrl.new_entry_transaction();
    ctrl.new_resource_transaction();
    ctrl.cancel_resource_transaction();
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    assert_eq!(2, m.get_entries().len());
    assert_eq!(1, m.get_entries()[0].resources.len());
    assert_eq!(0, m.get_entries()[1].resources.len());

    let res = &m.get_entries()[0].resources[0];
    assert_eq!("http://mirror/aria2.tar.bz2", res.url);
    assert_eq!(ResourceType::Http, res.rtype);
    assert_eq!("US", res.location);
    assert_eq!(100, res.priority);
    assert_eq!(1, res.max_connections);
}

#[test]
fn test_resource_transaction_with_base_uri() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.set_base_uri("http://base/dir/file");
    ctrl.new_entry_transaction();
    ctrl.new_resource_transaction();
    ctrl.set_url_of_resource("aria2.tar.bz2");
    ctrl.commit_resource_transaction();
    
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    assert_eq!(1, m.get_entries()[0].resources.len());
    
    let res = &m.get_entries()[0].resources[0];
    // Should resolve relative URI against base URI
    assert_eq!("http://base/dir/aria2.tar.bz2", res.url);
    assert_eq!(ResourceType::Http, res.rtype);
}

#[test]
fn test_metaurl_transaction() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_metaurl_transaction();
    ctrl.set_url_of_metaurl("http://example.org/chocolate.torrent");
    ctrl.set_mediatype_of_metaurl("torrent");
    ctrl.set_priority_of_metaurl(999);
    ctrl.set_name_of_metaurl("mybirthdaycake");
    ctrl.commit_entry_transaction();
    
    ctrl.new_entry_transaction();
    ctrl.new_metaurl_transaction();
    ctrl.cancel_metaurl_transaction();
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    assert_eq!(2, m.get_entries().len());
    assert_eq!(1, m.get_entries()[0].metaurls.len());
    assert_eq!(0, m.get_entries()[1].metaurls.len());

    let metaurl = &m.get_entries()[0].metaurls[0];
    assert_eq!("http://example.org/chocolate.torrent", metaurl.url);
    assert_eq!("torrent", metaurl.mediatype);
    assert_eq!("mybirthdaycake", metaurl.name);
    assert_eq!(999, metaurl.priority);
}

#[test]
fn test_checksum_transaction() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_checksum_transaction();
    ctrl.set_type_of_checksum("md5");
    ctrl.set_hash_of_checksum("acbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_checksum_transaction();
    ctrl.set_type_of_checksum("md5");
    ctrl.set_hash_of_checksum("badhash");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_checksum_transaction();
    ctrl.cancel_checksum_transaction();
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    
    let md = &m.get_entries()[0].checksum;
    assert!(md.is_some());
    let md = md.as_ref().unwrap();
    assert_eq!("md5", md.get_hash_type());
    assert_eq!("acbd18db4cc2f85cedef654fccc4a4d8", hex::encode(md.get_digest()));

    assert!(m.get_entries()[1].checksum.is_none());
    assert!(m.get_entries()[2].checksum.is_none());
}

#[test]
fn test_chunk_checksum_transaction() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction();
    ctrl.set_type_of_chunk_checksum("md5");
    ctrl.set_length_of_chunk_checksum(256 * 1024);
    ctrl.add_hash_of_chunk_checksum(4, "4cbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.add_hash_of_chunk_checksum(1, "1cbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.add_hash_of_chunk_checksum(3, "3cbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.add_hash_of_chunk_checksum(2, "2cbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.add_hash_of_chunk_checksum(5, "5cbd18db4cc2f85cedef654fccc4a4d8");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction();
    ctrl.set_type_of_chunk_checksum("md5");
    ctrl.set_length_of_chunk_checksum(256 * 1024);
    ctrl.add_hash_of_chunk_checksum(1, "badhash");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction();
    ctrl.cancel_chunk_checksum_transaction();
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    
    let md = &m.get_entries()[0].chunk_checksum;
    assert!(md.is_some());
    let md = md.as_ref().unwrap();
    assert_eq!("md5", md.get_hash_type());
    assert_eq!(256 * 1024, md.get_piece_length());
    assert_eq!(5, md.count_piece_hash());
    
    // Hashes should be sorted by piece index
    assert_eq!("1cbd18db4cc2f85cedef654fccc4a4d8", hex::encode(&md.get_piece_hashes()[0]));
    assert_eq!("2cbd18db4cc2f85cedef654fccc4a4d8", hex::encode(&md.get_piece_hashes()[1]));
    assert_eq!("3cbd18db4cc2f85cedef654fccc4a4d8", hex::encode(&md.get_piece_hashes()[2]));
    assert_eq!("4cbd18db4cc2f85cedef654fccc4a4d8", hex::encode(&md.get_piece_hashes()[3]));
    assert_eq!("5cbd18db4cc2f85cedef654fccc4a4d8", hex::encode(&md.get_piece_hashes()[4]));

    assert!(m.get_entries()[1].chunk_checksum.is_none());
    assert!(m.get_entries()[2].chunk_checksum.is_none());
}

#[test]
fn test_chunk_checksum_transaction_v4() {
    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction_v4();
    ctrl.set_type_of_chunk_checksum_v4("sha-1");
    ctrl.set_length_of_chunk_checksum_v4(256 * 1024);

    ctrl.add_hash_of_chunk_checksum_v4("5bd9f7248df0f3a6a86ab6c95f48787d546efa14");
    ctrl.add_hash_of_chunk_checksum_v4("9413ee70957a09d55704123687478e07f18c7b29");
    ctrl.add_hash_of_chunk_checksum_v4("44213f9f4d59b557314fadcd233232eebcac8012");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction_v4();
    ctrl.set_type_of_chunk_checksum_v4("sha-1");
    ctrl.set_length_of_chunk_checksum_v4(256 * 1024);
    ctrl.add_hash_of_chunk_checksum_v4("5bd9f7248df0f3a6a86ab6c95f48787d546efa14");
    ctrl.add_hash_of_chunk_checksum_v4("badhash");
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_chunk_checksum_transaction_v4();
    ctrl.cancel_chunk_checksum_transaction_v4();
    ctrl.commit_entry_transaction();
    
    let m = ctrl.get_result();
    
    let md = &m.get_entries()[0].chunk_checksum;
    assert!(md.is_some());
    let md = md.as_ref().unwrap();
    assert_eq!("sha-1", md.get_hash_type());
    assert_eq!(256 * 1024, md.get_piece_length());
    assert_eq!(3, md.count_piece_hash());
    
    assert_eq!("5bd9f7248df0f3a6a86ab6c95f48787d546efa14", hex::encode(&md.get_piece_hashes()[0]));
    assert_eq!("9413ee70957a09d55704123687478e07f18c7b29", hex::encode(&md.get_piece_hashes()[1]));
    assert_eq!("44213f9f4d59b557314fadcd233232eebcac8012", hex::encode(&md.get_piece_hashes()[2]));

    assert!(m.get_entries()[1].chunk_checksum.is_none());
    assert!(m.get_entries()[2].chunk_checksum.is_none());
}

#[test]
fn test_signature_transaction() {
    let pgp_signature = "-----BEGIN PGP SIGNATURE-----\n\
                         Version: GnuPG v1.4.9 (GNU/Linux)\n\
                         \n\
                         ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff\n\
                         ffffffffffffffffffffffff\n\
                         fffff\n\
                         -----END PGP SIGNATURE-----\n";

    let mut ctrl = MetalinkParserController::new();
    
    ctrl.new_entry_transaction();
    ctrl.new_signature_transaction();
    ctrl.set_type_of_signature("pgp");
    ctrl.set_file_of_signature("aria2.sig");
    ctrl.set_body_of_signature(pgp_signature);
    ctrl.commit_entry_transaction();

    ctrl.new_entry_transaction();
    ctrl.new_signature_transaction();
    ctrl.cancel_signature_transaction();
    ctrl.commit_entry_transaction();

    let m = ctrl.get_result();
    
    assert_eq!(2, m.get_entries().len());
    
    let sig = m.get_entries()[0].get_signature();
    assert!(sig.is_some());
    let sig = sig.unwrap();
    assert_eq!("pgp", sig.get_type());
    assert_eq!("aria2.sig", sig.get_file());
    assert_eq!(pgp_signature, sig.get_body());

    assert!(m.get_entries()[1].get_signature().is_none());
}