// Migrated from aria2 test/IteratableChecksumValidatorTest.cc

use std::cell::RefCell;
use std::rc::Rc;

use aria2_rs::default_piece_storage::DefaultPieceStorage;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::iteratable_checksum_validator::IteratableChecksumValidator;
use aria2_rs::iteratable_validator::{IteratablePieceStorage, IteratableValidator};
use aria2_rs::option::Options;

const TEST_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../aria2-src/test/");
const FILE_NAME: &str = "chunkChecksumTestFile250.txt";

/// Builds the C++ fixture: a `DownloadContext` for
/// `chunkChecksumTestFile250.txt` whose whole-file SHA-1 digest is
/// `digest_hex`, plus a read-only opened `DefaultPieceStorage`.
///
/// Returns the context, a handle on the concrete storage (used for the
/// assertions) and the trait-object handle the validator consumes.
fn setup(digest_hex: &str) -> (
    DownloadContext,
    Rc<RefCell<DefaultPieceStorage>>,
    Rc<RefCell<dyn IteratablePieceStorage>>,
) {
    let path = format!("{TEST_DIR}{FILE_NAME}");
    let mut dctx = DownloadContext::with_params(100, 250, &path);
    dctx.set_digest("sha-1", &hex::decode(digest_hex).expect("valid hex digest"));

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
/// Given a `DownloadContext` whose whole-file SHA-1 digest is set to the correct
/// value for `chunkChecksumTestFile250.txt`, and a read-only opened
/// `DefaultPieceStorage`, an `IteratableChecksumValidator` is initialized and
/// driven chunk-by-chunk until `finished()`. When the checksum matches, the
/// piece storage reports the download as finished.
#[test]
fn test_validate() {
    let (dctx, piece_storage, storage) =
        setup("898a81b8e0181280ae2ee1b81e269196d91e869a");

    let mut validator = IteratableChecksumValidator::new(dctx, storage);
    validator.init();
    while !validator.finished() {
        validator
            .validate_chunk()
            .expect("checksum validation must not fail on a readable file");
    }

    assert!(piece_storage.borrow().download_finished());
}

/// C++ `testValidate_fail`.
///
/// Same setup as `test_validate`, but the digest is set to an incorrect
/// (all-zero) SHA-1. After iterating to completion, the piece storage must NOT
/// report the download as finished.
#[test]
fn test_validate_fail() {
    // setDigest("sha-1", fromHex(std::string(40, '0'))): wrong checksum.
    let (dctx, piece_storage, storage) = setup(&"0".repeat(40));

    let mut validator = IteratableChecksumValidator::new(dctx, storage);
    validator.init();
    while !validator.finished() {
        validator
            .validate_chunk()
            .expect("checksum validation must not fail on a readable file");
    }

    assert!(!piece_storage.borrow().download_finished());
}
