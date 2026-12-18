//! Integration tests for SegmentMan module (migrated from SegmentManTest.cc)

use aria2_rs::download_context::{DownloadContext, FileEntry};
use aria2_rs::option::Options;
use aria2_rs::segment_man::{
    SegmentMan, DefaultPieceStorage, UnknownLengthPieceStorage, PeerStat
};
use std::rc::Rc;
use std::cell::RefCell;

#[test]
fn test_null_bitfield() {
    let _option = Options::new();
    let dctx = DownloadContext::new(0, 0);
    let ps = UnknownLengthPieceStorage::new(&dctx);
    let mut segment_man = SegmentMan::new(&dctx, &ps);
    
    let segment = segment_man.get_segment(1, 1024 * 1024);
    assert!(segment.is_some());
    let seg = segment.unwrap();
    assert_eq!(seg.borrow().get_index(), 0);
    assert_eq!(seg.borrow().get_length(), 0);
    assert_eq!(seg.borrow().get_segment_length(), 0);
    assert_eq!(seg.borrow().get_written_length(), 0);
    
    let segment2 = segment_man.get_segment(2, 1024 * 1024);
    assert!(segment2.is_none());
    
    segment_man.cancel_segment(1);
    assert!(segment_man.get_segment(2, 1024 * 1024).is_some());
}

#[test]
fn test_complete_segment() {
    let option = Options::new();
    let piece_length = 1024 * 1024;
    let total_length = 64 * 1024 * 1024;
    let dctx = DownloadContext::with_params(piece_length, total_length as u64, "aria2.tar.bz2");
    let ps = DefaultPieceStorage::new(&dctx, &option);
    
    let mut segment_man = SegmentMan::new(&dctx, &ps);
    
    assert!(segment_man.get_segment_with_index(1, 0).is_some());
    let seg = segment_man.get_segment_with_index(1, 1);
    assert!(seg.is_some());
    assert!(segment_man.get_segment_with_index(1, 2).is_some());
    
    let seg = seg.unwrap();
    seg.borrow_mut().update_written_length(piece_length as i64);
    segment_man.complete_segment(1, &seg);
    
    let mut segments = Vec::new();
    segment_man.get_in_flight_segments(&mut segments, 1);
    assert_eq!(segments.len(), 2);
    assert_eq!(segments[0].borrow().get_index(), 0);
    assert_eq!(segments[1].borrow().get_index(), 2);
}

#[test]
fn test_get_segment_same_file_entry() {
    let option = Options::new();
    let mut dctx = DownloadContext::new(0, 0);
    dctx.set_piece_length(2);
    
    let file_entries = vec![
        FileEntry::new("file1", 3, 0),
        FileEntry::new("file2", 6, 3),
        FileEntry::new("file3", 1, 9),
    ];
    dctx.set_file_entries(file_entries);
    
    let ps = DefaultPieceStorage::new(&dctx, &option);
    let mut segman = SegmentMan::new(&dctx, &ps);
    
    let min_split_size = dctx.get_piece_length() as usize;
    let mut segments = Vec::new();
    
    segman.get_segment_with_files(
        &mut segments,
        1,
        min_split_size,
        &dctx.get_file_entries()[1],
        4,
    );
    
    assert_eq!(segments.len(), 3);
    
    let segment_no1 = segman.get_segment_with_index(2, 1);
    assert!(segment_no1.is_some());
    segment_no1.unwrap().borrow_mut().update_written_length(1);
    segman.cancel_segment(2);
    
    segman.cancel_segment(1);
    segments.clear();
    
    segman.get_segment_with_files(
        &mut segments,
        1,
        min_split_size,
        &dctx.get_file_entries()[1],
        4,
    );
    assert_eq!(segments.len(), 4);
    
    segman.cancel_segment(1);
    let segment_no4 = segman.get_segment_with_index(1, 4);
    assert!(segment_no4.is_some());
    segment_no4.unwrap().borrow_mut().update_written_length(1);
    segman.cancel_segment(1);
    
    segments.clear();
    segman.get_segment_with_files(
        &mut segments,
        1,
        min_split_size,
        &dctx.get_file_entries()[1],
        4,
    );
    assert_eq!(segments.len(), 3);
}

