// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queue controls for a single explicit file retry.

use super::imports::{ImportSelection, Imports, Scope};
use super::management::FolderList;
use super::retry_review::{RetryFile, RetryResult, RetryReview};
use super::session::Session;
use super::{channel, controls};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::{control_focus, status_line};
use egui::accesskit::Role;
use egui::{Button, Id, Response, Ui, UiBuilder};
use tallyline_egui::{Theme, symbols};
use tallyline_game::api::model::EnvironmentMapping;

pub(crate) fn show(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue, theme: Theme) {
    let ready = state.ready() && !state.busy();
    let (list, mapping) = state.folder_list_with_mapping();
    if matches!(list.imports, Imports::Unavailable) {
        return;
    }
    let panel = Panel {
        catalogue,
        theme,
        mapping,
        ready,
    };
    ui.scope_builder(
        UiBuilder::new()
            .scope_id(ui.make_persistent_id(Message::QueueRetryReview))
            .accessibility_role(Role::Group)
            .accessibility_label(catalogue.label(Message::QueueRetryReview)),
        |ui| panel.show(ui, list),
    );
}

struct Panel<'a> {
    catalogue: &'a Catalogue,
    theme: Theme,
    mapping: Option<&'a EnvironmentMapping>,
    ready: bool,
}

impl Panel<'_> {
    fn show(&self, ui: &mut Ui, list: &mut FolderList) {
        let catalogue = self.catalogue;
        let folders = list.session.folders();
        let start = button(
            ui,
            catalogue,
            Message::QueueRetryReview,
            self.ready
                && !list.imports.busy()
                && !matches!(list.review, RetryReview::Loading { .. }),
        );
        let prior = list.retry_focus.take();
        if matches!(list.review, RetryReview::Closed)
            && prior.is_some_and(|id| ui.memory(|memory| memory.has_focus(id)))
        {
            start.request_focus();
            control_focus::retain(ui, &start);
        }
        let mut focus_close = start.clicked();
        if start.clicked() {
            list.review.request(folders, None);
        }
        list.imports.status(ui, catalogue, self.theme);
        match &mut list.review {
            RetryReview::Closed => return,
            RetryReview::Loading { .. } => {
                controls::announce(ui, catalogue.label(Message::QueueRetryReading));
            }
            RetryReview::Showing {
                result: RetryResult::End,
                ..
            } => {
                controls::announce(ui, catalogue.label(Message::QueueRetryEnd));
            }
            RetryReview::Showing {
                result: RetryResult::Unavailable,
                ..
            } => {
                status_line::announce(
                    ui,
                    catalogue.label(Message::QueueRetryUnavailable),
                    symbols::FILE_ALERT,
                    "caution-fg",
                    self.theme,
                );
            }
            RetryReview::Showing {
                result:
                    RetryResult::Found {
                        file,
                        folders: matches,
                    },
                revealed,
            } => {
                list.retry_focus = ui
                    .scope_builder(
                        UiBuilder::new().scope_id(ui.make_persistent_id(file.id)),
                        |ui| {
                            details(ui, catalogue, self.theme, file, revealed);
                            self.choices(ui, &list.session, &mut list.imports, file, matches)
                        },
                    )
                    .inner;
                if button(
                    ui,
                    catalogue,
                    Message::QueueRetryNext,
                    self.ready && !list.imports.busy(),
                )
                .clicked()
                {
                    focus_close = true;
                    let after = file.id;
                    list.review.request(folders, Some(after));
                }
            }
        }
        let close = button(
            ui,
            catalogue,
            Message::QueueRetryClose,
            !list.imports.busy(),
        );
        if focus_close {
            close.request_focus();
            control_focus::retain(ui, &close);
        }
        if close.clicked() {
            list.review.close();
            start.request_focus();
        }
    }

    fn choices(
        &self,
        ui: &mut Ui,
        session: &Session,
        imports: &mut Imports,
        file: &RetryFile,
        matches: &[usize],
    ) -> Option<Id> {
        if matches.is_empty() {
            ui.label(self.catalogue.label(Message::QueueRetryFolder));
            return None;
        }
        let mut focus = None;
        ui.label(self.catalogue.label(Message::QueueRetryHint));
        ui.label(self.catalogue.label(Message::SettingsFolderPrivacy));
        for &index in matches {
            let Some(folder) = session
                .folders()
                .folders()
                .get(index)
                .filter(|folder| folder.enabled())
            else {
                continue;
            };
            let number = index + 1;
            channel::target(
                ui,
                self.catalogue,
                number,
                folder.environment(),
                session.channel(folder),
                self.mapping,
            );
            focus = imports
                .action(
                    ui,
                    self.catalogue,
                    Scope::Retry(number),
                    self.mapping.filter(|_| self.ready),
                    || ImportSelection::Retry {
                        folder: folder.clone(),
                        file: Box::new(file.clone()),
                    },
                )
                .or(focus);
        }
        focus
    }
}

fn button(ui: &mut Ui, catalogue: &Catalogue, message: Message, enabled: bool) -> Response {
    let response = ui
        .scope_builder(
            UiBuilder::new().scope_id(ui.make_persistent_id(message)),
            |ui| {
                ui.add_enabled(
                    enabled,
                    Button::new(tallyline_egui::button_text(catalogue.label(message))).wrap(),
                )
            },
        )
        .inner;
    control_focus::retain(ui, &response);
    response
}

fn details(
    ui: &mut Ui,
    catalogue: &Catalogue,
    theme: Theme,
    file: &RetryFile,
    revealed: &mut bool,
) {
    let (message, icon, tone) = file.issue.presentation();
    status_line::announce(ui, catalogue.label(message), icon, tone, theme);
    ui.label(catalogue.at_time(Message::QueueRetryObserved, file.observed));
    let toggle = if *revealed {
        Message::QueueRetryHide
    } else {
        Message::QueueRetryShow
    };
    let response = ui.add(Button::new(tallyline_egui::button_text(catalogue.label(toggle))).wrap());
    control_focus::retain(ui, &response);
    if response.clicked() {
        *revealed = !*revealed;
    }
    if *revealed {
        controls::path(
            ui,
            catalogue.label(Message::QueueRetryOriginal),
            file.path.as_os_str(),
        );
    }
}
