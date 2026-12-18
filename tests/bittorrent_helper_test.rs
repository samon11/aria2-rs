// Migrated from aria2-src/test/BittorrentHelperTest.cc
//
// Target library API (expected in aria2_rs::bittorrent::helper):
//   load, load_from_memory, get_info_hash_string, get_torrent_attrs,
//   generate_peer_id, set_static_peer_agent, generate_static_peer_agent,
//   get_static_peer_agent, compute_fast_set, parse_magnet, metadata2_torrent,
//   torrent2_magnet, extract_peer, pack_compact, unpack_compact, check_bitfield,
//   remove_announce_uri, add_announce_uri, adjust_announce_uri,
//   TorrentAttribute, BT_FILE_MODE_SINGLE, BT_FILE_MODE_MULTI

use std::collections::BTreeMap;

use aria2_rs::bittorrent::bencode::{decode, Bencode};
use aria2_rs::bittorrent::helper::{self, TorrentAttribute};
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::option::Options;
use aria2_rs::seg_list::SegList;
use aria2_rs::util::{from_hex, to_hex};

const ONE_K: i64 = 1024;

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

fn setup_option() -> Options {
    let mut option = Options::new();
    option.put("dir", ".");
    option
}

fn load_torrent(filename: &str) -> DownloadContext {
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(&test_dir(filename), &mut dctx, &option, None).unwrap();
    dctx
}

fn load_torrent_with_dir(filename: &str, dir: &str) -> DownloadContext {
    let mut option = Options::new();
    option.put("dir", dir);
    let mut dctx = DownloadContext::default();
    helper::load(&test_dir(filename), &mut dctx, &option, None).unwrap();
    dctx
}

#[test]
fn test_get_info_hash() {
    let dctx = load_torrent("test.torrent");
    let correct_hash = "248d0a1cd08284299de78d5c1ed359bb46717d8c";
    assert_eq!(helper::get_info_hash_string(&dctx), correct_hash);
}

#[test]
fn test_get_piece_hash() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(dctx.get_piece_hash(0), "AAAAAAAAAAAAAAAAAAAA");
    assert_eq!(dctx.get_piece_hash(1), "BBBBBBBBBBBBBBBBBBBB");
    assert_eq!(dctx.get_piece_hash(2), "CCCCCCCCCCCCCCCCCCCC");
    assert_eq!(dctx.get_piece_hash(3), "");
    assert_eq!(dctx.get_piece_hash_type(), "sha-1");
}

#[test]
fn test_get_file_entries() {
    // This is multi-file torrent.
    let mut option = Options::new();
    option.put("dir", ".");
    option.put("max-connection-per-server", "10");
    let mut dctx = DownloadContext::default();
    helper::load(&test_dir("test.torrent"), &mut dctx, &option, None).unwrap();

    let file_entries = dctx.get_file_entries();
    // There are 2 file entries.
    assert_eq!(file_entries.len(), 2);
    let file_entry1 = &file_entries[0];
    assert_eq!(file_entry1.get_path(), "./aria2-test/aria2/src/aria2c");
    assert_eq!(
        file_entry1.get_original_name(),
        "aria2-test/aria2/src/aria2c"
    );
    assert_eq!(file_entry1.get_max_connection_per_server(), 10);
    let file_entry2 = &file_entries[1];
    assert_eq!(file_entry2.get_path(), "./aria2-test/aria2-0.2.2.tar.bz2");
    assert_eq!(file_entry2.get_max_connection_per_server(), 10);
}

#[test]
fn test_get_file_entries_single() {
    // This is single-file torrent.
    let mut option = Options::new();
    option.put("dir", ".");
    option.put("max-connection-per-server", "10");
    let mut dctx = DownloadContext::default();
    helper::load(&test_dir("single.torrent"), &mut dctx, &option, None).unwrap();

    let file_entries = dctx.get_file_entries();
    // There is 1 file entry.
    assert_eq!(file_entries.len(), 1);
    let file_entry1 = &file_entries[0];
    assert_eq!(file_entry1.get_path(), "./aria2-0.8.2.tar.bz2");
    assert_eq!(file_entry1.get_original_name(), "aria2-0.8.2.tar.bz2");
    assert_eq!(file_entry1.get_suffix_path(), "aria2-0.8.2.tar.bz2");
    assert_eq!(file_entry1.get_max_connection_per_server(), 10);
}

#[test]
fn test_get_total_length() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(dctx.get_total_length(), 384);
}

