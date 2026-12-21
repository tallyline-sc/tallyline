// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! On-demand access checks for confirmed folders.

use super::FolderTicket;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::status_line;
use egui::Ui;
use egui::accesskit::Live;
use std::collections::HashMap;
use tallyline_capture::api::model::WatchedFolder;
use tallyline_egui::symbols::Symbol;
use tallyline_egui::{Theme, symbols};
use tallyline_shared_kernel::api::model::FolderLocation;

/// A single request for directory access without reading images.
pub struct FolderCheck {
    /// Confirmed folder and the target recorded at selection.
    pub folder: WatchedFolder,
    /// Identity of this individual check.
    pub ticket: FolderTicket,
}

/// Last directory access result, without the path or operating system message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderAccess {
    /// A directory stream opened at the selected target.
    Available,
    /// The selected directory no longer exists.
    Missing,
    /// The system refused access to the directory.
    Denied,
    /// The selected path no longer resolves to the same target.
    Changed,
    /// The directory stream failed for another reason.
    Unavailable,
    /// The worker could not perform the check.
    Busy,
}

#[derive(Default)]
pub(crate) struct Checks {
    pending: Option<Pending>,
    results: HashMap<FolderLocation, Outcome>,
}

struct Pending {
    location: FolderLocation,
    ticket: FolderTicket,
    outgoing: Option<WatchedFolder>,
}

impl Drop for Checks {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[derive(Default)]
struct Outcome {
    measured: Option<FolderAccess>,
    notice: Option<Notice>,
}

#[derive(Clone, Copy)]
enum Notice {
    Cancelled,
    Busy,
    Stopped,
}

impl ShellState {
    /// Drains the current explicit folder access request once.
    pub fn take_folder_check(&mut self) -> Option<FolderCheck> {
        let pending = self.folder_list.checks.pending.as_mut()?;
        Some(FolderCheck {
            folder: pending.outgoing.take()?,
            ticket: pending.ticket.clone(),
        })
    }
}

impl Checks {
    pub(crate) fn receive(&mut self, ticket: &FolderTicket, access: FolderAccess) {
        if let Some(pending) = self.pending.take_if(|request| {
            request.outgoing.is_none() && request.ticket.same_scan(ticket) && !ticket.cancelled()
        }) {
            let outcome = self.results.entry(pending.location).or_default();
            if access == FolderAccess::Busy {
                outcome.notice = Some(Notice::Busy);
            } else {
                outcome.measured = Some(access);
            }
        }
    }

    pub(crate) fn stopped(&mut self) {
        if let Some(location) = self.cancel() {
            self.results.entry(location).or_default().notice = Some(Notice::Stopped);
        }
    }

    fn cancel(&mut self) -> Option<FolderLocation> {
        let request = self.pending.take()?;
        request.ticket.cancel();
        Some(request.location)
    }

    pub(super) fn remove(&mut self, location: &FolderLocation) {
        if self.checking(location) {
            self.cancel();
        }
        self.results.remove(location);
    }

    pub(super) fn idle(&self) -> bool {
        self.pending.is_none()
    }

    pub(super) fn checking(&self, location: &FolderLocation) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|request| &request.location == location)
    }

    pub(super) fn toggle(&mut self, folder: &WatchedFolder) {
        let location = folder.location();
        if self.checking(location) {
            if let Some(target) = self.cancel() {
                self.results.entry(target).or_default().notice = Some(Notice::Cancelled);
            }
        } else if self.idle() {
            if let Some(previous) = self.results.get_mut(location) {
                previous.notice = None;
            }
            self.pending = Some(Pending {
                location: location.clone(),
                ticket: FolderTicket::default(),
                outgoing: Some(folder.clone()),
            });
        }
    }

    pub(super) fn status(
        &self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        theme: Theme,
        folder: &WatchedFolder,
        number: usize,
    ) {
        let location = folder.location();
        let result = self.results.get(location);
        let measured = result
            .and_then(|outcome| outcome.measured)
            .map(FolderAccess::presentation);
        let progress = if self.checking(location) {
            Some((
                Message::SettingsFolderChecking,
                symbols::FOLDER_SEARCH,
                "neutral-fg",
            ))
        } else {
            result
                .and_then(|outcome| outcome.notice)
                .map(Notice::presentation)
        };
        let Some((key, icon, tone)) = progress.or(measured) else {
            return;
        };
        let response = status_line::show(ui, catalogue.label(key), icon, tone, theme);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_value(catalogue.folder_status(number, catalogue.label(key)));
            node.set_live(Live::Polite);
        });
        if let (Some(_), Some((key, icon, tone))) = (progress, measured) {
            status_line::show(ui, catalogue.label(key), icon, tone, theme);
        }
    }
}

impl Notice {
    fn presentation(self) -> (Message, Symbol, &'static str) {
        match self {
            Self::Busy => FolderAccess::Busy.presentation(),
            Self::Cancelled => (
                Message::SettingsFolderCheckCancelled,
                symbols::FOLDER,
                "neutral-fg",
            ),
            Self::Stopped => (
                Message::SettingsFolderCheckStopped,
                symbols::FOLDER_QUESTION,
                "caution-fg",
            ),
        }
    }
}

impl FolderAccess {
    fn presentation(self) -> (Message, Symbol, &'static str) {
        let warning = |message| (message, symbols::FOLDER_QUESTION, "caution-fg");
        match self {
            Self::Available => (
                Message::SettingsFolderAvailable,
                symbols::FOLDER,
                "neutral-fg",
            ),
            Self::Missing => warning(Message::SettingsFolderMissing),
            Self::Denied => warning(Message::SettingsFolderDenied),
            Self::Changed => warning(Message::SettingsFolderRedirected),
            Self::Unavailable => warning(Message::SettingsFolderCheckFailed),
            Self::Busy => warning(Message::SettingsFolderCheckBusy),
        }
    }
}
