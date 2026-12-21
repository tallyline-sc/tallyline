// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session-only folder options shared by onboarding and settings.

use super::access::Checks;
use super::filter_form::Drafts;
use super::imports::{ImportSelection, Imports, Scope};
use super::retry_review::RetryReview;
use super::session::{Change, Event, Session};
use super::{channel, controls, filters};
use crate::api::model::View;
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::status_line;
use egui::accesskit::Role;
use egui::{Id, Ui, UiBuilder};
use tallyline_capture::api::model::{FolderChangeError, FolderDepth, WatchedFolder};
use tallyline_egui::{Theme, TypeStyle, symbols};
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};

#[derive(Default)]
pub(crate) struct FolderList {
    pub(super) session: Session,
    pub(crate) checks: Checks,
    pub(crate) imports: Imports,
    pub(crate) review: RetryReview,
    drafts: Drafts,
    pub(super) retry_focus: Option<Id>,
    revealed: Option<Id>,
    view: Option<View>,
}

impl FolderList {
    pub(crate) fn enter(&mut self, view: View) {
        if self.view.replace(view) != Some(view) {
            self.revealed = None;
            self.retry_focus = None;
            if !self.imports.busy() {
                self.review.close();
            } else {
                self.review.conceal();
            }
        }
    }

    pub(super) fn confirm(
        &mut self,
        folder: WatchedFolder,
        channel: Option<GameEnvironment>,
    ) -> Result<(), FolderChangeError> {
        self.session.confirm(folder, channel)?;
        self.revealed = None;
        Ok(())
    }
}

pub(crate) fn show(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue, theme: Theme) {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsFolderList)));
    ui.label(catalogue.label(Message::SettingsFolderTemporary));
    state.show_panel_space(ui, catalogue, theme);
    if !state.folder_list.imports.busy()
        && let Some(summary) = &state.last_import
    {
        summary.show(ui, catalogue, theme);
    }
    let ready = state.ready() && !state.busy();
    let (list, mapping) = state.folder_list_with_mapping();
    if let Some((message, number)) = list.session.notice() {
        controls::announce(ui, &catalogue.numbered(message, number));
    }
    let confirmed = list.session.folders();
    let folders = confirmed.folders();
    if folders.is_empty() {
        ui.label(catalogue.label(Message::SettingsFolderEmpty));
        return;
    }
    if !matches!(list.imports, Imports::Unavailable) {
        ui.label(catalogue.label(Message::SettingsFolderPrivacy));
    }
    list.imports.action(
        ui,
        catalogue,
        Scope::All,
        mapping.filter(|_| ready && confirmed.active().next().is_some()),
        || ImportSelection::All(confirmed.clone()),
    );
    list.imports.status(ui, catalogue, theme);
    let mut pending = None;
    for (index, folder) in folders.iter().enumerate() {
        let entry = Entry {
            catalogue,
            folder,
            number: index + 1,
            detected: list.session.channel(folder),
            mapping,
            ready,
        };
        if let Some(change) = entry.show(
            ui,
            theme,
            &mut list.revealed,
            &mut list.checks,
            &mut list.drafts,
            &mut list.imports,
        ) {
            pending.get_or_insert((index, change));
        }
    }
    if let Some((index, change)) = pending {
        if let Some(location) = list.session.revise(&mut list.drafts, index, change) {
            list.checks.remove(&location);
            list.revealed = None;
            state.folder_preview.removed();
        }
        crate::shell::wake_up(ui.ctx());
    }
}

struct Entry<'entry> {
    catalogue: &'entry Catalogue,
    folder: &'entry WatchedFolder,
    number: usize,
    detected: Option<GameEnvironment>,
    mapping: Option<&'entry EnvironmentMapping>,
    ready: bool,
}

