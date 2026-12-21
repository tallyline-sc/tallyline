// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One cancellable folder estimate, independent of stored preferences.

pub(crate) mod access;
mod channel;
mod controls;
mod cutoff;
mod extensions;
mod filter_form;
mod filters;
pub(crate) mod imports;
pub(crate) mod management;
pub(crate) mod panel;
pub(crate) mod retry_panel;
pub(crate) mod retry_review;
mod session;
mod utc;

pub(crate) use self::cutoff::input as utc_input;
use self::filter_form::FileTypes;
pub(crate) use self::utc::calendar_second;
use crate::api::ShellState;
use crate::catalogue::Message;
use std::ffi::OsStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tallyline_capture::api::model::{
    CaptureFolders, EnvironmentChoice, FolderChangeError, FolderSelection, ImportCutoff,
    ImportPreview, WatchedFolder,
};
use tallyline_game::api::model::GameEnvironment;
use tallyline_shared_kernel::api::model::Timestamp;

/// Identity shared by the shell and one local scan.
#[derive(Clone, Debug, Default)]
pub struct FolderTicket(Arc<AtomicBool>);

impl FolderTicket {
    /// Stops the associated scan without undoing completed registrations.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Returns whether two tickets identify the same scan.
    #[must_use]
    pub fn same_scan(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Returns whether the user cancelled the request or changed the form.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// One explicit request to inspect directory entries without opening image content.
pub struct FolderRequest {
    /// Private directory spelling for this request only.
    pub directory: String,
    /// Depth and extension filter at the time of the request.
    pub selection: FolderSelection,
    /// Exclusive UTC bound, or the release age window at scan time when omitted.
    pub cutoff: Option<Timestamp>,
    /// Identity and cancellation signal for this walk.
    pub ticket: FolderTicket,
}

/// Aggregate results without directory or file names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderEstimate {
    /// Time-based estimate before deduplication.
    pub counts: ImportPreview,
    /// Channel suggested by the original path.
    pub channel: Option<GameEnvironment>,
    /// Links omitted below the root.
    pub links: u64,
    /// Entries that could not be inspected.
    pub unavailable: u64,
    /// Candidates without a usable file time.
    pub invalid_times: u64,
    /// Entries whose location changed during the scan.
    pub changed: u64,
}

/// Closed failures suitable for display without system messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderFailure {
    /// The folder is missing, inaccessible or redirected.
    Unavailable,
    /// The request could not be handed to the worker.
    Busy,
    /// The system clock cannot provide the requested time window.
    Clock,
}

#[derive(Default)]
pub(crate) struct FolderForm {
    directory: String,
    types: FileTypes,
    cutoff: String,
    choice: EnvironmentChoice,
    include_older: bool,
    scan: Scan,
    action_focus: Option<egui::Id>,
    focus_action: bool,
}

#[derive(Default)]
enum Scan {
    #[default]
    Idle,
    Pending {
        ticket: FolderTicket,
        selection: Option<FolderSelection>,
        cutoff: Option<Timestamp>,
    },
    Cancelled,
    Notice(Message),
    Failed(FolderFailure),
    Finished {
        ticket: FolderTicket,
        estimate: FolderEstimate,
    },
    Confirm {
        ticket: FolderTicket,
        estimate: FolderEstimate,
    },
    Checking {
        ticket: FolderTicket,
        estimate: FolderEstimate,
    },
}

impl Scan {
    fn pending(&self) -> bool {
        matches!(
            self,
            Self::Pending { .. } | Self::Confirm { .. } | Self::Checking { .. }
        )
    }
}

