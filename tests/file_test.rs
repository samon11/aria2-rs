// Migrated from aria2 test/FileTest.cc

use aria2_rs::file::File;

/// C++ `testExists`: exercises `File::exists()` on three paths.
#[test]
fn test_exists() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let f = File::new(&format!("{}/FileTest.cc", test_dir));
    assert!(f.exists());

    let f2 = File::new("NonExistentFile_xyz_99999");
    assert!(!f2.exists());

    let d1 = File::new(test_dir);
    assert!(d1.exists());
}

/// C++ `testIsFile`: exercises `File::isFile()` on three paths.
#[test]
fn test_is_file() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let f = File::new(&format!("{}/FileTest.cc", test_dir));
    assert!(f.is_file());

    let f2 = File::new("NonExistentFile_xyz_99999");
    assert!(!f2.is_file());

    let d1 = File::new(test_dir);
    assert!(!d1.is_file());
}

/// C++ `testIsDir`: exercises `File::isDir()` on three paths.
#[test]
fn test_is_dir() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let f = File::new(&format!("{}/FileTest.cc", test_dir));
    assert!(!f.is_dir());

    let f2 = File::new("NonExistentFile_xyz_99999");
    assert!(!f2.is_dir());

    let d1 = File::new(test_dir);
    assert!(d1.is_dir());
}

/// C++ `testRemove`: exercises `File::remove()` for a file and a directory.
#[test]
fn test_remove() {
    let out_dir = std::env::temp_dir().join("aria2_file_test_remove");
    let _ = std::fs::create_dir_all(&out_dir);

    // File case
    let fname = out_dir.join("testregfile.txt");
    let fname_str = fname.to_string_lossy().into_owned();
    // Ensure it doesn't exist
    let _ = std::fs::remove_file(&fname_str);
    std::fs::write(&fname_str, b"").unwrap();
    let f = File::new(&fname_str);
    assert!(f.is_file());
    assert!(f.remove());
    assert!(!f.exists());
    // delete the file again
    assert!(!f.remove());

    // Directory case
    let dirname = out_dir.join("testdir");
    let dirname_str = dirname.to_string_lossy().into_owned();
    let _ = std::fs::remove_dir_all(&dirname_str);
    std::fs::create_dir_all(&dirname_str).unwrap();
    let d = File::new(&dirname_str);
    assert!(d.exists());
    assert!(d.remove());
    assert!(!d.exists());
    // delete the directory again
    assert!(!d.remove());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// C++ `testSize`: checks `File::size()` against a known file.
#[test]
fn test_size() {
    let test_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test");
    let f = File::new(&format!("{}/4096chunk.txt", test_dir));
    assert_eq!(4096, f.size());
}

/// C++ `testMkdir`: exercises `File::mkdirs()` (recursive directory creation).
#[test]
fn test_mkdir() {
    let out_dir = std::env::temp_dir().join("aria2_file_test_mkdir");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    // Case 1
    let dir = format!("{}/test", out_str);
    let d = File::new(&dir);
    if d.exists() {
        assert!(d.remove());
    }
    assert!(!d.exists());
    assert!(d.mkdirs());
    assert!(d.exists());
    assert!(!d.mkdirs());

    // Case 2: redundant slashes
    let dir2 = format!("{}/////test2////", out_str);
    let normalized = format!("{}/test2", out_str);
    let d2 = File::new(&dir2);
    let nd = File::new(&normalized);
    if d2.exists() {
        assert!(d2.remove());
    }
    assert!(!nd.exists());
    assert!(d2.mkdirs());
    assert!(nd.exists());
    assert!(!d2.mkdirs());

    let _ = std::fs::remove_dir_all(&out_dir);
}

/// C++ `testGetDirname`: checks `File::getDirname()` for various inputs.
#[test]
fn test_get_dirname() {
    assert_eq!("/usr", File::new("/usr/lib").get_dirname());
    assert_eq!("/usr", File::new("/usr/").get_dirname());
    assert_eq!(".", File::new("usr").get_dirname());
    assert_eq!("/", File::new("/").get_dirname());
    assert_eq!(".", File::new(".").get_dirname());
    assert_eq!(".", File::new("..").get_dirname());
    assert_eq!("", File::new("").get_dirname());
}

/// C++ `testGetBasename`: checks `File::getBasename()` for various inputs.
#[test]
fn test_get_basename() {
    assert_eq!("lib", File::new("/usr/lib").get_basename());
    assert_eq!("", File::new("/usr/").get_basename());
    assert_eq!("usr", File::new("usr").get_basename());
    assert_eq!("", File::new("/").get_basename());
    assert_eq!(".", File::new(".").get_basename());
    assert_eq!("..", File::new("..").get_basename());
    assert_eq!("", File::new("").get_basename());
}

/// C++ `testRenameTo`: exercises `File::renameTo()`, including the case where
/// the destination already exists.
#[test]
fn test_rename_to() {
    let out_dir = std::env::temp_dir().join("aria2_file_test_rename");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let fname = format!("{}/rename_test.txt", out_str);
    let fname_to = format!("{}/rename_dest.txt", out_str);

    // Create the source file
    std::fs::write(&fname, b"").unwrap();
    // Ensure dest doesn't exist
    let _ = std::fs::remove_file(&fname_to);

    let mut f = File::new(&fname);
    assert!(f.rename_to(&fname_to));
    assert!(f.exists());
    assert!(!File::new(&fname).exists());
    assert_eq!(File::new(&fname_to).get_basename(), f.get_basename());

    // Recreate the original file, then rename onto it
    std::fs::write(&fname, b"").unwrap();
    assert!(f.rename_to(&fname));

    let _ = std::fs::remove_file(&fname_to);
    let _ = std::fs::remove_file(&fname);
    let _ = std::fs::remove_dir_all(&out_dir);
}

/// C++ `testUtime`: exercises `File::utime()` for setting access/modification
/// times, and its failure on a missing file.
#[test]
fn test_utime() {
    let out_dir = std::env::temp_dir().join("aria2_file_test_utime");
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).unwrap();
    let out_str = out_dir.to_string_lossy().into_owned();

    let fname = format!("{}/utime_test", out_str);
    std::fs::write(&fname, b"").unwrap();

    let f = File::new(&fname);
    let atime: i64 = 100000;
    let mtime: i64 = 200000;

    assert!(f.utime(atime, mtime));
    assert_eq!(mtime, f.get_modified_time());

    // Non-existent file
    let not_found = File::new(&format!("{}/utime_not_found", out_str));
    assert!(!not_found.utime(atime, mtime));

    let _ = std::fs::remove_dir_all(&out_dir);
}