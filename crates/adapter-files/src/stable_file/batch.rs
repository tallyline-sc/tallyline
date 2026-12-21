// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stream one manual folder scan without retaining a backlog of candidate paths.

use std::ops::ControlFlow;
use std::path::Path;
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{CaptureTime, FileArrival};
use tallyline_game::api::model::GameEnvironment;

use super::import::{self, FolderImport, FolderOutcome, FolderRegister};
use super::schedule::ImportControl;
use crate::folder_scanner::{self, FolderScanIssue, FolderScanner};

/// Disjoint counts from completed file attempts and scan issues.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportCounts {
    /// Confirmed new captures.
    pub imported: u64,
    /// Previously registered or excluded files.
    pub skipped: u64,
    /// Images at or before the configured cutoff.
    pub older: u64,
    /// Refusals, unavailable candidates and other per-file issues.
    pub issues: u64,
}

/// Why the scan ended, independently of already committed work.
pub enum BatchStatus<E> {
    /// All reachable candidates were considered.
    Complete,
    /// The folder was disabled and was never opened.
    Disabled,
    /// The scan was interrupted.
    Cancelled,
    /// The configured root could not be opened or revalidated.
    RootFailure(FolderScanIssue),
    /// The worker must reconcile the register before continuing.
    RegisterError(E),
}

/// Counts up to and excluding any unconfirmed transaction.
pub struct ImportBatch<E> {
    /// Completed work, including any progress before cancellation.
    pub counts: ImportCounts,
    /// Whether the counts cover the full scan.
    pub status: BatchStatus<E>,
}

impl<E> ImportBatch<E> {
    fn record(
        &mut self,
        outcome: FolderOutcome,
        register: &mut impl FolderRegister<Error = E>,
        mut deliver: impl FnMut(FolderOutcome) -> ControlFlow<()>,
    ) -> Result<(), BatchStatus<E>> {
        let counter = match &outcome {
            FolderOutcome::Imported(_) => &mut self.counts.imported,
            FolderOutcome::Skipped(_) | FolderOutcome::Excluded => &mut self.counts.skipped,
            FolderOutcome::OutsideCutoff(_) => &mut self.counts.older,
            FolderOutcome::Cancelled => return Err(BatchStatus::Cancelled),
            FolderOutcome::InvalidTime
            | FolderOutcome::NotRegular
            | FolderOutcome::ClockRegressed
            | FolderOutcome::TimedOut
            | FolderOutcome::Unstable
            | FolderOutcome::Declined
            | FolderOutcome::SetAside(_)
            | FolderOutcome::Unavailable(_) => &mut self.counts.issues,
        };
        *counter = counter.saturating_add(1);
        let image = if let FolderOutcome::Imported(image) = &outcome {
            Some(image.origin().id)
        } else {
            None
        };
        if deliver(outcome).is_break() {
            return Err(BatchStatus::Cancelled);
        }
        if let Some(id) = image
            && let Err(error) = register.delivered(id)
        {
            return Err(BatchStatus::RegisterError(error));
        }
        Ok(())
    }

    fn finish(self, status: BatchStatus<E>) -> Self {
        Self { status, ..self }
    }
}

impl<Z: LocalTimeZone> FolderImport<'_, Z> {
    /// Imports one recorded source through the configured folder and the normal delivery protocol.
    #[must_use]
    pub fn single<R: FolderRegister>(
        &self,
        original: &Path,
        control: &impl ImportControl,
        observed: impl FnOnce(CaptureTime) -> Option<GameEnvironment>,
        register: &mut R,
        deliver: impl FnMut(FolderOutcome) -> ControlFlow<()>,
    ) -> ImportBatch<R::Error> {
        let mut batch = ImportBatch {
            counts: ImportCounts::default(),
            status: BatchStatus::Complete,
        };
        if !self.folder.enabled() {
            return batch.finish(BatchStatus::Disabled);
        }
        if control.cancelled() {
            return batch.finish(BatchStatus::Cancelled);
        }
        let location = self.folder.location();
        let Some(relative) = import::recorded_name(self.folder, original) else {
            return batch.finish(BatchStatus::RootFailure(FolderScanIssue::ChangedLocation));
        };
        if let Err(error) = folder_scanner::configured_root(location) {
            return batch.finish(BatchStatus::RootFailure(error));
        }
        let outcome = match self.run(relative, FileArrival::Imported, control, observed, register) {
            Ok(outcome) => outcome,
            Err(error) => return batch.finish(BatchStatus::RegisterError(error)),
        };
        if let Err(status) = batch.record(outcome, register, deliver) {
            return batch.finish(status);
        }
        batch
    }

    /// Visits eligible files in discovery order and delivers each completed outcome immediately.
    /// Breaking delivery leaves the import notification pending for the next startup.
    /// Each schedule must share the scan's cancellation signal and start a fresh elapsed clock.
    #[must_use]
    pub fn manual<R: FolderRegister, C: ImportControl>(
        &self,
        schedule: impl Fn() -> C,
        mut observed: impl FnMut(CaptureTime) -> Option<GameEnvironment>,
        register: &mut R,
        mut deliver: impl FnMut(FolderOutcome) -> ControlFlow<()>,
    ) -> ImportBatch<R::Error> {
        let mut batch = ImportBatch {
            counts: ImportCounts::default(),
            status: BatchStatus::Complete,
        };
        if !self.folder.enabled() {
            return batch.finish(BatchStatus::Disabled);
        }
        let scan = schedule();
        if scan.cancelled() {
            return batch.finish(BatchStatus::Cancelled);
        }
        let location = self.folder.location();
        let mut scanner = match FolderScanner::for_location(location, self.folder.selection()) {
            Ok(scanner) => scanner,
            Err(error) => return batch.finish(BatchStatus::RootFailure(error)),
        };
        while let Some(candidate) = scanner.next_name_until(&mut || scan.cancelled()) {
            let outcome = match candidate {
                Ok(relative) => match self.run(
                    &relative,
                    FileArrival::Imported,
                    &schedule(),
                    &mut observed,
                    register,
                ) {
                    Ok(outcome) => outcome,
                    Err(error) => return batch.finish(BatchStatus::RegisterError(error)),
                },
                Err(FolderScanIssue::Cancelled) => return batch.finish(BatchStatus::Cancelled),
                Err(issue) => FolderOutcome::Unavailable(issue),
            };
            if let Err(status) = batch.record(outcome, register, &mut deliver) {
                return batch.finish(status);
            }
        }
        if let Err(error) = folder_scanner::configured_root(location) {
            return batch.finish(BatchStatus::RootFailure(error));
        }
        batch
    }
}
