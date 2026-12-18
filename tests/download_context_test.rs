//! Integration tests for DownloadContext module (migrated from DownloadContextTest.cc)

use aria2_rs::download_context::{DownloadContext, FileEntry};
use aria2_rs::seg_list::SegList;

#[test]
fn test_find_file_entry_by_offset() {
    let mut ctx = DownloadContext::new(0, 0);
    
    assert!(ctx.find_file_entry_by_offset(0).is_none());
    
    let file_entries = vec![
        FileEntry::new("file1", 1000, 0),
        FileEntry::new("file2", 0, 1000),
        FileEntry::new("file3", 0, 1000),
        FileEntry::new("file4", 2000, 1000),
        FileEntry::new("file5", 3000, 3000),
        FileEntry::new("file6", 0, 6000),
    ];
    ctx.set_file_entries(file_entries);
    
    assert_eq!(ctx.find_file_entry_by_offset(0).unwrap().get_path(), "file1");
    assert_eq!(ctx.find_file_entry_by_offset(1500).unwrap().get_path(), "file4");
    assert_eq!(ctx.find_file_entry_by_offset(5999).unwrap().get_path(), "file5");
    assert!(ctx.find_file_entry_by_offset(6000).is_none());
}

#[test]
fn test_get_piece_hash() {
    let mut ctx = DownloadContext::new(0, 0);
    
    let piece_hashes = vec![
        "hash1".to_string(),
        "hash2".to_string(),
        "hash3".to_string(),
    ];
    ctx.set_piece_hashes("sha-1", &piece_hashes);
    
    assert_eq!(ctx.get_piece_hash(0), "hash1");
    assert_eq!(ctx.get_piece_hash(3), "");
}

#[test]
fn test_get_num_pieces() {
    let ctx = DownloadContext::with_params(345, 9889, "");
    assert_eq!(ctx.get_num_pieces(), 29);
}

#[test]
fn test_get_base_path() {
    let mut ctx = DownloadContext::with_params(0, 0, "");
    assert_eq!(ctx.get_base_path(), "");
    
    let mut file_entry = FileEntry::new("", 0, 0);
    file_entry.set_path("aria2.tar.bz2");
    ctx.set_file_entries(vec![file_entry]);
    
    assert_eq!(ctx.get_base_path(), "aria2.tar.bz2");
}

#[test]
fn test_set_file_filter() {
    let mut ctx = DownloadContext::new(0, 0);
    
    let mut files = Vec::new();
    for i in 0..10 {
        files.push(FileEntry::new("file", 1, i as i64));
    }
    ctx.set_file_entries(files);
    
    let mut sgl = SegList::<i32>::new_i32();
    // C++ parseIntSegments("2-4,6-8") calls add(a, b + 1), i.e. the
    // segments are half-open: [2, 5) and [6, 9).
    sgl.add_i32(2, 5);
    sgl.add_i32(6, 9);
    sgl.normalize_i32();
    
    ctx.set_file_filter(&sgl);
    
    let res = ctx.get_file_entries();
    assert!(!res[0].is_requested());
    assert!(res[1].is_requested());
    assert!(res[2].is_requested());
    assert!(res[3].is_requested());
    assert!(!res[4].is_requested());
    assert!(res[5].is_requested());
    assert!(res[6].is_requested());
    assert!(res[7].is_requested());
    assert!(!res[8].is_requested());
    assert!(!res[9].is_requested());
}