impl FolderForm {
    pub(crate) fn confirmed(
        &mut self,
        ticket: &FolderTicket,
        result: Result<WatchedFolder, FolderFailure>,
        folders: &mut management::FolderList,
    ) {
        let Scan::Checking {
            ticket: current,
            estimate,
        } = &self.scan
        else {
            return;
        };
        if !current.same_scan(ticket) || ticket.cancelled() {
            return;
        }
        let result = result.and_then(|folder| {
            if folder.location().as_os_str() != OsStr::new(&self.directory)
                || folder.cutoff().lower_bound() != estimate.counts.lower_bound()
                || self.selection().as_ref() != Ok(folder.selection())
            {
                return Err(FolderFailure::Unavailable);
            }
            let folder = folder.with_environment(self.choice);
            Ok(if self.include_older {
                folder.with_cutoff(ImportCutoff::include_older())
            } else {
                folder
            })
        });
        let channel = estimate.channel;
        self.invalidate();
        self.scan = match result {
            Ok(folder) => match folders.confirm(folder, channel) {
                Ok(()) => {
                    self.directory.clear();
                    self.choice = EnvironmentChoice::Automatic;
                    Scan::Notice(Message::SettingsFolderAdded)
                }
                Err(FolderChangeError::Duplicate) => Scan::Notice(Message::SettingsFolderDuplicate),
                Err(
                    FolderChangeError::Missing
                    | FolderChangeError::Stale
                    | FolderChangeError::ChangedLocation,
                ) => Scan::Notice(Message::SettingsFolderChanged),
            },
            Err(error) => Scan::Failed(error),
        };
    }

    fn removed(&mut self) {
        if matches!(
            self.scan,
            Scan::Notice(Message::SettingsFolderAdded | Message::SettingsFolderDuplicate)
        ) {
            self.scan = Scan::Idle;
        }
        self.focus_action = true;
    }

    pub(crate) fn stopped(&mut self) {
        if self.scan.pending() || matches!(self.scan, Scan::Finished { .. }) {
            self.invalidate();
            self.scan = Scan::Failed(FolderFailure::Busy);
        }
    }

    fn invalidate(&mut self) {
        if let Scan::Pending { ticket, .. }
        | Scan::Finished { ticket, .. }
        | Scan::Confirm { ticket, .. }
        | Scan::Checking { ticket, .. } = &self.scan
        {
            ticket.cancel();
        }
        self.scan = Scan::Idle;
        self.include_older = false;
    }

    pub(crate) fn receive(
        &mut self,
        ticket: &FolderTicket,
        result: Result<FolderEstimate, FolderFailure>,
    ) {
        if let Scan::Pending {
            ticket: current,
            selection: None,
            ..
        } = &self.scan
            && ticket.same_scan(current)
            && !ticket.cancelled()
        {
            self.scan = match result {
                Ok(estimate) => Scan::Finished {
                    ticket: ticket.clone(),
                    estimate,
                },
                Err(error) => Scan::Failed(error),
            };
        }
    }
}

impl Drop for FolderForm {
    fn drop(&mut self) {
        self.invalidate();
    }
}

impl ShellState {
    /// Returns the confirmed folders for this session in selection order.
    #[must_use]
    pub fn capture_folders(&self) -> &CaptureFolders {
        self.folder_list.session.folders()
    }

    /// Drains the recheck requested by the add button once.
    pub fn take_folder_confirmation(&mut self) -> Option<FolderTicket> {
        let scan = &mut self.folder_preview.scan;
        let Scan::Confirm { ticket, estimate } = scan else {
            return None;
        };
        let request = ticket.clone();
        *scan = Scan::Checking {
            ticket: request.clone(),
            estimate: *estimate,
        };
        Some(request)
    }

    /// Drains the current explicit request once.
    pub fn take_folder_preview(&mut self) -> Option<FolderRequest> {
        let form = &mut self.folder_preview;
        let Scan::Pending {
            ticket,
            selection,
            cutoff,
        } = &mut form.scan
        else {
            return None;
        };
        Some(FolderRequest {
            selection: selection.take()?,
            cutoff: *cutoff,
            directory: form.directory.clone(),
            ticket: ticket.clone(),
        })
    }
}
