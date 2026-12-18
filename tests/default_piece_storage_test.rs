// Migrated from aria2-src/test/DefaultPieceStorageTest.cc
//
// DefaultPieceStorage manages downloaded/missing pieces for a torrent download.
// The implementation lives in aria2_rs::default_piece_storage (also
// re-exported as aria2_rs::bittorrent::piece_storage::DefaultPieceStorage).
// The tests below mirror the C++ test methods with the same inputs and
// expected outputs.
//
// C++ setUp: loads test.torrent via bittorrent::load, creates a Peer at
// 192.168.0.1:6889 with session resources allocated, and uses
// InorderPieceSelector. In C++ that selector is a test-only helper
// (aria2-src/test/InorderPieceSelector.h); it is defined below, mirroring
// that header.

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::bitfield::bitfield as bf;
use aria2_rs::bittorrent::helper;
use aria2_rs::bittorrent::peer::Peer;
use aria2_rs::default_piece_storage::DefaultPieceStorage;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::file_entry::FileEntry;
use aria2_rs::option::Options;
use aria2_rs::piece::Piece;
use aria2_rs::piece_selector::PieceSelector;
use aria2_rs::timer::Timer;

const K: i64 = 1024;
const M: i64 = 1024 * K;

fn test_dir(filename: &str) -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/").to_string() + filename
}

fn setup_option() -> Options {
    let mut option = Options::new();
    option.put("dir", ".");
    option
}

/// Mirrors aria2-src/test/InorderPieceSelector.h (a test-only selector in
/// C++): selects the first set bit of the candidate bitfield.
struct InorderPieceSelector;

impl PieceSelector for InorderPieceSelector {
    fn select(&self, bitfield: &[u8], nbits: usize) -> Option<usize> {
        (0..nbits).find(|&i| bf::test(bitfield, nbits, i))
    }
}

/// Mirrors the C++ test fixture fields: `dctx_` loaded from test.torrent,
/// `peer` (192.168.0.1:6889) with session resources allocated, and the
/// `Option` with PREF_DIR=".".
struct Fixture {
    dctx: DownloadContext,
    peer: Peer,
    option: Options,
}

fn setup() -> Fixture {
    let option = setup_option();
    let mut dctx = DownloadContext::default();
    helper::load(&test_dir("test.torrent"), &mut dctx, &option, None).unwrap();
    let mut peer = Peer::new("192.168.0.1", 6889);
    peer.allocate_session_resource(
        dctx.get_piece_length() as usize,
        dctx.get_total_length() as usize,
    );
    Fixture { dctx, peer, option }
}

/// Mirrors DefaultPieceStorageTest::testGetTotalLength.
///
/// A fresh DefaultPieceStorage loaded from test.torrent (3 pieces of 128 bytes)
/// reports getTotalLength() == 384.
#[test]
fn test_get_total_length() {
    let f = setup();
    let pss = DefaultPieceStorage::new(f.dctx, &f.option);

    assert_eq!(pss.get_total_length(), 384);
}

/// Mirrors DefaultPieceStorageTest::testGetMissingPiece.
///
/// With an InorderPieceSelector and a peer that has all bits set (setAllBitfield),
/// getMissingPiece(peer, 1) returns pieces in order: index=0 (length=128),
/// index=1 (length=128), index=2 (length=128), then None when all pieces are
/// assigned. Each returned piece is marked as used by session 1.
#[test]
fn test_get_missing_piece() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    f.peer.set_all_bitfield();

    let piece = pss.get_missing_piece(&f.peer, 1).unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=0, length=128");
    assert!(piece.borrow().used_by(1));
    let piece = pss.get_missing_piece(&f.peer, 1).unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=1, length=128");
    let piece = pss.get_missing_piece(&f.peer, 1).unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=2, length=128");
    assert!(pss.get_missing_piece(&f.peer, 1).is_none());
}