#[test]
fn test_get_total_length_single() {
    let dctx = load_torrent("single.torrent");
    assert_eq!(dctx.get_total_length(), 384);
}

#[test]
fn test_get_file_mode_multi() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(helper::get_torrent_attrs(&dctx).mode, helper::BT_FILE_MODE_MULTI);
}

#[test]
fn test_get_file_mode_single() {
    let dctx = load_torrent("single.torrent");
    assert_eq!(helper::get_torrent_attrs(&dctx).mode, helper::BT_FILE_MODE_SINGLE);
}

#[test]
fn test_get_name_multi() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(helper::get_torrent_attrs(&dctx).name, "aria2-test");
}

#[test]
fn test_get_name_single() {
    let dctx = load_torrent("single.torrent");
    assert_eq!(dctx.get_base_path(), "./aria2-0.8.2.tar.bz2");
    assert_eq!(helper::get_torrent_attrs(&dctx).name, "aria2-0.8.2.tar.bz2");
}

#[test]
fn test_override_name() {
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(
        &test_dir("test.torrent"),
        &mut dctx,
        &option,
        Some("aria2-override.name"),
    )
    .unwrap();
    assert_eq!(dctx.get_base_path(), "./aria2-override.name");
    assert_eq!(
        helper::get_torrent_attrs(&dctx).name,
        "aria2-override.name"
    );
}

#[test]
fn test_get_announce_tier() {
    let dctx = load_torrent("single.torrent");
    let attrs = helper::get_torrent_attrs(&dctx);
    // There is 1 tier.
    assert_eq!(attrs.announce_list.len(), 1);
    assert_eq!(attrs.announce_list[0].len(), 1);
    assert_eq!(attrs.announce_list[0][0], "http://aria.rednoah.com/announce.php");
}

#[test]
fn test_get_announce_tier_announce_list() {
    let dctx = load_torrent("test.torrent");
    let attrs = helper::get_torrent_attrs(&dctx);
    // There are 3 tiers.
    assert_eq!(attrs.announce_list.len(), 3);

    assert_eq!(attrs.announce_list[0].len(), 1);
    assert_eq!(attrs.announce_list[0][0], "http://tracker1");

    assert_eq!(attrs.announce_list[1].len(), 1);
    assert_eq!(attrs.announce_list[1][0], "http://tracker2");

    assert_eq!(attrs.announce_list[2].len(), 1);
    assert_eq!(attrs.announce_list[2][0], "http://tracker3");
}

#[test]
fn test_get_piece_length() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(dctx.get_piece_length(), 128);
}

#[test]
fn test_get_info_hash_as_string() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(
        helper::get_info_hash_string(&dctx),
        "248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
}

#[test]
fn test_get_peer_id() {
    let peer_id = helper::generate_peer_id("aria2-");
    assert!(peer_id.starts_with("aria2-"));
    assert_eq!(peer_id.len(), 20);
}

#[test]
fn test_get_peer_agent() {
    helper::set_static_peer_agent("");
    let peer_agent = helper::generate_static_peer_agent("aria2/-1.-1.-1");
    assert_eq!(peer_agent, "aria2/-1.-1.-1");
    assert_eq!(helper::get_static_peer_agent(), "aria2/-1.-1.-1");
}

#[test]
fn test_compute_fast_set() {
    let mut info_hash = vec![0u8; 20];
    info_hash[0] = 0xff;
    let fast_set_size = 10;
    let mut num_pieces = 1000usize;
    {
        let fast_set =
            helper::compute_fast_set("192.168.0.1", num_pieces, &info_hash, fast_set_size);
        let ans = [686usize, 459, 278, 200, 404, 834, 64, 203, 760, 950];
        assert_eq!(fast_set, ans.to_vec());
    }
    {
        let fast_set =
            helper::compute_fast_set("10.0.0.1", num_pieces, &info_hash, fast_set_size);
        let ans = [568usize, 188, 466, 452, 550, 662, 109, 226, 398, 11];
        assert_eq!(fast_set, ans.to_vec());
    }
    // See when pieces < fastSetSize
    num_pieces = 9;
    {
        let fast_set =
            helper::compute_fast_set("10.0.0.1", num_pieces, &info_hash, fast_set_size);
        let ans = [8usize, 6, 7, 5, 1, 4, 0, 2, 3];
        assert_eq!(fast_set, ans.to_vec());
    }
}

