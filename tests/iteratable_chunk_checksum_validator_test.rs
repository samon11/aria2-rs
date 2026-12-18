// Migrated from aria2 test/IteratableChunkChecksumValidatorTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::default_piece_storage::DefaultPieceStorage;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::iteratable_chunk_checksum_validator::IteratableChunkChecksumValidator;
use aria2_rs::iteratable_validator::{IteratablePieceStorage, IteratableValidator};
use aria2_rs::option::Options;

const TEST_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/");
const FILE_NAME: &str = "chunkChecksumTestFile250.txt";

/// C++ `IteratableChunkChecksumValidatorTest::csArray`: the SHA-1 of each of
/// the three pieces of `chunkChecksumTestFile250.txt`.
const CS_ARRAY: [&str; 3] = [
    "29b0e7878271645fffb7eec7db4a7473a1c00bc1",
    "4df75a661cb7eb2733d9cdaa7f772eae3a4e2976",
    "0a4ea2f7dd7c52ddf2099a444ab2184b4d341bdb",
];

/// The all-`ff` hash the C++ test uses to corrupt a piece.
const BAD_HASH: &str = "ffffffffffffffffffffffffffffffffffffffff";

/// Converts a hex digest into the `String` the `DownloadContext` stores for a
/// piece hash (one raw byte per `char`; see
/// [`DownloadContext::get_piece_hash_bytes`]).
fn hash_string(hex: &str) -> String {
    hex::decode(hex)
        .expect("valid hex digest")
        .iter()
        .map(|&byte| byte as char)
        .collect()
}

/// The C++ `csArray` in the representation the `DownloadContext` expects.
fn cs_strings() -> Vec<String> {
    CS_ARRAY.iter().map(|hash| hash_string(hash)).collect()
}

/// Builds the C++ fixture: a `DownloadContext` for
/// `chunkChecksumTestFile250.txt` carrying `hashes` as its piece hashes, plus
/// a read-only opened `DefaultPieceStorage`.
///
/// Returns the context, a handle on the concrete storage (used for the
/// assertions) and the trait-object handle the validator consumes.
fn setup(
    total_length: u64,
    hashes: &[String],
) -> (
    DownloadContext,
    Rc<RefCell<DefaultPieceStorage>>,
    Rc<RefCell<dyn IteratablePieceStorage>>,
) {
    let path = format!("{TEST_DIR}{FILE_NAME}");
    let mut dctx = DownloadContext::with_params(100, total_length, &path);
    dctx.set_piece_hashes("sha-1", hashes);

    let option = Options::new();
    let piece_storage = Rc::new(RefCell::new(DefaultPieceStorage::new(
        dctx.clone(),
        &option,
    )));
    piece_storage.borrow_mut().init_storage();
    piece_storage.borrow_mut().enable_read_only();
    piece_storage
        .borrow_mut()
        .open_file()
        .expect("open fixture file");

    let concrete: Rc<RefCell<DefaultPieceStorage>> = Rc::clone(&piece_storage);
    let storage: Rc<RefCell<dyn IteratablePieceStorage>> = piece_storage;
    (dctx, concrete, storage)
}

/// C++ `testValidate`.
///
/// Given a `DownloadContext` with per-piece SHA-1 hashes for
/// `chunkChecksumTestFile250.txt` and a read-only opened `DefaultPieceStorage`,
/// an `IteratableChunkChecksumValidator` validates each chunk in turn. After
/// the third `validateChunk()` the validator is finished and the storage reports
/// the download complete. When one piece's hash is corrupted, re-validating
/// leaves the good pieces (0 and 2) present but the bad piece (1) absent.
#[test]
fn test_validate() {
    let (dctx, piece_storage, storage) = setup(250, &cs_strings());

    let mut validator =
        IteratableChunkChecksumValidator::new(dctx.clone(), Rc::clone(&storage));
    validator.init();

    validator
        .validate_chunk()
        .expect("first chunk must validate");
    assert!(!validator.finished());
    validator
        .validate_chunk()
        .expect("second chunk must validate");
    assert!(!validator.finished());
    validator
        .validate_chunk()
        .expect("third chunk must validate");
    assert!(validator.finished());
    assert!(piece_storage.borrow().download_finished());

    // Make the test fail: corrupt the second piece's hash and re-validate.
    let mut bad_hashes = cs_strings();
    bad_hashes[1] = hash_string(BAD_HASH);

    let mut dctx = dctx;
    dctx.set_piece_hashes("sha-1", &bad_hashes);
    let mut validator = IteratableChunkChecksumValidator::new(dctx, storage);
    validator.init();
    while !validator.finished() {
        validator
            .validate_chunk()
            .expect("re-validation must not fail on a readable file");
    }
    assert!(piece_storage.borrow().has_piece(0));
    assert!(!piece_storage.borrow().has_piece(1));
    assert!(piece_storage.borrow().has_piece(2));
}

/// C++ `testValidate_readError`.
///
/// The context declares a piece length of 100 but the underlying file is only
/// 250 bytes with 5 declared hashes. Validating to completion leaves pieces 0
/// and 1 present, while pieces 2, 3 and 4 are absent: piece #2 fails because
/// the program expects 100 bytes but reads only 50 before hitting EOF.
#[test]
fn test_validate_read_error() {
    let mut hashes = cs_strings();
    hashes.push(hash_string(BAD_HASH));
    hashes.push(hash_string(BAD_HASH));

    // The C++ test declares a total length of 500 for the 250 byte fixture.
    let (dctx, piece_storage, storage) = setup(500, &hashes);

    let mut validator = IteratableChunkChecksumValidator::new(dctx, storage);
    validator.init();
    while !validator.finished() {
        validator
            .validate_chunk()
            .expect("read errors are reported per piece, not by validate_chunk");
    }

    assert!(piece_storage.borrow().has_piece(0));
    assert!(piece_storage.borrow().has_piece(1));
    // #2 piece is not valid because #program expects its size is #100, but it
    // reads only 50 bytes and raises error.
    assert!(!piece_storage.borrow().has_piece(2));
    assert!(!piece_storage.borrow().has_piece(3));
    assert!(!piece_storage.borrow().has_piece(4));
}
