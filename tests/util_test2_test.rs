// Migrated from aria2 test/UtilTest2.cc

//! Test-first migration of the C++ `UtilTest2` suite (44 registered
//! `CPPUNIT_TEST` methods, mirrored 1:1 by the `#[test]` fns below).

use aria2_rs::util;

const ONE_K: i64 = 1024;
const ONE_M: i64 = 1024 * 1024;
const ONE_G: i64 = 1024 * 1024 * 1024;

#[test]
fn test_to_upper() {
    assert_eq!(
        util::to_upper("608cabc0f2fa18c260cafd974516865c772363d5"),
        "608CABC0F2FA18C260CAFD974516865C772363D5"
    );
}

#[test]
fn test_to_lower() {
    assert_eq!(
        util::to_lower("608CABC0F2FA18C260CAFD974516865C772363D5"),
        "608cabc0f2fa18c260cafd974516865c772363d5"
    );
}

#[test]
fn test_uppercase() {
    let mut s = "608cabc0f2fa18c260cafd974516865c772363d5".to_string();
    util::uppercase(&mut s);
    assert_eq!(s, "608CABC0F2FA18C260CAFD974516865C772363D5");
}

#[test]
fn test_lowercase() {
    let mut s = "608CABC0F2FA18C260CAFD974516865C772363D5".to_string();
    util::lowercase(&mut s);
    assert_eq!(s, "608cabc0f2fa18c260cafd974516865c772363d5");
}

#[test]
fn test_percent_decode() {
    let pd = |s: &str| String::from_utf8_lossy(&util::percent_decode(s.as_bytes())).into_owned();
    assert_eq!(
        pd("http://aria2.sourceforge.net/aria2%200.7.0%20docs.html"),
        "http://aria2.sourceforge.net/aria2 0.7.0 docs.html"
    );
    assert_eq!(pd("aria2+aria2"), "aria2+aria2");
    assert_eq!(pd("%5t%20"), "%5t ");
    assert_eq!(pd("%"), "%");
    assert_eq!(pd("%3"), "%3");
    assert_eq!(pd("%2f"), "/");
}

#[test]
fn test_get_real_size() {
    assert_eq!(util::get_real_size("4096M").unwrap(), 4 * ONE_G);
    assert_eq!(util::get_real_size("1K").unwrap(), ONE_K);
    assert_eq!(util::get_real_size("4096m").unwrap(), 4 * ONE_G);
    assert_eq!(util::get_real_size("1k").unwrap(), ONE_K);

    assert!(util::get_real_size("").is_err());
    assert!(util::get_real_size("foo").is_err());
    assert!(util::get_real_size("-1").is_err());
    assert!(util::get_real_size("9223372036854775807K").is_err());
    assert!(util::get_real_size("9223372036854775807M").is_err());
}

#[test]
fn test_abbrev_size() {
    assert_eq!(util::abbrev_size(i64::MAX), "8,589,934,591Gi");
    assert_eq!(util::abbrev_size(4 * ONE_G), "4.0Gi");
    assert_eq!(util::abbrev_size(ONE_K), "1.0Ki");
    assert_eq!(util::abbrev_size(1023), "0.9Ki");
    assert_eq!(util::abbrev_size(511), "511");
    assert_eq!(util::abbrev_size(0), "0");
    assert_eq!(util::abbrev_size(1127), "1.1Ki");
    assert_eq!(util::abbrev_size(1572864), "1.5Mi");
}

#[test]
fn test_to_stream() {
    use aria2_rs::file_entry::FileEntry;
    let entries = vec![
        FileEntry::new("aria2.tar.bz2", 12300, 0),
        FileEntry::new("aria2.txt", 556, 0),
    ];
    let eq = "=".repeat(75);
    let dash = "-".repeat(75);
    let expected = format!(
        "Files:\nidx|path/length\n===+{}\n  1|aria2.tar.bz2\n   |12KiB (12,300)\n---+{}\n  2|aria2.txt\n   |556B (556)\n---+{}\n",
        eq, dash, dash
    );
    assert_eq!(util::to_stream(&entries), expected);
}

