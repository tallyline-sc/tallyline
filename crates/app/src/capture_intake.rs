// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Manual folder scans on the bounded image worker.

mod global;
pub(crate) mod review;
#[cfg(windows)]
mod session;

use crate::attachment_worker::{AttachmentWorker, AttachmentWorkerError, RegisterState};
use crate::capture_register::{self, AuthorisedFolder, CaptureFileRegister};
use crate::import_versions::ImportEvents;
use crate::worker_event;
use std::collections::BTreeMap;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use tallyline_adapter_files::api::model::{
    BatchStatus, FolderOutcome, FolderScanIssue, ImportBatch, StableFileSettings,
};
use tallyline_adapter_files::api::{FolderImport, FolderRegister, ImportControl};
use tallyline_adapter_storage::api::model::{IntakeFailure, ProcessedFile, Refusal};
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{CaptureTime, CaptureTimeSettings, WatchedFolder};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_shared_kernel::api::Clock;
use tallyline_ui::api::model::{
    BackgroundEvent, FolderTicket, ImportIssue, ImportState, ImportSummary,
};

const CANCEL_POLL: Duration = Duration::from_millis(50);

/// Confirmed source selection and policies for a manual scan.
pub struct FolderScan<F = WatchedFolder> {
    /// Authorised folder or complete set of confirmed folders.
    pub folder: F,
    /// Channel mapping to freeze for each admission.
    pub mapping: EnvironmentMapping,
    /// File quiet period and decode limits.
    pub stability: StableFileSettings,
    /// Tolerances for attributing capture times.
    pub timing: CaptureTimeSettings,
}

/// A cancellation request affects only the associated manual scan.
pub struct ScanCancellation(FolderTicket);

impl ScanCancellation {
    /// Stops discovery and pending attempts without undoing committed captures.
    pub fn cancel(&self) {
        self.0.cancel();
    }
}

struct Schedule<'a> {
    started: Instant,
    shutdown: &'a AtomicBool,
    cancelled: &'a FolderTicket,
}

impl Schedule<'_> {
    fn restart(&self) -> Schedule<'_> {
        Schedule {
            started: Instant::now(),
            ..*self
        }
    }
}

impl ImportControl for Schedule<'_> {
    fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    fn wait_until(&self, deadline: Duration) {
        while !self.cancelled() {
            let remaining = deadline.saturating_sub(self.elapsed());
            if remaining.is_zero() {
                break;
            }
            thread::sleep(remaining.min(CANCEL_POLL));
        }
    }

    fn cancelled(&self) -> bool {
        self.shutdown.load(Ordering::Acquire) || self.cancelled.cancelled()
    }
}

impl AttachmentWorker {
    /// Queues a manual scan and publishes confirmed images before the final counts.
    /// Keep draining the bounded output on cancellation until the final count arrives.
    /// Disconnecting or stopping the worker leaves undelivered captures for startup.
    ///
    /// # Errors
    /// Refuses new work if the shared image queue is full or stopped.
    pub fn import_folder(
        &self,
        scan: FolderScan,
        zone: impl LocalTimeZone + Send + 'static,
        mut register: impl FolderRegister + Send + 'static,
        observed: impl FnMut(CaptureTime) -> Option<GameEnvironment> + Send + 'static,
        events: ImportEvents,
    ) -> Result<ScanCancellation, AttachmentWorkerError> {
        self.enqueue_import(events, move |schedule, publish| {
            let policy = FolderImport::new(&scan.folder, &scan.mapping, &zone)
                .with_settings(scan.stability, scan.timing);
            policy.manual(|| schedule.restart(), observed, &mut register, publish)
        })
    }

    /// Rechecks one previously refused source, using the original path and hash.
    ///
    /// # Errors
    /// Refuses new work if the shared image queue is full or stopped.
    pub fn retry_file(
        &self,
        scan: FolderScan,
        zone: impl LocalTimeZone + Send + 'static,
        register: CaptureFileRegister<
            impl Clock + Send + 'static,
            impl AuthorisedFolder + Send + 'static,
        >,
        selected: ProcessedFile,
        observed: impl FnMut(CaptureTime) -> Option<GameEnvironment> + Send + 'static,
        events: ImportEvents,
    ) -> Result<ScanCancellation, AttachmentWorkerError> {
        self.enqueue_import(events, move |schedule, publish| {
            let policy = FolderImport::new(&scan.folder, &scan.mapping, &zone)
                .with_settings(scan.stability, scan.timing);
            let path = selected.observation().path.to_owned();
            let mut register = register.retrying(selected);
            policy.single(&path, &schedule.restart(), observed, &mut register, publish)
        })
    }