#[test]
fn test_get_file_entries_multi_file_url_list() {
    // This is multi-file torrent.
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(
        &test_dir("url-list-multiFile.torrent"),
        &mut dctx,
        &option,
        None,
    )
    .unwrap();

    let file_entries = dctx.get_file_entries();
    // There are 2 file entries.
    assert_eq!(file_entries.len(), 2);

    let file_entry1 = &file_entries[0];
    assert_eq!(file_entry1.get_path(), "./aria2-test@/aria2@/src@/aria2c@");
    assert_eq!(
        file_entry1.get_suffix_path(),
        "aria2-test@/aria2@/src@/aria2c@"
    );
    let uris1 = file_entry1.get_remaining_uris();
    assert_eq!(uris1.len(), 2);
    assert_eq!(
        uris1[0],
        "http://localhost/dist/aria2-test%40/aria2%40/src%40/aria2c%40"
    );
    assert_eq!(
        uris1[1],
        "http://mirror/dist/aria2-test%40/aria2%40/src%40/aria2c%40"
    );

    let file_entry2 = &file_entries[1];
    assert_eq!(file_entry2.get_path(), "./aria2-test@/aria2-0.2.2.tar.bz2");
    let uris2 = file_entry2.get_remaining_uris();
    assert_eq!(uris2.len(), 2);
    assert_eq!(
        uris2[0],
        "http://localhost/dist/aria2-test%40/aria2-0.2.2.tar.bz2"
    );
    assert_eq!(
        uris2[1],
        "http://mirror/dist/aria2-test%40/aria2-0.2.2.tar.bz2"
    );
}

#[test]
fn test_get_file_entries_single_file_url_list() {
    // This is single-file torrent.
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(
        &test_dir("url-list-singleFile.torrent"),
        &mut dctx,
        &option,
        None,
    )
    .unwrap();

    let file_entries = dctx.get_file_entries();
    // There are 1 file entries.
    assert_eq!(file_entries.len(), 1);

    let file_entry1 = &file_entries[0];
    assert_eq!(file_entry1.get_path(), "./aria2.tar.bz2");
    let uris1 = file_entry1.get_remaining_uris();
    assert_eq!(uris1.len(), 1);
    assert_eq!(uris1[0], "http://localhost/dist/aria2.tar.bz2");
}

#[test]
fn test_get_file_entries_single_file_url_list_ends_with_slash() {
    // This is single-file torrent.
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(
        &test_dir("url-list-singleFileEndsWithSlash.torrent"),
        &mut dctx,
        &option,
        None,
    )
    .unwrap();

    let file_entries = dctx.get_file_entries();
    // There are 1 file entries.
    assert_eq!(file_entries.len(), 1);

    let file_entry1 = &file_entries[0];
    assert_eq!(file_entry1.get_path(), "./aria2@.tar.bz2");
    let uris1 = file_entry1.get_remaining_uris();
    assert_eq!(uris1.len(), 1);
    assert_eq!(uris1[0], "http://localhost/dist/aria2%40.tar.bz2");
}

#[test]
fn test_load_from_memory_multi_file_non_utf8_path() {
    let mut file_dict = BTreeMap::new();
    file_dict.insert(b"length".to_vec(), Bencode::Integer(ONE_K));
    file_dict.insert(
        b"path".to_vec(),
        Bencode::List(vec![
            Bencode::ByteArray(b"path".to_vec()),
            Bencode::ByteArray(vec![0x90, 0xa2, 0x8a, b'E']),
        ]),
    );

    let mut info = BTreeMap::new();
    info.insert(b"files".to_vec(), Bencode::List(vec![Bencode::Dict(file_dict)]));
    info.insert(b"piece length".to_vec(), Bencode::Integer(ONE_K));
    info.insert(
        b"pieces".to_vec(),
        Bencode::ByteArray(b"01234567890123456789".to_vec()),
    );
    let mut name = vec![0x1bu8];
    name.extend_from_slice(b"$B%O%m!<");
    name.push(0x1bu8);
    name.extend_from_slice(b"(B");
    info.insert(b"name".to_vec(), Bencode::ByteArray(name));

    let mut root = BTreeMap::new();
    root.insert(b"info".to_vec(), Bencode::Dict(info));
    let data = Bencode::Dict(root).encode();

    let option = setup_option();
    let mut dctx = DownloadContext::default();
    // C++ passes defaultName="default" with an empty overrideName; the Rust
    // API's name parameter is the overrideName, so pass None to keep the
    // torrent's own (non-UTF-8) name.
    helper::load_from_memory(&data, &mut dctx, &option, None).unwrap();

    let fe = dctx.get_first_file_entry().unwrap();
    assert_eq!(
        fe.get_path(),
        "./%1B%24B%25O%25m%21%3C%1B%28B/path/%90%A2%8AE"
    );
    assert_eq!(
        fe.get_suffix_path(),
        "%1B%24B%25O%25m%21%3C%1B%28B/path/%90%A2%8AE"
    );
    assert_eq!(dctx.get_base_path(), "./%1B%24B%25O%25m%21%3C%1B%28B");
}