#[test]
fn test_is_number() {
    assert!(util::is_number("000"));
    assert!(!util::is_number("a"));
    assert!(!util::is_number("0a"));
    assert!(!util::is_number(""));
    assert!(!util::is_number(" "));
}

#[test]
fn test_is_lowercase() {
    assert!(util::is_lowercase("alpha"));
    assert!(!util::is_lowercase("Alpha"));
    assert!(!util::is_lowercase("1alpha"));
    assert!(!util::is_lowercase(""));
    assert!(!util::is_lowercase(" "));
}

#[test]
fn test_is_uppercase() {
    assert!(util::is_uppercase("ALPHA"));
    assert!(!util::is_uppercase("Alpha"));
    assert!(!util::is_uppercase("1ALPHA"));
    assert!(!util::is_uppercase(""));
    assert!(!util::is_uppercase(" "));
}

#[test]
fn test_mkdirs() {
    let dir = std::env::temp_dir().join("aria2-UtilTest2-testMkdirs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!dir.exists());
    util::mkdirs(dir.to_str().unwrap()).unwrap();
    assert!(dir.is_dir());

    let file = std::env::temp_dir().join("aria2-UtilTest2-testMkdirs-file.txt");
    std::fs::write(&file, b"x").unwrap();
    assert!(file.is_file());
    assert!(util::mkdirs(file.to_str().unwrap()).is_err());

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn test_convert_bitfield() {
    use aria2_rs::bitfield_man::BitfieldMan;
    let total: i64 = 256 * 1024 * 256 + 1; // 67108865
    let mut src = BitfieldMan::new(384 * 1024, total);
    let mut dest = BitfieldMan::new(512 * 1024, total);
    src.set_all_bit();
    src.unset_bit(2); // range [768, 1152) -> dest index [1, 2]
    util::convert_bitfield(&mut dest, &src);

    // Reconstruct the hex representation MSB-first from is_bit_set, since
    // BitfieldMan exposes no raw-bitfield getter.
    let num_piece = dest.count_block();
    let mut hex = String::new();
    for chunk in 0..(num_piece + 7) / 8 {
        let mut byte = 0u8;
        for bit in 0..8 {
            let idx = chunk * 8 + bit;
            if idx < num_piece && dest.is_bit_set(idx) {
                byte |= 0x80 >> bit;
            }
        }
        hex.push_str(&format!("{:02x}", byte));
    }
    assert_eq!(hex, "9fffffffffffffffffffffffffffffff80");
}

#[test]
fn test_parse_int_segments() {
    {
        let mut sgl = util::parse_int_segments("1,3-8,10").unwrap();
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 1);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 3);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 4);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 5);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 6);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 7);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 8);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 10);
        assert!(!sgl.has_next());
        assert_eq!(sgl.next_i32(), 0);
    }
    {
        let mut sgl = util::parse_int_segments(",,,1,,,3,,,").unwrap();
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 1);
        assert!(sgl.has_next());
        assert_eq!(sgl.next_i32(), 3);
        assert!(!sgl.has_next());
    }
}

#[test]
fn test_parse_int_segments_invalid_range() {
    assert!(util::parse_int_segments("-1").is_err());
    assert!(util::parse_int_segments("1-").is_err());
    assert!(util::parse_int_segments("2147483648").is_err());
    assert!(util::parse_int_segments("2147483647-2147483648").is_err());
    assert!(util::parse_int_segments("1-2x").is_err());
    assert!(util::parse_int_segments("3x-4").is_err());
}

#[test]
fn test_parse_int_no_throw() {
    assert_eq!(util::parse_int_no_throw(" -1 "), Some(-1));
    assert_eq!(util::parse_int_no_throw("2147483647"), Some(2147483647));
    assert_eq!(util::parse_int_no_throw("2147483648"), None);
    assert_eq!(util::parse_int_no_throw("-2147483649"), None);
    assert_eq!(util::parse_int_no_throw("12x"), None);
    assert_eq!(util::parse_int_no_throw(""), None);
}

