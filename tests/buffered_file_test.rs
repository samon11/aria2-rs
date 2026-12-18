// Migrated from aria2 BufferedFileTest.cc

use aria2_rs::buffered_file::BufferedFile;
use aria2_rs::io_file::IOFile;

#[test]
fn test_open() {
    let out_dir = std::env::temp_dir().join("aria2_buffered_file_test");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();
    let fname = format!("{}/test_open", out_str);

    // Try to open non-existent file for reading - should not be open
    let _ = std::fs::remove_file(&fname);
    let fail = BufferedFile::new(&fname, "rb");
    assert!(!fail.is_open());

    // Write mode
    let mut wr = BufferedFile::new(&fname, "wb");
    assert!(wr.is_open());
    let msg = b"aria2 rules\nalpha\nbravo\ncharlie";
    assert_eq!(msg.len(), wr.write(msg));
    wr.close();

    // Read mode
    let mut rd = BufferedFile::new(&fname, "rb");
    assert!(rd.is_open());

    let mut buf = [0u8; 256];
    let len = rd.read(&mut buf[..11]);
    assert_eq!(11, len);
    assert_eq!(b"aria2 rules", &buf[..len]);

    // gets: reads "\n"
    let line = rd.gets(256);
    assert!(line.is_some());
    assert_eq!(b"\n", &line.unwrap()[..]);

    // gets: reads "alpha\n"
    let line = rd.gets(256);
    assert!(line.is_some());
    assert_eq!(b"alpha\n", &line.unwrap()[..]);

    // getsn: reads "bravo" (strips newline)
    let line = rd.getsn(256);
    assert!(line.is_some());
    assert_eq!(b"bravo", &line.unwrap()[..]);

    // getsn: reads "charlie" (no trailing newline)
    let line = rd.getsn(256);
    assert!(line.is_some());
    assert_eq!(b"charlie", &line.unwrap()[..]);

    assert!(rd.eof());

    let _ = std::fs::remove_dir_all(&out_dir);
}