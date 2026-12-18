//! Migrated from aria2 `ShareRatioSeedCriteria.h`.
//!
//! Seed criteria based on share ratio (upload/download).

use crate::bt_runtime::BtRuntime;
use crate::download_context::DownloadContext;
use crate::piece_storage::PieceStorage;

/// Seed criteria that evaluates whether the share ratio has been met.
pub struct ShareRatioSeedCriteria {
    ratio: f64,
    download_context: DownloadContext,
    bt_runtime: Option<BtRuntime>,
    piece_storage: Option<Box<dyn PieceStorage>>,
}

impl ShareRatioSeedCriteria {
    /// Creates a new criteria with the given target ratio and download context.
    pub fn new(ratio: f64, download_context: DownloadContext) -> Self {
        Self {
            ratio,
            download_context,
            bt_runtime: None,
            piece_storage: None,
        }
    }

    /// Sets the BitTorrent runtime.
    pub fn set_bt_runtime(&mut self, bt_runtime: BtRuntime) {
        self.bt_runtime = Some(bt_runtime);
    }

    /// Sets the piece storage.
    pub fn set_piece_storage(&mut self, piece_storage: Box<dyn PieceStorage>) {
        self.piece_storage = Some(piece_storage);
    }

    /// Sets the target share ratio.
    pub fn set_ratio(&mut self, ratio: f64) {
        self.ratio = ratio;
    }

    /// Returns the target share ratio.
    pub fn get_ratio(&self) -> f64 {
        self.ratio
    }

    /// Evaluates whether the share ratio criterion has been met.
    ///
    /// Mirrors the C++ `ShareRatioSeedCriteria::evaluate`: when nothing has
    /// been downloaded yet (`completedLength == 0`) the criterion is trivially
    /// satisfied; otherwise the target `ratio` is compared against
    /// `uploadLength / completedLength`, where `uploadLength` is the upload
    /// recorded at startup plus the session upload.
    pub fn evaluate(&self) -> bool {
        let completed_length = match &self.piece_storage {
            Some(ps) => ps.completed_length(),
            None => return false,
        };
        if completed_length == 0 {
            return true;
        }
        let upload_length = match &self.bt_runtime {
            // The minimal Rust BtRuntime folds the session upload into
            // get_upload_length(); the C++ original reads it from the
            // DownloadContext NetStat, which this port does not model.
            Some(rt) => rt.get_upload_length_at_startup() + rt.get_upload_length(),
            None => return false,
        };
        self.ratio <= 1.0 * upload_length as f64 / completed_length as f64
    }
}