#[test]
fn test_parse_uint_no_throw() {
    assert_eq!(util::parse_uint_no_throw(" 2147483647 "), Some(i32::MAX as u32));
    assert_eq!(util::parse_uint_no_throw("2147483648"), None);
    assert_eq!(util::parse_uint_no_throw("-1"), None);
}

#[test]
fn test_parse_ll_int_no_throw() {
    assert_eq!(
        util::parse_ll_int_no_throw(" 9223372036854775807 "),
        Some(i64::MAX)
    );
    assert_eq!(util::parse_ll_int_no_throw("9223372036854775808"), None);
    assert_eq!(
        util::parse_ll_int_no_throw("-9223372036854775808"),
        Some(i64::MIN)
    );
    assert_eq!(util::parse_ll_int_no_throw("-9223372036854775809"), None);
}

#[test]
fn test_to_string_binary_stream() {
    use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
    use aria2_rs::disk_writer::DiskWriter;
    let mut dw = ByteArrayDiskWriter::new();
    dw.init_and_open_file(0).unwrap();
    let data = vec![b'a'; 16 * 1024 + 256];
    dw.write_data(&data, 0).unwrap();
    let result = util::to_string_binary_stream(&mut dw);
    assert_eq!(result, data);
}

#[test]
fn test_itos() {
    assert_eq!(util::itos(0, false), "0");
    assert_eq!(util::itos(100, true), "100");
    assert_eq!(util::itos(100, false), "100");
    assert_eq!(util::itos(12345, true), "12,345");
    assert_eq!(util::itos(12345, false), "12345");
    assert_eq!(util::itos(-12345, true), "-12,345");
    assert_eq!(util::itos(i64::MAX, true), "9,223,372,036,854,775,807");
    assert_eq!(util::itos(i64::MIN, true), "-9,223,372,036,854,775,808");
}

#[test]
fn test_uitos() {
    assert_eq!(util::uitos(12345, false), "12345");
    // The C++ template performs unsigned-style digit extraction on the
    // negative value, producing this exact quirky string.
    assert_eq!(util::uitos(-12345, false), "/.-,+");
}

#[test]
fn test_ntoh64() {
    let x: u64 = 0xff00ff00ee00ee00;
    if cfg!(target_endian = "little") {
        let y: u64 = 0x00ee00ee00ff00ff;
        assert_eq!(util::ntoh64(x), y);
        assert_eq!(util::hton64(y), x);
    } else {
        assert_eq!(util::ntoh64(x), x);
        assert_eq!(util::hton64(x), x);
    }
}

#[test]
fn test_percent_encode() {
    assert_eq!(
        util::percent_encode(":/?#[]@!%&'()*+,;="),
        "%3A%2F%3F%23%5B%5D%40%21%25%26%27%28%29%2A%2B%2C%3B%3D"
    );
    let unreserved = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    assert_eq!(util::percent_encode(unreserved), unreserved);
    assert_eq!(util::percent_encode("1^A "), "1%5EA%20");
}

#[test]
fn test_percent_encode_mini() {
    assert_eq!(util::percent_encode_mini(&[0x80u8]), "%80");
}

#[test]
fn test_html_escape() {
    assert_eq!(
        util::html_escape("aria2<>\"'util"),
        "aria2&lt;&gt;&quot;&#39;util"
    );
}

#[test]
fn test_join_path() {
    assert_eq!(util::join_path(&["dir1", "dir2", "file"]), "dir1/dir2/file");
    assert_eq!(util::join_path(&["dir", "..", "file"]), "file");
    assert_eq!(util::join_path(&["dir", "..", "..", "file"]), "file");
    assert_eq!(util::join_path(&["dir", ".", "file"]), "dir/file");
    assert_eq!(util::join_path(&[]), "");
    assert_eq!(util::join_path(&["..", "."]), "");
}

#[test]
fn test_parse_index_path() {
    let (idx, path) = util::parse_index_path("1=foo").unwrap();
    assert_eq!(idx, 1);
    assert_eq!(path, "foo");
    assert!(util::parse_index_path("1X=foo").is_err());
    assert!(util::parse_index_path("1=").is_err());
}

