// Migrated from aria2 test/ShareRatioSeedCriteriaTest.cc

use aria2_rs::bt_runtime::BtRuntime;
use aria2_rs::download_context::DownloadContext;
use aria2_rs::piece_storage::PieceStorage;
use aria2_rs::share_ratio_seed_criteria::ShareRatioSeedCriteria;

/// Mirror of the C++ MockPieceStorage, limited to the members the test uses.
struct MockPieceStorage {
    completed_length: u64,
}

impl MockPieceStorage {
    fn new() -> Self {
        Self {
            completed_length: 0,
        }
    }

    fn set_completed_length(&mut self, length: u64) {
        self.completed_length = length;
    }
}

impl PieceStorage for MockPieceStorage {
    fn completed_length(&self) -> u64 {
        self.completed_length
    }
}

#[test]
fn test_evaluate() {
    // C++: DownloadContext(1_m, 1000000), where 1_m is 1024*1024 bytes.
    let dctx = DownloadContext::new(1_048_576, 1_000_000);

    let mut bt_runtime = BtRuntime::new();
    bt_runtime.set_upload_length_at_startup(1_000_000);

    let mut piece_storage = MockPieceStorage::new();
    piece_storage.set_completed_length(1_000_000);

    let mut cri = ShareRatioSeedCriteria::new(1.0, dctx.clone());
    cri.set_bt_runtime(bt_runtime);
    cri.set_piece_storage(Box::new(piece_storage));

    assert!(cri.evaluate());

    cri.set_ratio(2.0);
    assert!(!cri.evaluate());

    // Check div by zero. The C++ test mutates the shared DownloadContext in
    // place (dctx->getFirstFileEntry()->setLength(0)). Since the Rust
    // criteria owns its download context, build a second criteria with a
    // context whose first file entry has zero length instead.
    let mut dctx_zero = dctx;
    if let Some(file_entry) = dctx_zero.get_first_file_entry_mut() {
        file_entry.set_length(0);
    }

    let mut bt_runtime = BtRuntime::new();
    bt_runtime.set_upload_length_at_startup(1_000_000);

    let mut piece_storage = MockPieceStorage::new();
    piece_storage.set_completed_length(1_000_000);

    let mut cri_zero = ShareRatioSeedCriteria::new(2.0, dctx_zero);
    cri_zero.set_bt_runtime(bt_runtime);
    cri_zero.set_piece_storage(Box::new(piece_storage));

    assert!(!cri_zero.evaluate());
}