// Migrated from aria2 GZipFileTest.cc

use aria2_rs::file::File;
use aria2_rs::gzip_file::{GZipFile, GZipMode};

#[test]
fn test_open() {
    let out_dir = std::env::temp_dir();
    let test_path = out_dir.join("aria2_GZipFileTest_testOpen.gz");
    let test_path_str = test_path.to_str().unwrap();

    // Remove any leftover file from a previous run.
    let f = File::new(test_path_str);
    f.remove();

    // Opening a non-existent file in READ mode should fail.
    let fail = GZipFile::open(test_path_str, GZipMode::Read);
    assert!(fail.is_err(), "opening non-existent file in READ mode should fail");

    // Open in WRITE mode and write data.
    {
        let mut wr = GZipFile::open(test_path_str, GZipMode::Write)
            .expect("opening in WRITE mode should succeed");
        assert!(wr.is_open());
        let msg = b"aria2 rules\nalpha\nbravo\ncharlie";
        wr.write(msg).expect("write should succeed");
        wr.close().expect("close should succeed");
    }

    // Open in READ mode and verify the content.
    {
        let mut rd = GZipFile::open(test_path_str, GZipMode::Read)
            .expect("opening in READ mode should succeed");
        let mut buf = [0u8; 256];

        // Read exactly 11 bytes: "aria2 rules"
        let len = rd.read(&mut buf[..11]).expect("read should succeed");
        assert_eq!(len, 11);
        assert_eq!(&buf[..len], b"aria2 rules");

        // gets reads a line including the newline: "\n"
        let n = rd.gets(&mut buf).expect("gets should succeed");
        assert!(n > 0);
        assert_eq!(&buf[..n], b"\n");

        // gets reads "alpha\n"
        let n = rd.gets(&mut buf).expect("gets should succeed");
        assert!(n > 0);
        assert_eq!(&buf[..n], b"alpha\n");

        // gets_n reads "bravo" (without newline)
        let n = rd.gets_n(&mut buf).expect("gets_n should succeed");
        assert!(n > 0);
        assert_eq!(&buf[..n], b"bravo");

        // gets_n reads "charlie" (without newline, at EOF)
        let n = rd.gets_n(&mut buf).expect("gets_n should succeed");
        assert!(n > 0);
        assert_eq!(&buf[..n], b"charlie");

        assert!(rd.eof(), "should be at EOF after reading all data");
    }

    // Cleanup.
    let f = File::new(test_path_str);
    f.remove();
}