impl Entry<'_> {
    fn show(
        &self,
        ui: &mut Ui,
        theme: Theme,
        revealed: &mut Option<Id>,
        checks: &mut Checks,
        drafts: &mut Drafts,
        imports: &mut Imports,
    ) -> Option<Event> {
        let id = ui.make_persistent_id((Message::SettingsFolderEntry, self.folder.location()));
        let title = self
            .catalogue
            .numbered(Message::SettingsFolderEntry, self.number);
        ui.scope_builder(
            UiBuilder::new()
                .scope_id(id)
                .accessibility_role(Role::Group)
                .accessibility_label(&title),
            |ui| {
                ui.separator();
                ui.heading(TypeStyle::HEADING_3.text(&title));
                self.summary(ui, theme);
                imports.action(
                    ui,
                    self.catalogue,
                    Scope::Folder(self.number),
                    self.mapping.filter(|_| self.ready && self.folder.enabled()),
                    || ImportSelection::One(self.folder.clone()),
                );
                let change = ui
                    .add_enabled_ui(!imports.busy(), |ui| self.actions(ui, id, revealed, checks))
                    .inner;
                checks.status(ui, self.catalogue, theme, self.folder, self.number);
                if *revealed == Some(id) {
                    self.path(ui);
                }
                let revision = ui
                    .add_enabled_ui(!imports.busy(), |ui| self.revisions(ui, id, drafts))
                    .inner;
                change.map(Event::Folder).or(revision)
            },
        )
        .inner
    }

    fn revisions(&self, ui: &mut Ui, id: Id, drafts: &mut Drafts) -> Option<Event> {
        ui.scope_builder(
            UiBuilder::new().scope_id(id.with(Message::SettingsFolderEditChannel)),
            |ui| {
                if !self.ready {
                    ui.disable();
                }
                let revision = channel::edit(
                    ui,
                    self.catalogue,
                    self.number,
                    self.folder.environment(),
                    self.detected,
                );
                let filters = filters::show(
                    ui,
                    self.catalogue,
                    self.folder.location(),
                    self.number,
                    drafts,
                );
                revision
                    .map(Change::Channel)
                    .map(Event::Folder)
                    .or_else(|| filters.map(Event::Filters))
            },
        )
        .inner
    }

    fn actions(
        &self,
        ui: &mut Ui,
        id: Id,
        revealed: &mut Option<Id>,
        checks: &mut Checks,
    ) -> Option<Change> {
        let (toggle, change) = if self.folder.enabled() {
            (Message::SettingsFolderDisable, Change::Disable)
        } else {
            (Message::SettingsFolderEnable, Change::Enable)
        };
        let visible = *revealed == Some(id);
        ui.horizontal_wrapped(|ui| {
            let inspect = if visible {
                Message::SettingsFolderHide
            } else {
                Message::SettingsFolderShow
            };
            if self.button(ui, inspect) {
                *revealed = (!visible).then_some(id);
            }
            self.check(ui, checks);
            let toggle = self.button(ui, toggle);
            let remove = self.button(ui, Message::SettingsFolderRemove);
            if toggle {
                Some(change)
            } else {
                remove.then_some(Change::Remove)
            }
        })
        .inner
    }

    fn check(&self, ui: &mut Ui, checks: &mut Checks) {
        let checking = checks.checking(self.folder.location());
        let action = if checking {
            Message::SettingsFolderCancelCheck
        } else {
            Message::SettingsFolderCheck
        };
        if ui
            .add_enabled_ui(checking || (self.ready && checks.idle()), |ui| {
                self.button(ui, action)
            })
            .inner
        {
            checks.toggle(self.folder);
        }
    }

    fn path(&self, ui: &mut Ui) {
        let title = self
            .catalogue
            .numbered(Message::SettingsFolderLocation, self.number);
        controls::path(ui, &title, self.folder.location().as_os_str());
    }

    fn button(&self, ui: &mut Ui, action: Message) -> bool {
        controls::button(ui, self.catalogue, action, self.number).clicked()
    }

    fn summary(&self, ui: &mut Ui, theme: Theme) {
        let (key, icon) = if self.folder.enabled() {
            (Message::SettingsFolderEnabled, symbols::FOLDER)
        } else {
            (Message::SettingsFolderDisabled, symbols::FOLDER_OFF)
        };
        status_line::show(ui, self.catalogue.label(key), icon, "neutral-fg", theme);
        status_line::show(
            ui,
            self.catalogue.label(Message::SettingsFolderManual),
            symbols::EYE_OFF,
            "neutral-fg",
            theme,
        );
        ui.label(channel::label(self.catalogue, self.folder.environment()));
        channel::target(
            ui,
            self.catalogue,
            self.number,
            self.folder.environment(),
            self.detected,
            self.mapping,
        );
        ui.label(self.catalogue.label(match self.folder.selection().depth() {
            FolderDepth::Direct => Message::SettingsFolderDirect,
            FolderDepth::Recursive => Message::SettingsFolderRecursive,
        }));
        if let Some(bound) = self.folder.cutoff().lower_bound() {
            ui.label(self.catalogue.at_time(Message::SettingsFolderBound, bound));
        } else {
            ui.label(self.catalogue.label(Message::SettingsFolderAllDates));
        }
    }
}