/// Mirrors DefaultPieceStorageTest::testGetMissingPiece_many.
///
/// getMissingPiece(pieces, 2, peer, 1) requests up to 2 pieces at a time.
/// First call returns 2 pieces (index 0 and 1). After those are assigned,
/// a second call returns 1 piece (index 2).
#[test]
fn test_get_missing_piece_many() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    f.peer.set_all_bitfield();
    let pieces = pss.get_missing_pieces(2, &f.peer, 1);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].borrow().to_string_repr(), "piece: index=0, length=128");
    assert!(pieces[0].borrow().used_by(1));
    assert_eq!(pieces[1].borrow().to_string_repr(), "piece: index=1, length=128");
    let pieces = pss.get_missing_pieces(2, &f.peer, 1);
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].borrow().to_string_repr(), "piece: index=2, length=128");
}

/// Mirrors DefaultPieceStorageTest::testGetMissingPiece_excludedIndexes.
///
/// With endGamePieceNum=0 and excludedIndexes=[1], getMissingPiece(peer,
/// excludedIndexes, 1) returns index=0, then index=2, then None. Piece 1 is
/// skipped because it is excluded.
#[test]
fn test_get_missing_piece_excluded_indexes() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    pss.set_end_game_piece_num(0);

    f.peer.set_all_bitfield();

    let excluded_indexes = vec![1usize];

    let piece = pss
        .get_missing_piece_with_excluded_indexes(&f.peer, &excluded_indexes, 1)
        .unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=0, length=128");

    let piece = pss
        .get_missing_piece_with_excluded_indexes(&f.peer, &excluded_indexes, 1)
        .unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=2, length=128");

    assert!(pss
        .get_missing_piece_with_excluded_indexes(&f.peer, &excluded_indexes, 1)
        .is_none());
}

/// Mirrors DefaultPieceStorageTest::testGetMissingPiece_manyWithExcludedIndexes.
///
/// Combined multi-piece + excluded indexes: getMissingPiece(pieces, 2, peer,
/// excludedIndexes=[1], 1) returns pieces at index 0 and 2. A second call
/// returns an empty vector (all non-excluded pieces assigned).
#[test]
fn test_get_missing_piece_many_with_excluded_indexes() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    f.peer.set_all_bitfield();
    let excluded_indexes = vec![1usize];
    let pieces = pss.get_missing_pieces_with_excluded_indexes(2, &f.peer, &excluded_indexes, 1);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].borrow().to_string_repr(), "piece: index=0, length=128");
    assert_eq!(pieces[1].borrow().to_string_repr(), "piece: index=2, length=128");
    let pieces = pss.get_missing_pieces_with_excluded_indexes(2, &f.peer, &excluded_indexes, 1);
    assert!(pieces.is_empty());
}

/// Mirrors DefaultPieceStorageTest::testGetMissingFastPiece.
///
/// With fast extension enabled and addPeerAllowedIndex(2), getMissingFastPiece
/// returns the allowed piece (index=2, length=128). After that piece is
/// returned, subsequent calls return None.
#[test]
fn test_get_missing_fast_piece() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    pss.set_end_game_piece_num(0);

    f.peer.set_all_bitfield();
    f.peer.set_fast_extension_enabled(true);
    f.peer.add_peer_allowed_index(2);

    let piece = pss.get_missing_fast_piece(&f.peer, 1).unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=2, length=128");

    assert!(pss.get_missing_fast_piece(&f.peer, 1).is_none());
}

/// Mirrors DefaultPieceStorageTest::testGetMissingFastPiece_excludedIndexes.
///
/// With fast extension enabled, allowed indexes {1, 2}, and excludedIndexes=[2],
/// getMissingFastPiece returns index=1. After that, returns None.
#[test]
fn test_get_missing_fast_piece_excluded_indexes() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    pss.set_end_game_piece_num(0);

    f.peer.set_all_bitfield();
    f.peer.set_fast_extension_enabled(true);
    f.peer.add_peer_allowed_index(1);
    f.peer.add_peer_allowed_index(2);

    let excluded_indexes = vec![2usize];

    let piece = pss
        .get_missing_fast_piece_with_excluded_indexes(&f.peer, &excluded_indexes, 1)
        .unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=1, length=128");

    assert!(pss
        .get_missing_fast_piece_with_excluded_indexes(&f.peer, &excluded_indexes, 1)
        .is_none());
}

