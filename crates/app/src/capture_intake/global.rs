// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One manual import over every active root with a single completion event.

use super::{AttachmentWorker, AttachmentWorkerError, FolderScan, ImportEvents, ScanCancellation};
use crate::capture_register::{AuthorisedFolder, CaptureFileRegister};
use tallyline_adapter_files::api::model::{BatchStatus, FolderOutcome, ImportBatch, ImportCounts};
use tallyline_adapter_files::api::{FolderImport, ImportControl};
use tallyline_adapter_storage::api::model::RegisterRetention;
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{CaptureFolders, CaptureTime};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::Clock;

impl AttachmentWorker {
    /// Imports every active source and considers expiry only after a complete census.
    ///
    /// # Errors
    /// Refuses new work if the shared image queue is full or stopped.
    pub fn import_all(
        &self,
        scan: FolderScan<CaptureFolders>,
        zone: impl LocalTimeZone + Send + 'static,
        mut register: CaptureFileRegister<
            impl Clock + Send + 'static,
            impl AuthorisedFolder + Send + 'static,
        >,
        retention: RegisterRetention,
        mut observed: impl FnMut(CaptureTime) -> Option<GameEnvironment> + Send + 'static,
        events: ImportEvents,
    ) -> Result<ScanCancellation, AttachmentWorkerError> {
        self.enqueue_import(events, move |schedule, publish| {
            let mut total = ImportBatch {
                status: BatchStatus::Disabled,
                counts: ImportCounts::default(),
            };
            register.track_aliases();
            for folder in scan.folder.active() {
                let policy = FolderImport::new(folder, &scan.mapping, &zone)
                    .with_settings(scan.stability, scan.timing);
                let current = policy.manual(
                    || schedule.restart(),
                    &mut observed,
                    &mut register,
                    &mut *publish,
                );
                add(&mut total.counts, current.counts);
                match current.status {
                    BatchStatus::Complete => {
                        if matches!(total.status, BatchStatus::Disabled) {
                            total.status = BatchStatus::Complete;
                        }
                    }
                    BatchStatus::RootFailure(issue) => {
                        total.status = BatchStatus::RootFailure(issue);
                        if publish(FolderOutcome::Unavailable(issue)).is_break() {
                            total.status = BatchStatus::Cancelled;
                            return total;
                        }
                    }
                    status @ (BatchStatus::Cancelled
                    | BatchStatus::RegisterError(_)
                    | BatchStatus::Disabled) => {
                        total.status = status;
                        return total;
                    }
                }
            }
            if matches!(total.status, BatchStatus::Complete)
                && total.counts.issues == 0
                && total.counts.older == 0
            {
                if let Err(error) = register.prune(&scan.folder, retention, || schedule.cancelled())
                {
                    total.status = BatchStatus::RegisterError(error);
                } else if schedule.cancelled() {
                    total.status = BatchStatus::Cancelled;
                }
            }
            total
        })
    }
}

fn add(total: &mut ImportCounts, counts: ImportCounts) {
    total.imported = total.imported.saturating_add(counts.imported);
    total.skipped = total.skipped.saturating_add(counts.skipped);
    total.older = total.older.saturating_add(counts.older);
    total.issues = total.issues.saturating_add(counts.issues);
}