#[test]
fn test_create_index_paths() {
    let input = "1=/tmp/myfile\n100=/myhome/mypicture.png\n";
    let m = util::create_index_paths(input).unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(m[0], (1, "/tmp/myfile".to_string()));
    assert_eq!(m[1], (100, "/myhome/mypicture.png".to_string()));
}

#[test]
fn test_generate_random_data() {
    let mut data1 = [0u8; 25];
    util::generate_random_data(&mut data1);
    let mut data2 = [0u8; 25];
    util::generate_random_data(&mut data2);
    assert_ne!(data1, data2);

    let mut counts = [0usize; 256];
    let mut bytes = vec![0u8; 1 << 20];
    for _ in 0..10 {
        util::generate_random_data(&mut bytes);
        for &b in &bytes {
            counts[b as usize] += 1;
        }
    }
    assert_eq!(counts.iter().filter(|&&c| c > 0).count(), 256);

    let mean = (1 << 20) as f64 * 10.0 / 256.0;
    let sq_sum: f64 = counts.iter().map(|&c| (c as f64 - mean).powi(2)).sum();
    let stddev = (sq_sum / 256.0).sqrt();
    assert!(stddev <= 320.0, "stddev too high: {}", stddev);
    assert!(stddev >= 100.0, "stddev too low: {}", stddev);
}

#[test]
fn test_from_hex() {
    let dest = util::from_hex("0011fF").unwrap();
    assert_eq!(dest.len(), 3);
    assert_eq!(dest[0], 0x00);
    assert_eq!(dest[1], 0x11);
    assert_eq!(dest[2], 0xff);

    assert!(util::from_hex("0011f").unwrap().is_empty());
    assert!(util::from_hex("001g").unwrap().is_empty());
}

#[test]
fn test_parse_prioritize_piece_range() {
    use aria2_rs::file_entry::FileEntry;
    let mut f1 = FileEntry::new("file1", 1024, 0);
    let mut f2 = FileEntry::new("file2", 2560, 1);
    f2.set_offset(1024);
    let mut f3 = FileEntry::new("file3", 0, 2);
    f3.set_offset(3584);
    let mut f4 = FileEntry::new("file4", 3584, 3);
    f4.set_offset(3584);
    let entries = vec![f1, f2, f3, f4];
    let piece_length = 1024usize;

    let mut result = Vec::new();
    util::parse_prioritize_piece_range(&mut result, "head=1", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 1, 3]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "tail=1", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 3, 6]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "head=1K", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 1, 3, 4]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "head", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 1, 3, 4]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "tail=1K", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 2, 3, 6]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "tail", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 2, 3, 6]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "head=1,tail=1", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 1, 3, 6]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "head=300M,tail=300M", &entries, piece_length, ONE_K).unwrap();
    assert_eq!(result, vec![0, 1, 2, 3, 4, 5, 6]);
    result.clear();

    util::parse_prioritize_piece_range(&mut result, "", &entries, piece_length, ONE_K).unwrap();
    assert!(result.is_empty());
}

#[test]
fn test_apply_dir() {
    assert_eq!(util::apply_dir("", "pred"), "./pred");
    assert_eq!(util::apply_dir("/", "pred"), "/pred");
    assert_eq!(util::apply_dir(".", "pred"), "./pred");
    assert_eq!(util::apply_dir("/dl", "pred"), "/dl/pred");
}

#[test]
fn test_fix_tainted_basename() {
    assert_eq!(util::fix_tainted_basename("a/b"), "a%2Fb");
    if cfg!(windows) {
        assert_eq!(util::fix_tainted_basename("a\\b"), "a%5Cb");
    } else {
        assert_eq!(util::fix_tainted_basename("a\\b"), "a\\b");
    }
}

#[test]
fn test_is_numeric_host() {
    assert!(util::is_numeric_host("192.168.0.1"));
    assert!(!util::is_numeric_host("aria2.sf.net"));
    assert!(util::is_numeric_host("::1"));
}

