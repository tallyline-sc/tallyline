// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded folder metadata inspection outside the desktop and settings threads.

use crate::worker_event;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::JoinHandle;
use tallyline_adapter_files::api::model::FolderScanIssue;
use tallyline_adapter_files::api::{self as files, FolderScanner};
use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureTimeSettings, FolderSelection, ImportCutoff, LocalResolution, WatchedFolder,
};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CivilTime, Timestamp};
use tallyline_ui::api::model::{
    BackgroundEvent, FolderAccess, FolderCheck, FolderEstimate, FolderFailure, FolderRequest,
    FolderTicket,
};

enum Task {
    Preview(FolderRequest),
    Confirm(FolderTicket),
    Check(FolderCheck),
}

impl Task {
    fn ticket(&self) -> &FolderTicket {
        match self {
            Self::Preview(request) => &request.ticket,
            Self::Confirm(ticket) => ticket,
            Self::Check(check) => &check.ticket,
        }
    }
}

struct Proposal {
    ticket: FolderTicket,
    folder: WatchedFolder,
}

/// One metadata walk and one bounded waiting slot, with joined shutdown.
pub struct FolderPreviewWorker {
    incoming: Option<SyncSender<Task>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl FolderPreviewWorker {
    /// Starts a serial worker for estimates based on file modification times.
    ///
    /// # Errors
    /// Returns an error if the worker thread cannot be created.
    pub fn start(
        clock: impl Clock + Send + 'static,
        outgoing: SyncSender<BackgroundEvent>,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let (incoming, tasks) = mpsc::sync_channel::<Task>(1);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let worker = crate::executor::spawn("tallyline-folder-preview", move || {
            let mut proposal = None;
            for task in tasks {
                if stopping.load(Ordering::Acquire) {
                    break;
                }
                let ticket = task.ticket().clone();
                let cancelled = || stopping.load(Ordering::Acquire) || ticket.cancelled();
                if cancelled() {
                    continue;
                }
                let event = process(task, &mut proposal, &clock, cancelled);
                if cancelled() {
                    continue;
                }
                if !worker_event::deliver(event, &outgoing, &wake, &stopping) {
                    break;
                }
            }
        })?;
        Ok(Self {
            incoming: Some(incoming),
            stop,
            worker: Some(worker),
        })
    }

    /// Enqueues one explicit preview without blocking the caller.
    ///
    /// # Errors
    /// Returns the request ticket if the worker cannot accept the request.
    pub fn submit(&self, request: FolderRequest) -> Result<(), FolderTicket> {
        self.enqueue(Task::Preview(request))
    }

    /// Rechecks the folder associated with a completed preview once.
    ///
    /// # Errors
    /// Returns the ticket if the worker cannot accept the request.
    pub fn confirm(&self, ticket: FolderTicket) -> Result<(), FolderTicket> {
        self.enqueue(Task::Confirm(ticket))
    }

    /// Checks the selected folder without changing the current preview.
    ///
    /// # Errors
    /// Returns the ticket if the worker cannot accept the request.
    pub fn check(&self, request: FolderCheck) -> Result<(), FolderTicket> {
        self.enqueue(Task::Check(request))
    }

    fn enqueue(&self, task: Task) -> Result<(), FolderTicket> {
        let Some(sender) = &self.incoming else {
            return Err(task.ticket().clone());
        };
        sender.try_send(task).map_err(|error| match error {
            TrySendError::Full(task) | TrySendError::Disconnected(task) => task.ticket().clone(),
        })
    }

    /// Cancels pending work and joins the worker.
    ///
    /// # Errors
    /// Returns an error if the worker panicked.
    pub fn finish(mut self) -> io::Result<()> {
        self.join()
    }

    fn join(&mut self) -> io::Result<()> {
        self.stop.store(true, Ordering::Release);
        drop(self.incoming.take());
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| io::Error::other("folder preview worker terminated unexpectedly"))?;
        }
        Ok(())
    }
}

