// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! One explicit, cancellable desktop import across the shared folder views.

use super::FolderTicket;
use super::retry_review::RetryFile;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::{control_focus, status_line};
use egui::{Button, Id, Ui};
use std::borrow::Cow;
use tallyline_capture::api::model::{CaptureFolders, WatchedFolder};
use tallyline_egui::{Theme, symbols};
use tallyline_game::api::model::EnvironmentMapping;

/// The selected sources at the moment of activation.
pub enum ImportSelection {
    /// Complete session list for a scan of all active folders.
    All(CaptureFolders),
    /// One enabled folder, without global register maintenance.
    One(WatchedFolder),
    /// One failure shown in the queue, under a specific confirmed folder.
    Retry {
        /// Enabled folder whose current filters apply.
        folder: WatchedFolder,
        /// Exact register entry selected by the user.
        file: Box<RetryFile>,
    },
}

/// Frozen source and channel choices for one explicit import.
pub struct ImportRequest {
    /// Confirmed session folders with their cutoffs and filters.
    pub selection: ImportSelection,
    /// Mapping displayed when the user requested the scan.
    pub mapping: EnvironmentMapping,
    /// Cancellation applies to this request only.
    pub ticket: FolderTicket,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) enum Scope {
    All,
    Folder(usize),
    Retry(usize),
}

pub(crate) struct Running {
    scope: Scope,
    ticket: FolderTicket,
    outgoing: Option<ImportRequest>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.ticket.cancel();
    }
}

#[derive(Default)]
pub(crate) enum Imports {
    #[default]
    Unavailable,
    Ready,
    Running(Running),
    Refused,
}

impl ShellState {
    /// Takes the explicit desktop request once, retaining its cancellation signal.
    pub fn take_folder_import(&mut self) -> Option<ImportRequest> {
        match &mut self.folder_list.imports {
            Imports::Running(scan) => scan.outgoing.take(),
            Imports::Unavailable | Imports::Ready | Imports::Refused => None,
        }
    }
}

impl Imports {
    pub(crate) fn busy(&self) -> bool {
        matches!(self, Self::Running(_))
    }

    pub(crate) fn finish(&mut self) {
        if self.busy() {
            *self = Self::Ready;
        }
    }

    pub(super) fn status(&self, ui: &mut Ui, catalogue: &Catalogue, theme: Theme) {
        let (text, icon, tone) = match self {
            Self::Ready => return,
            Self::Unavailable => (
                Cow::Borrowed(catalogue.label(Message::SettingsFolderUnavailableImport)),
                symbols::FILE_OFF,
                "neutral-fg",
            ),
            Self::Refused => (
                Cow::Borrowed(catalogue.label(Message::SettingsFolderNotStarted)),
                symbols::FILE_ALERT,
                "caution-fg",
            ),
            Self::Running(scan) => {
                let text = if scan.ticket.cancelled() {
                    Cow::Borrowed(catalogue.label(Message::SettingsFolderCancelling))
                } else {
                    match scan.scope {
                        Scope::All => {
                            Cow::Borrowed(catalogue.label(Message::SettingsFolderImportingAll))
                        }
                        Scope::Retry(n) => {
                            Cow::Owned(catalogue.numbered(Message::QueueRetryRunning, n))
                        }
                        Scope::Folder(n) => {
                            Cow::Owned(catalogue.numbered(Message::SettingsFolderImporting, n))
                        }
                    }
                };
                (text, symbols::FOLDER, "neutral-fg")
            }
        };
        status_line::announce(ui, &text, icon, tone, theme);
    }

    pub(super) fn action(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        scope: Scope,
        mapping: Option<&EnvironmentMapping>,
        selection: impl FnOnce() -> ImportSelection,
    ) -> Option<Id> {
        let cancel = matches!(self, Self::Running(scan) if scan.scope == scope);
        let enabled = match self {
            Self::Unavailable => return None,
            Self::Running(_) => cancel,
            Self::Ready | Self::Refused => mapping.is_some(),
        };
        let text = match (scope, cancel) {
            (Scope::All, false) => Cow::Borrowed(catalogue.label(Message::SettingsFolderImportAll)),
            (Scope::All, true) => Cow::Borrowed(catalogue.label(Message::SettingsFolderCancelAll)),
            (Scope::Retry(n), false) => {
                Cow::Owned(catalogue.numbered(Message::QueueRetryAction, n))
            }
            (Scope::Retry(n), true) => Cow::Owned(catalogue.numbered(Message::QueueRetryCancel, n)),
            (Scope::Folder(n), false) => {
                Cow::Owned(catalogue.numbered(Message::SettingsFolderImport, n))
            }
            (Scope::Folder(n), true) => {
                Cow::Owned(catalogue.numbered(Message::SettingsFolderCancel, n))
            }
        };
        let focus = ui.make_persistent_id((Message::SettingsFolderImport, scope));
        let button = ui
            .push_id((focus, cancel), |ui| {
                ui.add_enabled(
                    enabled,
                    Button::new(tallyline_egui::button_text(text)).wrap(),
                )
            })
            .inner;
        if enabled
            && let Some(previous) = ui.data(|data| data.get_temp::<Id>(focus))
            && previous != button.id
            && ui.memory(|memory| memory.has_focus(previous))
        {
            button.request_focus();
        }
        ui.data_mut(|data| data.insert_temp(focus, button.id));
        control_focus::retain(ui, &button);
        let focused = button.has_focus().then_some(button.id);
        if !button.clicked() {
            return focused;
        }
        if let Self::Running(scan) = self {
            scan.ticket.cancel();
        } else if let Some(mapping) = mapping {
            let ticket = FolderTicket::default();
            *self = Self::Running(Running {
                scope,
                outgoing: Some(ImportRequest {
                    selection: selection(),
                    mapping: mapping.clone(),
                    ticket: ticket.clone(),
                }),
                ticket,
            });
        }
        crate::shell::wake_up(ui.ctx());
        focused
    }
}