/// Mirrors DefaultPieceStorageTest::testHasMissingPiece.
///
/// A fresh storage (no bitfield set on peer) reports hasMissingPiece(peer) ==
/// false. After calling peer.setAllBitfield(), hasMissingPiece returns true.
#[test]
fn test_has_missing_piece() {
    let mut f = setup();
    let pss = DefaultPieceStorage::new(f.dctx, &f.option);

    assert!(!pss.has_missing_piece(&f.peer));

    f.peer.set_all_bitfield();

    assert!(pss.has_missing_piece(&f.peer));
}

/// Mirrors DefaultPieceStorageTest::testCompletePiece.
///
/// After getting a missing piece (index=0), completedLength is 0. Calling
/// completePiece marks it done (completedLength=128). Then completing a block
/// on the next piece (completeBlock(0) on index=1) raises completedLength to
/// 256.
#[test]
fn test_complete_piece() {
    let mut f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    pss.set_piece_selector(Box::new(InorderPieceSelector));
    pss.set_end_game_piece_num(0);

    f.peer.set_all_bitfield();

    let piece = pss.get_missing_piece(&f.peer, 1).unwrap();
    assert_eq!(piece.borrow().to_string_repr(), "piece: index=0, length=128");

    assert_eq!(pss.get_completed_length(), 0);

    pss.complete_piece(&piece);

    assert_eq!(pss.get_completed_length(), 128);

    let incomplete_piece = pss.get_missing_piece(&f.peer, 1).unwrap();
    incomplete_piece.borrow_mut().complete_block(0);
    assert_eq!(pss.get_completed_length(), 256);
}

/// Mirrors DefaultPieceStorageTest::testGetPiece.
///
/// getPiece(0) on a fresh storage returns a Piece with index=0, length=128,
/// and pieceComplete() == false.
#[test]
fn test_get_piece() {
    let f = setup();
    let pss = DefaultPieceStorage::new(f.dctx, &f.option);

    let piece_got = pss.get_piece(0).unwrap();
    assert_eq!(piece_got.borrow().get_index(), 0);
    assert_eq!(piece_got.borrow().get_length(), 128);
    assert!(!piece_got.borrow().piece_complete());
}

/// Mirrors DefaultPieceStorageTest::testGetPieceInUsedPieces.
///
/// After creating a Piece(0, 128), completing block 0, and adding it as a used
/// piece, getPiece(0) returns a piece with index=0, length=128, and
/// countCompleteBlock() == 1.
#[test]
fn test_get_piece_in_used_pieces() {
    let f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    let piece = Rc::new(RefCell::new(Piece::new(0, 128)));
    piece.borrow_mut().complete_block(0);
    pss.add_used_piece(Rc::clone(&piece));
    let piece_got = pss.get_piece(0).unwrap();
    assert_eq!(piece_got.borrow().get_index(), 0);
    assert_eq!(piece_got.borrow().get_length(), 128);
    assert_eq!(piece_got.borrow().count_complete_block(), 1);
}

/// Mirrors DefaultPieceStorageTest::testGetPieceCompletedPiece.
///
/// After creating a Piece(0, 128) and calling completePiece on it, getPiece(0)
/// returns a piece with index=0, length=128, and pieceComplete() == true.
#[test]
fn test_get_piece_completed_piece() {
    let f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    let piece = Rc::new(RefCell::new(Piece::new(0, 128)));
    pss.complete_piece(&piece);
    let piece_got = pss.get_piece(0).unwrap();
    assert_eq!(piece_got.borrow().get_index(), 0);
    assert_eq!(piece_got.borrow().get_length(), 128);
    assert!(piece_got.borrow().piece_complete());
}

/// Mirrors DefaultPieceStorageTest::testCancelPiece.
///
/// Creates a DownloadContext with 256KiB piece length and 32*pieceLength total
/// length. Gets a missing piece for session 0, completes block 0, then cancels
/// it for session 1. The next getMissingPiece(0, 2) should return a piece that
/// still has block 0 completed, is used by session 2, and is NOT used by
/// session 1.
#[test]
fn test_cancel_piece() {
    let piece_length: u64 = (256 * K) as u64;
    // Make the number of pieces greater than END_GAME_PIECE_NUM.
    let total_length: u64 = (32 * piece_length as i64) as u64;
    let dctx = DownloadContext::with_params(piece_length, total_length, "src/file1.txt");
    let option = setup_option();
    let mut ps = DefaultPieceStorage::new(dctx, &option);

    let p = ps.get_missing_piece_by_index(0, 1).unwrap();
    p.borrow_mut().complete_block(0);

    ps.cancel_piece(&p, 1);

    let p2 = ps.get_missing_piece_by_index(0, 2).unwrap();

    assert!(p2.borrow().has_block(0));
    assert!(p2.borrow().used_by(2));
    assert!(!p2.borrow().used_by(1));
}