    fn enqueue_import<E>(
        &self,
        mut events: ImportEvents,
        run: impl FnOnce(
            &Schedule<'_>,
            &mut dyn FnMut(FolderOutcome) -> ControlFlow<()>,
        ) -> ImportBatch<E>
        + Send
        + 'static,
    ) -> Result<ScanCancellation, AttachmentWorkerError> {
        let cancelled = events.ticket.take().unwrap_or_default();
        let signal = ScanCancellation(cancelled.clone());
        self.scan(Box::new(move |shutdown, wake, state| {
            let deliver = |event| worker_event::deliver(event, &events.outgoing, &wake, shutdown);
            let mut first = Some(&events);
            if matches!(state, RegisterState::ReconciliationRequired) {
                let blocked = ImportSummary {
                    state: ImportState::RegisterError,
                    imported: 0,
                    skipped: 0,
                    older: 0,
                    issues: BTreeMap::new(),
                };
                if !deliver(BackgroundEvent::FolderScanned(blocked)) {
                    tracing::debug!("Blocked folder scan result was abandoned");
                }
                return;
            }
            let mut issues = BTreeMap::<ImportIssue, u64>::new();
            let schedule = Schedule {
                started: Instant::now(),
                shutdown,
                cancelled: &cancelled,
            };
            let mut publish = |outcome| {
                if let FolderOutcome::Imported(image) = outcome {
                    if let Some(check) = first.take() {
                        check.before_first_image(CANCEL_POLL, || schedule.cancelled());
                    }
                    if !deliver(BackgroundEvent::CaptureImported(image)) {
                        return ControlFlow::Break(());
                    }
                } else if let Some(reason) = issue(outcome) {
                    let count = issues.entry(reason).or_default();
                    *count = count.saturating_add(1);
                }
                ControlFlow::Continue(())
            };
            let batch = run(&schedule, &mut publish);
            let summary = ImportSummary {
                state: match batch.status {
                    BatchStatus::Complete => ImportState::Complete,
                    BatchStatus::Disabled => ImportState::Disabled,
                    BatchStatus::Cancelled => ImportState::Cancelled,
                    BatchStatus::RootFailure(_) => ImportState::RootFailure,
                    BatchStatus::RegisterError(_) => {
                        *state = RegisterState::ReconciliationRequired;
                        ImportState::RegisterError
                    }
                },
                imported: batch.counts.imported,
                skipped: batch.counts.skipped,
                older: batch.counts.older,
                issues,
            };
            if !deliver(BackgroundEvent::FolderScanned(summary)) {
                tracing::debug!("Folder scan result was abandoned");
            }
        }))?;
        Ok(signal)
    }
}

fn issue(outcome: FolderOutcome) -> Option<ImportIssue> {
    Some(match outcome {
        FolderOutcome::Imported(_)
        | FolderOutcome::Skipped(_)
        | FolderOutcome::OutsideCutoff(_)
        | FolderOutcome::Cancelled
        | FolderOutcome::Excluded => return None,
        FolderOutcome::InvalidTime => ImportIssue::Time,
        FolderOutcome::Unavailable(reason) => match reason {
            FolderScanIssue::Cancelled => return None,
            FolderScanIssue::RelativeRoot | FolderScanIssue::Unavailable(_) => {
                ImportIssue::Unreadable
            }
            FolderScanIssue::LinkSkipped => ImportIssue::Link,
            FolderScanIssue::ChangedLocation => ImportIssue::Changed,
            FolderScanIssue::InvalidTime => ImportIssue::Time,
        },
        FolderOutcome::NotRegular => ImportIssue::Changed,
        FolderOutcome::Declined => ImportIssue::Declined,
        FolderOutcome::ClockRegressed => ImportIssue::Clock,
        FolderOutcome::TimedOut => ImportIssue::Timeout,
        FolderOutcome::Unstable => ImportIssue::Unstable,
        FolderOutcome::SetAside(refusal) => {
            refusal_issue(Refusal::Failed(capture_register::failure(&refusal.reason)))
        }
    })
}

pub(crate) fn refusal_issue(reason: Refusal) -> ImportIssue {
    match reason {
        Refusal::Interrupted => ImportIssue::Interrupted,
        Refusal::Failed(failure) => match failure {
            IntakeFailure::Unreadable => ImportIssue::Unreadable,
            IntakeFailure::Header => ImportIssue::Header,
            IntakeFailure::Memory => ImportIssue::Memory,
            IntakeFailure::Hdr => ImportIssue::Hdr,
            IntakeFailure::Colour => ImportIssue::Colour,
            IntakeFailure::Format => ImportIssue::Format,
            IntakeFailure::Size => ImportIssue::FileSize,
            IntakeFailure::Pixels => ImportIssue::Pixels,
            IntakeFailure::Profile => ImportIssue::Profile,
            IntakeFailure::Decode => ImportIssue::Decode,
        },
    }
}