#[test]
fn test_load_from_memory_single_file_non_utf8_path() {
    let mut info = BTreeMap::new();
    info.insert(b"piece length".to_vec(), Bencode::Integer(ONE_K));
    info.insert(
        b"pieces".to_vec(),
        Bencode::ByteArray(b"01234567890123456789".to_vec()),
    );
    let mut name = vec![0x90u8, 0xa2, 0x8a];
    name.push(b'E');
    info.insert(b"name".to_vec(), Bencode::ByteArray(name));
    info.insert(b"length".to_vec(), Bencode::Integer(ONE_K));

    let mut root = BTreeMap::new();
    root.insert(b"info".to_vec(), Bencode::Dict(info));
    let data = Bencode::Dict(root).encode();

    let option = setup_option();
    let mut dctx = DownloadContext::default();
    // C++ passes defaultName="default" with an empty overrideName; the Rust
    // API's name parameter is the overrideName, so pass None to keep the
    // torrent's own (non-UTF-8) name.
    helper::load_from_memory(&data, &mut dctx, &option, None).unwrap();

    let fe = dctx.get_first_file_entry().unwrap();
    assert_eq!(fe.get_path(), "./%90%A2%8AE");
    assert_eq!(fe.get_suffix_path(), "%90%A2%8AE");
}

const MEMORY_TORRENT: &str = concat!(
    "d8:announce36:http://aria.rednoah.com/",
    "announce.php13:announce-listll16:http://tracker1 ",
    "el15:http://tracker2el15:http://",
    "tracker3ee7:comment17:REDNOAH.COM RULES13:creation ",
    "datei1123456789e4:infod5:filesld6:lengthi284e4:pathl5:",
    "aria23:src6:aria2ceed6:lengthi100e4:pathl19:aria2-0.2.",
    "2.tar.bz2eee4:name10:aria2-test12:piece ",
    "lengthi128e6:pieces60:",
    "AAAAAAAAAAAAAAAAAAAABBBBBBBBBBBBBBBBBBBBCCCCCCCCCCCCCCC",
    "CCCCCee"
);

#[test]
fn test_load_from_memory() {
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load_from_memory(MEMORY_TORRENT.as_bytes(), &mut dctx, &option, Some("default"))
        .unwrap();

    let correct_hash = "248d0a1cd08284299de78d5c1ed359bb46717d8c";
    assert_eq!(helper::get_info_hash_string(&dctx), correct_hash);
}

#[test]
fn test_load_from_memory_something_missing() {
    // pieces missing
    let memory = concat!(
        "d8:announce36:http://aria.rednoah.com/",
        "announce.php4:infod4:name13:aria2.tar.bz26:",
        "lengthi262144eee"
    );
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    assert!(helper::load_from_memory(
        memory.as_bytes(),
        &mut dctx,
        &option,
        Some("default")
    )
    .is_err());
}

#[test]
fn test_load_from_memory_override_name() {
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load_from_memory(
        MEMORY_TORRENT.as_bytes(),
        &mut dctx,
        &option,
        Some("aria2-override.name"),
    )
    .unwrap();

    assert_eq!(
        helper::get_torrent_attrs(&dctx).name,
        "aria2-override.name"
    );
}

#[test]
fn test_load_from_memory_multi_file_dir_traversal() {
    let memory = concat!(
        "d8:announce27:http://example.com/",
        "announce4:infod5:filesld6:lengthi262144e4:pathl7:../",
        "dir14:dir28:file.imgeee4:name14:../name1/name212:piece ",
        "lengthi262144e6:pieces20:00000000000000000000ee"
    );

    let option = setup_option();
    let mut dctx = DownloadContext::default();
    assert!(helper::load_from_memory(
        memory.as_bytes(),
        &mut dctx,
        &option,
        Some("default")
    )
    .is_err());
}