#[test]
fn test_register_peer_stat() {
    let option = Options::new();
    let dctx = DownloadContext::new(0, 0);
    let ps = DefaultPieceStorage::new(&dctx, &option);
    let mut segman = SegmentMan::new(&dctx, &ps);
    
    let p1 = Rc::new(RefCell::new(PeerStat::with_host(0, "host1", "http")));
    segman.register_peer_stat(p1);
    assert_eq!(segman.get_peer_stats().len(), 1);
    
    let p2 = Rc::new(RefCell::new(PeerStat::with_host(0, "host2", "http")));
    segman.register_peer_stat(p2);
    assert_eq!(segman.get_peer_stats().len(), 2);
}

#[test]
fn test_cancel_all_segments() {
    let option = Options::new();
    let piece_length = 1024 * 1024;
    let total_length = 64 * 1024 * 1024;
    let dctx = DownloadContext::with_params(piece_length, total_length as u64, "test");
    let ps = DefaultPieceStorage::new(&dctx, &option);
    let mut segment_man = SegmentMan::new(&dctx, &ps);
    
    assert!(segment_man.get_segment_with_index(1, 0).is_some());
    assert!(segment_man.get_segment_with_index(2, 1).is_some());
    assert!(segment_man.get_segment_with_index(3, 0).is_none());
    assert!(segment_man.get_segment_with_index(4, 1).is_none());
    
    segment_man.cancel_all_segments();
    
    assert!(segment_man.get_segment_with_index(3, 0).is_some());
    assert!(segment_man.get_segment_with_index(4, 1).is_some());
}

#[test]
fn test_get_peer_stat() {
    let option = Options::new();
    let dctx = DownloadContext::new(0, 0);
    let ps = DefaultPieceStorage::new(&dctx, &option);
    let mut segment_man = SegmentMan::new(&dctx, &ps);
    
    let peer_stat1 = Rc::new(RefCell::new(PeerStat::new(1)));
    segment_man.register_peer_stat(Rc::clone(&peer_stat1));
    
    let found = segment_man.get_peer_stat(1);
    assert!(found.is_some());
    assert_eq!(found.unwrap().borrow().get_cuid(), 1);
}

#[test]
fn test_get_clean_segment_if_owner_is_idle() {
    let option = Options::new();
    let piece_length = 1024 * 1024;
    let total_length = 64 * 1024 * 1024;
    let dctx = DownloadContext::with_params(piece_length, total_length as u64, "test");
    let ps = DefaultPieceStorage::new(&dctx, &option);
    let mut segment_man = SegmentMan::new(&dctx, &ps);
    
    let seg1 = segment_man.get_segment_with_index(1, 0);
    assert!(seg1.is_some());
    
    let seg2 = segment_man.get_segment_with_index(2, 1);
    assert!(seg2.is_some());
    seg2.unwrap().borrow_mut().update_written_length(100);
    
    assert!(segment_man.get_clean_segment_if_owner_is_idle(3, 0).is_some());
    
    let peer_stat3 = Rc::new(RefCell::new(PeerStat::new(3)));
    segment_man.register_peer_stat(peer_stat3);
    assert!(segment_man.get_clean_segment_if_owner_is_idle(4, 0).is_some());
    
    let peer_stat4 = Rc::new(RefCell::new(PeerStat::new(4)));
    peer_stat4.borrow_mut().download_start();
    segment_man.register_peer_stat(peer_stat4);
    
    assert!(segment_man.get_clean_segment_if_owner_is_idle(5, 0).is_none());
    assert!(segment_man.get_clean_segment_if_owner_is_idle(5, 1).is_none());
}