impl Drop for FolderPreviewWorker {
    fn drop(&mut self) {
        if let Err(error) = self.join() {
            tracing::error!(%error, "Folder preview shutdown failed");
        }
    }
}

fn process(
    task: Task,
    proposal: &mut Option<Proposal>,
    clock: &impl Clock,
    cancelled: impl Fn() -> bool,
) -> BackgroundEvent {
    match task {
        Task::Preview(request) => {
            *proposal = None;
            let FolderRequest {
                directory,
                selection,
                cutoff,
                ticket,
            } = request;
            let result = tallyline_adapter_platform::api::lower_worker_priority()
                .map_err(|_| FolderFailure::Busy)
                .and_then(|_| estimate(Path::new(&directory), selection, cutoff, clock, cancelled))
                .map(|(estimate, folder)| {
                    *proposal = Some(Proposal {
                        ticket: ticket.clone(),
                        folder,
                    });
                    estimate
                });
            BackgroundEvent::FolderPreviewed { ticket, result }
        }
        Task::Check(check) => BackgroundEvent::FolderChecked {
            ticket: check.ticket,
            access: folder_access(&check.folder),
        },
        Task::Confirm(ticket) => {
            let result = proposal
                .take_if(|pending| pending.ticket.same_scan(&ticket))
                .ok_or(FolderFailure::Unavailable)
                .and_then(|pending| {
                    let folder = pending.folder;
                    FolderScanner::for_location(folder.location(), folder.selection())
                        .map_err(|_| FolderFailure::Unavailable)?;
                    Ok(folder)
                });
            BackgroundEvent::FolderConfirmed { ticket, result }
        }
    }
}

fn folder_access(folder: &WatchedFolder) -> FolderAccess {
    match FolderScanner::for_location(folder.location(), folder.selection()) {
        Ok(_) => FolderAccess::Available,
        Err(FolderScanIssue::Unavailable(
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory,
        )) => FolderAccess::Missing,
        Err(FolderScanIssue::Unavailable(io::ErrorKind::PermissionDenied)) => FolderAccess::Denied,
        Err(FolderScanIssue::ChangedLocation | FolderScanIssue::LinkSkipped) => {
            FolderAccess::Changed
        }
        Err(
            FolderScanIssue::Unavailable(_)
            | FolderScanIssue::RelativeRoot
            | FolderScanIssue::Cancelled
            | FolderScanIssue::InvalidTime,
        ) => FolderAccess::Unavailable,
    }
}

pub(crate) struct ModificationTimes;

impl LocalTimeZone for ModificationTimes {
    fn resolve(&self, _: CivilTime) -> LocalResolution {
        LocalResolution::Unavailable
    }
}

fn estimate(
    root: &Path,
    selection: FolderSelection,
    cutoff: Option<Timestamp>,
    clock: &impl Clock,
    cancelled: impl Fn() -> bool,
) -> Result<(FolderEstimate, WatchedFolder), FolderFailure> {
    let location = files::resolve_folder_location(root).map_err(|_| FolderFailure::Unavailable)?;
    let folder = match cutoff {
        Some(instant) => WatchedFolder::at_cutoff(location, ImportCutoff::newer_than(instant)),
        None => WatchedFolder::propose(location, clock).ok_or(FolderFailure::Clock)?,
    }
    .with_selection(selection);
    let preview = files::preview_folder(
        &folder,
        CaptureTimeSettings::default(),
        &ModificationTimes,
        cancelled,
    )
    .map_err(|_| FolderFailure::Unavailable)?;
    let estimate = FolderEstimate {
        counts: preview.counts,
        channel: preview.channel,
        links: preview.issues.links,
        unavailable: preview.issues.unavailable,
        invalid_times: preview.issues.invalid_times,
        changed: preview.issues.changed,
    };
    Ok((estimate, folder))
}