#[test]
fn test_load_from_memory_single_file_dir_traversal() {
    let memory = concat!(
        "d8:announce27:http://example.com/",
        "announce4:infod4:name14:../name1/",
        "name26:lengthi262144e12:piece ",
        "lengthi262144e6:pieces20:00000000000000000000ee"
    );

    let option = setup_option();
    let mut dctx = DownloadContext::default();
    // The C++ test only requires that this either succeeds or throws a
    // RecoverableException; accept either outcome.
    let _ = helper::load_from_memory(
        memory.as_bytes(),
        &mut dctx,
        &option,
        Some("default"),
    );
}

#[test]
fn test_get_nodes() {
    {
        let memory = concat!(
            "d5:nodesl",
            "l11:192.168.0.1i6881ee",
            "l11:192.168.0.2i6882ee",
            "e4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        )
        .unwrap();

        let attrs = helper::get_torrent_attrs(&dctx);
        assert_eq!(attrs.nodes.len(), 2);
        assert_eq!(attrs.nodes[0].0, "192.168.0.1");
        assert_eq!(attrs.nodes[0].1, 6881);
        assert_eq!(attrs.nodes[1].0, "192.168.0.2");
        assert_eq!(attrs.nodes[1].1, 6882);
    }
    {
        // empty hostname
        let memory = concat!(
            "d5:nodesl",
            "l1: i6881ee",
            "l11:192.168.0.2i6882ee",
            "e4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        )
        .unwrap();

        let attrs = helper::get_torrent_attrs(&dctx);
        assert_eq!(attrs.nodes.len(), 1);
        assert_eq!(attrs.nodes[0].0, "192.168.0.2");
        assert_eq!(attrs.nodes[0].1, 6882);
    }
    {
        // bad port
        let memory = concat!(
            "d5:nodesl",
            "l11:192.168.0.11:xe",
            "l11:192.168.0.2i6882ee",
            "e4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        )
        .unwrap();

        let attrs = helper::get_torrent_attrs(&dctx);
        assert_eq!(attrs.nodes.len(), 1);
        assert_eq!(attrs.nodes[0].0, "192.168.0.2");
        assert_eq!(attrs.nodes[0].1, 6882);
    }
    {
        // port missing
        let memory = concat!(
            "d5:nodesl",
            "l11:192.168.0.1e",
            "l11:192.168.0.2i6882ee",
            "e4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        )
        .unwrap();

        let attrs = helper::get_torrent_attrs(&dctx);
        assert_eq!(attrs.nodes.len(), 1);
        assert_eq!(attrs.nodes[0].0, "192.168.0.2");
        assert_eq!(attrs.nodes[0].1, 6882);
    }
    {
        // nodes is not a list
        let memory = concat!(
            "d5:nodes",
            "l11:192.168.0.1e",
            "4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        let _ = helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        );
    }
    {
        // the element of node is not a byte string
        let memory = concat!(
            "d5:nodesl",
            "ll11:192.168.0.1i6881eee",
            "l11:192.168.0.2i6882ee",
            "e4:infod4:name13:aria2.tar.bz26:lengthi262144e",
            "12:piece lengthi262144e",
            "6:pieces20:AAAAAAAAAAAAAAAAAAAA",
            "ee"
        );
        let option = setup_option();
        let mut dctx = DownloadContext::default();
        let _ = helper::load_from_memory(
            memory.as_bytes(),
            &mut dctx,
            &option,
            Some("default"),
        );
    }
}

#[test]
fn test_get_base_path() {
    let option = setup_option();
    let mut single_ctx = DownloadContext::default();
    helper::load(&test_dir("single.torrent"), &mut single_ctx, &option, None).unwrap();
    single_ctx.set_file_path_with_index(1, "new-path");
    assert_eq!(single_ctx.get_base_path(), "new-path");

    let multi_ctx = load_torrent_with_dir("test.torrent", "downloads");
    assert_eq!(multi_ctx.get_base_path(), "downloads/aria2-test");
}

#[test]
fn test_set_file_filter_single() {
    let mut dctx = load_torrent("single.torrent");

    assert!(dctx.get_first_file_entry().unwrap().is_requested());

    dctx.set_file_filter(&SegList::new_i32());
    assert!(dctx.get_first_file_entry().unwrap().is_requested());

    let mut seg = SegList::new_i32();
    seg.add_i32(1, 2);
    dctx.set_file_filter(&seg);
    assert!(dctx.get_first_file_entry().unwrap().is_requested());

    // For single file torrent, file is always selected whatever range
    // is passed.
    let mut seg = SegList::new_i32();
    seg.add_i32(2, 3);
    dctx.set_file_filter(&seg);
    assert!(dctx.get_first_file_entry().unwrap().is_requested());
}

#[test]
fn test_set_file_filter_multi() {
    let mut dctx = load_torrent("test.torrent");

    assert!(dctx.get_file_entries()[0].is_requested());
    assert!(dctx.get_file_entries()[1].is_requested());

    dctx.set_file_filter(&SegList::new_i32());
    assert!(dctx.get_file_entries()[0].is_requested());
    assert!(dctx.get_file_entries()[1].is_requested());

    // C++ uses util::parseIntSegments("a,b"), which is inclusive on both
    // ends: it calls add(a, b + 1), i.e. the segments are half-open.
    let mut seg = SegList::new_i32();
    seg.add_i32(2, 4);
    dctx.set_file_filter(&seg);
    assert!(!dctx.get_file_entries()[0].is_requested());
    assert!(dctx.get_file_entries()[1].is_requested());

    let mut seg = SegList::new_i32();
    seg.add_i32(3, 5);
    dctx.set_file_filter(&seg);
    assert!(!dctx.get_file_entries()[0].is_requested());
    assert!(!dctx.get_file_entries()[1].is_requested());

    let mut seg = SegList::new_i32();
    seg.add_i32(1, 3);
    dctx.set_file_filter(&seg);
    assert!(dctx.get_file_entries()[0].is_requested());
    assert!(dctx.get_file_entries()[1].is_requested());
}

#[test]
fn test_utf8_torrent() {
    let dctx = load_torrent("utf8.torrent");
    assert_eq!(helper::get_torrent_attrs(&dctx).name, "name in utf-8");
    assert_eq!(
        dctx.get_first_file_entry().unwrap().get_path(),
        "./name in utf-8/path in utf-8"
    );
    assert_eq!(
        helper::get_torrent_attrs(&dctx).comment,
        "This is utf8 comment."
    );
}

#[test]
fn test_etc() {
    let dctx = load_torrent("test.torrent");
    assert_eq!(helper::get_torrent_attrs(&dctx).comment, "REDNOAH.COM RULES");
    assert_eq!(helper::get_torrent_attrs(&dctx).created_by, "aria2");
    assert_eq!(helper::get_torrent_attrs(&dctx).creation_date, 1123456789);
}

#[test]
fn test_check_bitfield() {
    let mut bitfield = [0xffu8, 0xe0];
    assert!(helper::check_bitfield(&bitfield, 11).is_ok());
    assert!(helper::check_bitfield(&bitfield, 17).is_err());
    // Change last byte
    bitfield[1] = 0xf0;
    assert!(helper::check_bitfield(&bitfield, 11).is_err());
}

#[test]
fn test_metadata() {
    let dctx = load_torrent("test.torrent");
    let torrent_data = std::fs::read(test_dir("test.torrent")).unwrap();
    let tr = decode(&torrent_data).unwrap();
    let info_dic = tr.get(b"info").unwrap().clone();
    let metadata = info_dic.encode();
    let attrs = helper::get_torrent_attrs(&dctx);
    assert_eq!(metadata, attrs.metadata);
    assert_eq!(metadata.len(), attrs.metadata_size);
}

#[test]
fn test_parse_magnet() {
    let magnet = concat!(
        "magnet:?xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c&dn=aria2",
        "&tr=http://tracker1&tr=http://tracker2"
    );
    let attrs = helper::parse_magnet(magnet).unwrap();
    assert_eq!(
        to_hex(&attrs.info_hash),
        "248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
    assert_eq!(attrs.name, "[METADATA]aria2");
    assert_eq!(attrs.announce_list.len(), 2);
    assert_eq!(attrs.announce_list[0][0], "http://tracker1");
    assert_eq!(attrs.announce_list[1][0], "http://tracker2");

    let magnet = "magnet:?xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c";
    let attrs = helper::parse_magnet(magnet).unwrap();
    assert_eq!(
        attrs.name,
        "[METADATA]248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
    assert!(attrs.announce_list.is_empty());

    let magnet = concat!(
        "magnet:?xt=urn:sha1:7899bdb90a026c746f3cbc10839dd9b2a2a3e985&",
        "xt=urn:btih:248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
    let attrs = helper::parse_magnet(magnet).unwrap();
    assert_eq!(
        to_hex(&attrs.info_hash),
        "248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
}

#[test]
fn test_parse_magnet_base32() {
    let info_hash = "248d0a1cd08284299de78d5c1ed359bb46717d8c";
    let base32_info_hash = aria2_rs::base32::encode(&from_hex(info_hash).unwrap());
    let magnet = format!("magnet:?xt=urn:btih:{}&dn=aria2", base32_info_hash);
    let attrs = helper::parse_magnet(&magnet).unwrap();
    assert_eq!(
        to_hex(&attrs.info_hash),
        "248d0a1cd08284299de78d5c1ed359bb46717d8c"
    );
}

#[test]
fn test_metadata2_torrent() {
    let mut attrs = TorrentAttribute::default();
    let metadata = "METADATA";
    assert_eq!(
        helper::metadata2_torrent(metadata, &mut attrs),
        "d4:infoMETADATAe"
    );
    attrs
        .announce_list
        .push(vec!["http://localhost/announce".to_string()]);
    assert_eq!(
        helper::metadata2_torrent(metadata, &mut attrs),
        "d13:announce-listll25:http://localhost/announceee4:infoMETADATAe"
    );
}

#[test]
fn test_torrent2_magnet() {
    let dctx = load_torrent("test.torrent");
    let attrs = helper::get_torrent_attrs(&dctx);
    assert_eq!(
        helper::torrent2_magnet(&attrs),
        concat!(
            "magnet:?xt=urn:btih:248D0A1CD08284299DE78D5C1ED359BB46717D8C",
            "&dn=aria2-test",
            "&tr=http%3A%2F%2Ftracker1",
            "&tr=http%3A%2F%2Ftracker2",
            "&tr=http%3A%2F%2Ftracker3"
        )
    );
}

#[test]
fn test_extract_peer_from_string() {
    // C++ builds "36:" + fromHex(hextext); the hex text must be decoded to
    // raw bytes before bencode-encoding.
    let mut hextext = "100210354527354678541237324732171ae1".to_string();
    hextext += "20010db8bd0501d2288a1fc0000110ee1ae2";
    let raw = from_hex(&hextext).unwrap();
    let mut peersstr = b"36:".to_vec();
    peersstr.extend_from_slice(&raw);
    let value = decode(&peersstr).unwrap();
    let mut peers: Vec<Peer> = Vec::new();
    helper::extract_peer(&value, true, &mut peers).unwrap();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0].get_ip(), "1002:1035:4527:3546:7854:1237:3247:3217");
    assert_eq!(peers[0].get_port(), 6881);
    assert_eq!(peers[1].get_ip(), "2001:db8:bd05:1d2:288a:1fc0:1:10ee");
    assert_eq!(peers[1].get_port(), 6882);

    let mut hextext = "c0a800011ae1".to_string();
    hextext += "c0a800021ae2";
    let raw = from_hex(&hextext).unwrap();
    let mut peersstr = b"12:".to_vec();
    peersstr.extend_from_slice(&raw);
    let value = decode(&peersstr).unwrap();
    let mut peers: Vec<Peer> = Vec::new();
    helper::extract_peer(&value, false, &mut peers).unwrap();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0].get_ip(), "192.168.0.1");
    assert_eq!(peers[0].get_port(), 6881);
    assert_eq!(peers[1].get_ip(), "192.168.0.2");
    assert_eq!(peers[1].get_port(), 6882);
}

#[test]
fn test_extract_peer_from_list() {
    let peers_string = concat!(
        "d5:peersld2:ip11:192.168.0.17:peer id20:aria2-00000000000000",
        "4:porti2006eeee"
    );
    let dict = decode(peers_string.as_bytes()).unwrap();

    let mut peers: Vec<Peer> = Vec::new();
    helper::extract_peer(dict.get(b"peers").unwrap(), false, &mut peers).unwrap();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].get_ip(), "192.168.0.1");
    assert_eq!(peers[0].get_port(), 2006);
}

#[test]
fn test_extract_2_peers_from_list() {
    let peers_string = concat!(
        "d5:peersld2:ip11:192.168.0.17:peer id20:aria2-00000000000000",
        "4:porti65535eed2:ip11:192.168.0.27:peer id20:aria2-00000000000000",
        "4:porti2007eeee"
    );
    let dict = decode(peers_string.as_bytes()).unwrap();

    let mut peers: Vec<Peer> = Vec::new();
    helper::extract_peer(dict.get(b"peers").unwrap(), false, &mut peers).unwrap();
    assert_eq!(peers.len(), 2);
    assert_eq!(peers[0].get_ip(), "192.168.0.1");
    assert_eq!(peers[0].get_port(), 65535);
    assert_eq!(peers[1].get_ip(), "192.168.0.2");
    assert_eq!(peers[1].get_port(), 2007);
}

#[test]
fn test_packcompact() {
    let mut compact = [0u8; 18];
    let len = helper::pack_compact(&mut compact, "1002:1035:4527:3546:7854:1237:3247:3217", 6881);
    assert_eq!(len, 18);
    assert_eq!(
        to_hex(&compact),
        "100210354527354678541237324732171ae1"
    );

    assert_eq!(helper::pack_compact(&mut compact, "192.168.0.1", 6881), 6);
    assert_eq!(to_hex(&compact[..6]), "c0a800011ae1");

    assert_eq!(helper::pack_compact(&mut compact, "badaddr", 6881), 0);
}

#[test]
fn test_unpackcompact() {
    let compact6 = [
        0x10, 0x02, 0x10, 0x35, 0x45, 0x27, 0x35, 0x46, 0x78, 0x54, 0x12, 0x37, 0x32, 0x47, 0x32,
        0x17, 0x1A, 0xE1,
    ];
    let p = helper::unpack_compact(&compact6, true);
    assert_eq!(p.0, "1002:1035:4527:3546:7854:1237:3247:3217");
    assert_eq!(p.1, 6881);

    let compact = [0xC0u8, 0xa8, 0x00, 0x01, 0x1A, 0xE1];
    let p = helper::unpack_compact(&compact, false);
    assert_eq!(p.0, "192.168.0.1");
    assert_eq!(p.1, 6881);
}

#[test]
fn test_remove_announce_uri() {
    let mut attrs = TorrentAttribute::default();
    attrs.announce_list.push(vec!["http://host1/announce".to_string()]);
    attrs.announce_list.push(vec![
        "http://host2/announce".to_string(),
        "http://host3/announce".to_string(),
    ]);

    let remove_uris = vec!["http://host1/announce", "http://host2/announce"];
    helper::remove_announce_uri(&mut attrs, &remove_uris);
    assert_eq!(attrs.announce_list.len(), 1);
    assert_eq!(attrs.announce_list[0][0], "http://host3/announce");

    let remove_uris = vec!["*"];
    helper::remove_announce_uri(&mut attrs, &remove_uris);
    assert!(attrs.announce_list.is_empty());
}

#[test]
fn test_add_announce_uri() {
    let mut attrs = TorrentAttribute::default();
    let add_uris = vec!["http://host1/announce", "http://host2/announce"];
    helper::add_announce_uri(&mut attrs, &add_uris);
    assert_eq!(attrs.announce_list.len(), 2);

    assert_eq!(attrs.announce_list[0].len(), 1);
    assert_eq!(attrs.announce_list[0][0], "http://host1/announce");

    assert_eq!(attrs.announce_list[1].len(), 1);
    assert_eq!(attrs.announce_list[1][0], "http://host2/announce");
}

#[test]
fn test_adjust_announce_uri() {
    let mut attrs = TorrentAttribute::default();
    attrs.announce_list.push(vec!["http://host1/announce".to_string()]);
    attrs.announce_list.push(vec![
        "http://host2/announce".to_string(),
        "http://host3/announce".to_string(),
    ]);

    let mut option = Options::new();
    option.put("bt-tracker", "http://host1/announce,http://host4/announce");
    option.put(
        "bt-exclude-tracker",
        "http://host1/announce,http://host2/announce",
    );
    helper::adjust_announce_uri(&mut attrs, &option);

    assert_eq!(attrs.announce_list.len(), 3);

    assert_eq!(attrs.announce_list[0].len(), 1);
    assert_eq!(attrs.announce_list[0][0], "http://host3/announce");

    assert_eq!(attrs.announce_list[1].len(), 1);
    assert_eq!(attrs.announce_list[1][0], "http://host1/announce");

    assert_eq!(attrs.announce_list[2].len(), 1);
    assert_eq!(attrs.announce_list[2][0], "http://host4/announce");
}