#[test]
fn test_detect_dir_traversal() {
    assert!(util::detect_dir_traversal("/foo"));
    assert!(util::detect_dir_traversal("./foo"));
    assert!(util::detect_dir_traversal("../foo"));
    assert!(util::detect_dir_traversal("foo/../bar"));
    assert!(util::detect_dir_traversal("foo/./bar"));
    assert!(util::detect_dir_traversal("foo/."));
    assert!(util::detect_dir_traversal("foo/.."));
    assert!(util::detect_dir_traversal("."));
    assert!(util::detect_dir_traversal(".."));
    assert!(util::detect_dir_traversal("/"));
    assert!(util::detect_dir_traversal("foo/"));
    assert!(util::detect_dir_traversal("\t"));
    assert!(!util::detect_dir_traversal("foo/bar"));
    assert!(!util::detect_dir_traversal("foo"));
}

#[test]
fn test_escape_path() {
    // Build the exact byte sequence: foo, NUL, bar, NUL, 0x01.
    let input = {
        let mut v = b"foo".to_vec();
        v.push(0x00);
        v.extend_from_slice(b"bar");
        v.push(0x00);
        v.push(0x01);
        String::from_utf8_lossy(&v).into_owned()
    };
    assert_eq!(util::escape_path(&input), "foo%00bar%00%01");
    if cfg!(windows) {
        assert_eq!(util::escape_path("foo\\bar"), "foo%5Cbar");
    } else {
        assert_eq!(util::escape_path("foo\\bar"), "foo\\bar");
    }
}

#[test]
fn test_in_same_cidr_block() {
    assert!(util::in_same_cidr_block("192.168.128.1", "192.168.0.1", 16));
    assert!(!util::in_same_cidr_block("192.168.128.1", "192.168.0.1", 17));
    assert!(util::in_same_cidr_block("192.168.0.1", "192.168.0.1", 32));
    assert!(!util::in_same_cidr_block("192.168.0.1", "192.168.0.0", 32));
    assert!(util::in_same_cidr_block("192.168.0.1", "10.0.0.1", 0));
    assert!(util::in_same_cidr_block("2001:db8::2:1", "2001:db0::2:2", 28));
    assert!(!util::in_same_cidr_block("2001:db8::2:1", "2001:db0::2:2", 29));
    assert!(!util::in_same_cidr_block("2001:db8::2:1", "192.168.0.1", 8));
}

#[test]
fn test_is_utf8_string() {
    assert!(util::is_utf8(b"ascii"));
    assert!(util::is_utf8(&util::from_hex("e38193e38293e381abe381a1e381afe4b896e7958c").unwrap()));
    // Shift_JIS data is not valid UTF-8.
    let mut sjis = util::from_hex("90a28a").unwrap();
    sjis.push(b'E');
    assert!(!util::is_utf8(&sjis));
    // UTF8-2
    assert!(util::is_utf8(&util::from_hex("c280").unwrap()));
    assert!(util::is_utf8(&util::from_hex("dfbf").unwrap()));
    // UTF8-3
    for h in ["e0a080", "e0bf80", "e18080", "ec8080", "ed8080", "ed9f80", "ee8080", "ef8080"] {
        assert!(util::is_utf8(&util::from_hex(h).unwrap()), "{}", h);
    }
    // UTF8-4
    for h in ["f0908080", "f0bf8080", "f1808080", "f3808080", "f4808080", "f48f8080"] {
        assert!(util::is_utf8(&util::from_hex(h).unwrap()), "{}", h);
    }
    assert!(util::is_utf8(b""));
    assert!(!util::is_utf8(&util::from_hex("00").unwrap()));
}

#[test]
fn test_next_param() {
    let s1 = "    :a  :  b=c :d=b::::g::";
    let mut pos = 0usize;
    let r = util::next_param(s1, pos, b':').unwrap();
    pos = r.0;
    assert_eq!((r.1.as_str(), r.2.as_str()), ("a", ""));
    let r = util::next_param(s1, pos, b':').unwrap();
    pos = r.0;
    assert_eq!((r.1.as_str(), r.2.as_str()), ("b", "c"));
    let r = util::next_param(s1, pos, b':').unwrap();
    pos = r.0;
    assert_eq!((r.1.as_str(), r.2.as_str()), ("d", "b"));
    let r = util::next_param(s1, pos, b':').unwrap();
    assert_eq!((r.1.as_str(), r.2.as_str()), ("g", ""));

    assert!(util::next_param("", 0, b':').is_none());
    assert!(util::next_param("   ", 0, b':').is_none());
    assert!(util::next_param(":::", 0, b':').is_none());
}