/// Mirrors DefaultPieceStorageTest::testMarkPiecesDone.
///
/// With pieceLength=256KiB and totalLength=4MiB (16 pieces):
/// - markPiecesDone(256KiB*10 + 32KiB + 1) marks pieces 0..9 as done (10 full
///   pieces), completedLength = 256KiB*10 + 32KiB.
/// - markPiecesDone(totalLength) marks all 16 pieces as done.
/// - markPiecesDone(0) resets completedLength to 0.
#[test]
fn test_mark_pieces_done() {
    let piece_length: u64 = (256 * K) as u64;
    let total_length: u64 = (4 * M) as u64;
    let dctx = DownloadContext::new(total_length, piece_length);
    let option = setup_option();
    let mut ps = DefaultPieceStorage::new(dctx, &option);

    ps.mark_pieces_done(piece_length as i64 * 10 + 32 * K + 1);

    let num_pieces = ((total_length + piece_length - 1) / piece_length) as i64;
    for i in 0..10 {
        assert!(ps.has_piece(i));
    }
    for i in 10..num_pieces {
        assert!(!ps.has_piece(i));
    }
    assert_eq!(ps.get_completed_length(), piece_length as i64 * 10 + 32 * K);

    ps.mark_pieces_done(total_length as i64);

    for i in 0..num_pieces {
        assert!(ps.has_piece(i));
    }

    ps.mark_pieces_done(0);
    assert_eq!(ps.get_completed_length(), 0);
}

/// Mirrors DefaultPieceStorageTest::testGetCompletedLength.
///
/// With pieceLength=1MiB and totalLength=256MiB:
/// - Fresh storage: completedLength == 0.
/// - markPiecesDone(250MiB): completedLength == 250MiB.
/// - Adding 2 in-flight pieces (index 250 and 251, each 1MiB with 32 blocks
///   completed = 512KiB each) raises completedLength to 251MiB (only the first
///   in-flight piece's 512KiB counts toward the next MiB boundary).
/// - markPiecesDone(256MiB): completedLength == 256MiB.
#[test]
fn test_get_completed_length() {
    let dctx = DownloadContext::new((256 * M) as u64, M as u64);
    let option = setup_option();
    let mut ps = DefaultPieceStorage::new(dctx, &option);

    assert_eq!(ps.get_completed_length(), 0);

    ps.mark_pieces_done(250 * M);
    assert_eq!(ps.get_completed_length(), 250 * M);

    let mut in_flight_pieces: Vec<Rc<RefCell<Piece>>> = Vec::new();
    for i in 0..2 {
        let p = Rc::new(RefCell::new(Piece::new(250 + i, M)));
        for j in 0..32 {
            p.borrow_mut().complete_block(j);
        }
        in_flight_pieces.push(p);
        assert_eq!(
            in_flight_pieces[i as usize].borrow().get_completed_length(),
            512 * K
        );
    }
    ps.add_in_flight_piece(in_flight_pieces);

    assert_eq!(ps.get_completed_length(), 251 * M);

    ps.mark_pieces_done(256 * M);

    assert_eq!(ps.get_completed_length(), 256 * M);
}