#[test]
fn test_no_proxy_domain_match() {
    assert!(util::no_proxy_domain_match("localhost", "localhost"));
    assert!(util::no_proxy_domain_match("192.168.0.1", "192.168.0.1"));
    assert!(util::no_proxy_domain_match("www.example.org", ".example.org"));
    assert!(!util::no_proxy_domain_match("www.example.org", "example.org"));
    assert!(!util::no_proxy_domain_match("192.168.0.1", "0.1"));
    assert!(!util::no_proxy_domain_match("example.org", "example.com"));
    assert!(!util::no_proxy_domain_match("example.org", "www.example.org"));
}

#[test]
fn test_in_private_address() {
    assert!(!util::in_private_address("localhost"));
    assert!(util::in_private_address("192.168.0.1"));
    assert!(util::in_private_address("10."));
    assert!(!util::in_private_address("172."));
    assert!(!util::in_private_address("172.15.0.0"));
    assert!(util::in_private_address("172.16.0.0"));
    assert!(util::in_private_address("172.31.0.0"));
    assert!(!util::in_private_address("172.32.0.0"));
}

#[test]
fn test_secfmt() {
    assert_eq!(util::secfmt(0), "0s");
    assert_eq!(util::secfmt(1), "1s");
    assert_eq!(util::secfmt(9), "9s");
    assert_eq!(util::secfmt(10), "10s");
    assert_eq!(util::secfmt(60), "1m");
    assert_eq!(util::secfmt(119), "1m59s");
    assert_eq!(util::secfmt(120), "2m");
    assert_eq!(util::secfmt(3599), "59m59s");
    assert_eq!(util::secfmt(3600), "1h");
}

#[test]
fn test_tls_hostname_match() {
    assert!(util::tls_hostname_match("Foo.com", "foo.com"));
    assert!(util::tls_hostname_match("*.a.com", "foo.a.com"));
    assert!(!util::tls_hostname_match("*.a.com", "bar.foo.a.com"));
    assert!(!util::tls_hostname_match("f*.com", "foo.com"));
    assert!(!util::tls_hostname_match("*.com", "bar.com"));
    assert!(util::tls_hostname_match("com", "com"));
    assert!(!util::tls_hostname_match("foo.*", "foo.com"));
    assert!(util::tls_hostname_match("a.foo.com", "A.foo.com"));
    assert!(!util::tls_hostname_match("a.foo.com", "b.foo.com"));
    assert!(!util::tls_hostname_match("*a.foo.com", "a.foo.com"));
    assert!(util::tls_hostname_match("*a.foo.com", "ba.foo.com"));
    assert!(!util::tls_hostname_match("a*.foo.com", "a.foo.com"));
    assert!(util::tls_hostname_match("a*.foo.com", "ab.foo.com"));
    assert!(!util::tls_hostname_match("foo.b*z.foo.com", "foo.baz.foo.com"));
    assert!(util::tls_hostname_match("B*z.foo.com", "bAZ.Foo.com"));
    assert!(!util::tls_hostname_match("b*z.foo.com", "bz.foo.com"));
    assert!(!util::tls_hostname_match("*", "foo"));
    assert!(!util::tls_hostname_match("*", ""));
    assert!(util::tls_hostname_match("", ""));
    assert!(!util::tls_hostname_match("xn--*.a.b", "xn--c.a.b"));
}

#[test]
fn test_parse_double_no_throw() {
    assert_eq!(util::parse_double_no_throw(" 123 "), Some(123.0));
    assert_eq!(util::parse_double_no_throw("3.14"), Some(3.14));
    assert_eq!(util::parse_double_no_throw("-3.14"), Some(-3.14));
    assert_eq!(util::parse_double_no_throw(""), None);
    assert_eq!(util::parse_double_no_throw("123x"), None);
}