/// Mirrors DefaultPieceStorageTest::testGetFilteredCompletedLength.
///
/// Sets up a DownloadContext with 2 files: "foo" (2MiB) and "bar" (4MiB).
/// File "bar" is marked as not requested (setRequested(false)). Two in-flight
/// pieces are added (piece 1 with block 0 complete, piece 2 with blocks 1,2
/// complete). After setupFileFilter() and completing piece 0, the filtered
/// completed length is pieceLength + 16KiB (1 block of 16KiB from piece 0).
#[test]
fn test_get_filtered_completed_length() {
    let piece_length: i64 = M;
    let mut dctx = DownloadContext::default();
    dctx.set_piece_length(piece_length as u64);
    let foo = FileEntry::new("foo", (2 * piece_length) as u64, 0);
    let mut bar = FileEntry::new("bar", (4 * piece_length) as u64, 2 * piece_length);
    bar.set_requested(false);
    dctx.set_file_entries(vec![foo, bar]);

    let option = setup_option();
    let mut ps = DefaultPieceStorage::new(dctx, &option);
    let p1 = Rc::new(RefCell::new(Piece::new(1, piece_length)));
    p1.borrow_mut().complete_block(0);
    let p2 = Rc::new(RefCell::new(Piece::new(2, piece_length)));
    p2.borrow_mut().complete_block(1);
    p2.borrow_mut().complete_block(2);

    ps.add_in_flight_piece(vec![p1, p2]);
    ps.setup_file_filter();

    let piece = ps.get_missing_piece_by_index(0, 1).unwrap();
    ps.complete_piece(&piece);

    assert_eq!(ps.get_filtered_completed_length(), piece_length + 16 * K);
}

/// Mirrors DefaultPieceStorageTest::testGetNextUsedIndex.
///
/// On a fresh storage, getNextUsedIndex(0) returns 3 (all pieces available).
/// After getMissingPiece(2, 1) (assigning piece index 2), getNextUsedIndex(0)
/// returns 2. After completing that piece, still 2. After getMissingPiece(0, 1),
/// still 2.
#[test]
fn test_get_next_used_index() {
    let f = setup();
    let mut pss = DefaultPieceStorage::new(f.dctx, &f.option);
    assert_eq!(pss.get_next_used_index(0), 3);
    let piece = pss.get_missing_piece_by_index(2, 1).unwrap();
    assert_eq!(pss.get_next_used_index(0), 2);
    pss.complete_piece(&piece);
    assert_eq!(pss.get_next_used_index(0), 2);
    let _piece = pss.get_missing_piece_by_index(0, 1).unwrap();
    assert_eq!(pss.get_next_used_index(0), 2);
}

/// Mirrors DefaultPieceStorageTest::testAdvertisePiece.
///
/// Advertises 5 pieces with various timers. getAdvertisedPieceIndexes with
/// seq=0 returns all 5 indexes [100,101,102,103,104] with lastHaveIndex=5.
/// With seq=3, returns [103,104]. With seq=5, returns empty. After
/// removeAdvertisedPiece(Timer(11s)), only [103,104] remain. After
/// removeAdvertisedPiece(Timer(300s)), lastHaveIndex=0 and no indexes.
#[test]
fn test_advertise_piece() {
    let f = setup();
    let mut ps = DefaultPieceStorage::new(f.dctx, &f.option);

    ps.advertise_piece(1, 100, Timer::from_secs(10));
    ps.advertise_piece(2, 101, Timer::from_secs(11));
    ps.advertise_piece(3, 102, Timer::from_secs(11));
    ps.advertise_piece(1, 103, Timer::from_secs(12));
    ps.advertise_piece(2, 104, Timer::from_secs(100));

    let (res, last_have_index) = ps.get_advertised_piece_indexes(0);
    let ans: Vec<usize> = vec![100, 101, 102, 103, 104];

    assert_eq!(last_have_index, 5);
    assert_eq!(res, ans);

    let (res, last_have_index) = ps.get_advertised_piece_indexes(3);
    let ans: Vec<usize> = vec![103, 104];

    assert_eq!(last_have_index, 5);
    assert_eq!(res.len(), 2);
    assert_eq!(res, ans);

    let (res, last_have_index) = ps.get_advertised_piece_indexes(5);

    assert_eq!(last_have_index, 5);
    assert_eq!(res.len(), 0);

    // remove haves

    ps.remove_advertised_piece(&Timer::from_secs(11));

    let (res, last_have_index) = ps.get_advertised_piece_indexes(0);
    let ans: Vec<usize> = vec![103, 104];

    assert_eq!(last_have_index, 5);
    assert_eq!(res.len(), 2);
    assert_eq!(res, ans);

    ps.remove_advertised_piece(&Timer::from_secs(300));

    let (res, last_have_index) = ps.get_advertised_piece_indexes(0);

    assert_eq!(last_have_index, 0);
    assert_eq!(res.len(), 0);
}