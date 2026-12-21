// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared folder preview in onboarding and settings.

use super::{
    FolderEstimate, FolderFailure, FolderForm, FolderTicket, Scan, channel, controls, cutoff, utc,
};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::control_focus;
use egui::{Button, Id, Response, TextEdit, Ui};
use std::path::Path;
use tallyline_capture::api::model::{EnvironmentChoice, FolderSelection};
use tallyline_egui::TypeStyle;
use tallyline_game::api::model::CaptureInstant;

const MAX_DIRECTORY_CHARS: usize = 4096;

pub(crate) fn show(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue) {
    ui.heading(TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsFolderTitle)));
    let scope = ui.label(catalogue.label(Message::SettingsFolderScope));
    let form = &mut state.folder_preview;
    let (changed, extensions) = form.inputs(ui, catalogue);
    let cutoff = cutoff::input(
        ui,
        catalogue,
        &mut form.cutoff,
        Message::SettingsFolderCutoff,
        Message::SettingsFolderFormat,
    );
    if changed || cutoff.changed() {
        form.invalidate();
    }
    action(ui, state, catalogue, scope.id);
    let include = outcome(ui, state, catalogue, cutoff.id, extensions);
    if !state.folder_preview.cutoff.is_empty() || include.is_some() {
        cutoff::age_warning(
            ui,
            catalogue,
            std::iter::once(cutoff.id).chain(include.map(|response| response.id)),
        );
    }
    if let Scan::Finished { ticket, estimate } = &state.folder_preview.scan {
        let note = ui.label(catalogue.label(
            if state.folder_preview.include_older || estimate.counts.lower_bound().is_none() {
                Message::SettingsFolderKeepAll
            } else {
                Message::SettingsFolderKeepBound
            },
        ));
        let add = ui
            .push_id(Message::SettingsFolderAdd, |ui| {
                ui.add_enabled(
                    state.ready() && !state.busy() && !state.folder_list.imports.busy(),
                    Button::new(tallyline_egui::button_text(
                        catalogue.label(Message::SettingsFolderAdd),
                    ))
                    .wrap(),
                )
            })
            .inner;
        ui.ctx().accesskit_node_builder(add.id, |node| {
            node.push_described_by(note.id.accesskit_id())
        });
        control_focus::retain_labelled(ui, &add, &note);
        if add.clicked() {
            state.folder_preview.scan = Scan::Confirm {
                ticket: ticket.clone(),
                estimate: *estimate,
            };
            state.folder_preview.action_focus = Some(add.id);
        }
    }
}

fn action(ui: &mut Ui, state: &mut ShellState, catalogue: &Catalogue, scope: Id) {
    let ready = state.ready() && !state.busy();
    let form = &mut state.folder_preview;
    let pending = form.scan.pending();
    let label = if pending {
        Message::SettingsFolderStop
    } else {
        Message::SettingsFolderStart
    };
    let button = ui
        .push_id(label, |ui| {
            ui.add_enabled(
                ready || pending,
                Button::new(tallyline_egui::button_text(catalogue.label(label))).wrap(),
            )
        })
        .inner;
    if std::mem::take(&mut form.focus_action) {
        button.request_focus();
    }
    if let Some(previous) = form.action_focus
        && previous != button.id
        && ui.memory(|memory| memory.has_focus(previous))
    {
        button.request_focus();
    }
    form.action_focus = button.has_focus().then_some(button.id);
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.push_described_by(scope.accesskit_id())
    });
    control_focus::retain(ui, &button);
    if button.clicked() {
        form.invalidate();
        if pending {
            form.scan = Scan::Cancelled;
        } else {
            form.scan = form.start().unwrap_or_else(Scan::Notice);
        }
    }
}

fn outcome(
    ui: &mut Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
    cutoff: Id,
    extensions: Id,
) -> Option<Response> {
    let form = &mut state.folder_preview;
    let message = match form.scan {
        Scan::Idle => return None,
        Scan::Pending { .. } => Message::SettingsFolderWaiting,
        Scan::Cancelled => Message::SettingsFolderCancelled,
        Scan::Confirm { .. } | Scan::Checking { .. } => Message::SettingsFolderChecking,
        Scan::Notice(message) => message,
        Scan::Finished { estimate, .. } => {
            form.channel(ui, catalogue, &estimate);
            let choice = form.choice;
            let mapping = state
                .channel_mapping_loaded()
                .then_some(&state.game_witness().settings.environment_mapping);
            let target = channel::destination(choice, estimate.channel, mapping);
            controls::announce(
                ui,
                &catalogue.folder_target(Message::SettingsFolderTarget, target),
            );
            return state.folder_preview.results(ui, catalogue, &estimate);
        }
        Scan::Failed(error) => match error {
            FolderFailure::Unavailable => Message::SettingsFolderUnavailable,
            FolderFailure::Busy => Message::SettingsFolderBusy,
            FolderFailure::Clock => Message::SettingsFolderClock,
        },
    };
    let status = controls::announce(ui, catalogue.label(message));
    if message == Message::SettingsFolderDateError {
        controls::mark_invalid(ui, cutoff, &status);
    } else if matches!(
        message,
        Message::SettingsFolderInvalid
            | Message::SettingsFolderListLength
            | Message::SettingsFolderListControl
            | Message::SettingsFolderListEmpty
    ) {
        controls::mark_invalid(ui, extensions, &status);
    }
    None
}

impl FolderForm {
    fn inputs(&mut self, ui: &mut Ui, catalogue: &Catalogue) -> (bool, Id) {
        let path = ui.label(catalogue.label(Message::SettingsFolderDirectory));
        let input = ui
            .add(
                TextEdit::singleline(&mut self.directory)
                    .desired_width(ui.available_width())
                    .char_limit(MAX_DIRECTORY_CHARS + 1),
            )
            .labelled_by(path.id);
        control_focus::retain_labelled(ui, &input, &path);
        if input.changed() {
            self.choice = EnvironmentChoice::Automatic;
        }
        let filter = self.types.input(ui, catalogue);
        (input.changed() || filter.changed(), filter.extensions.id)
    }

    fn start(&self) -> Result<Scan, Message> {
        Ok(Scan::Pending {
            selection: Some(self.selection()?),
            cutoff: utc::parse(&self.cutoff)?,
            ticket: FolderTicket::default(),
        })
    }

    pub(super) fn selection(&self) -> Result<FolderSelection, Message> {
        if !Path::new(&self.directory).is_absolute()
            || self.directory.chars().count() > MAX_DIRECTORY_CHARS
            || self.directory.contains(char::is_control)
        {
            return Err(Message::SettingsFolderPath);
        }
        self.types.selection()
    }

    fn channel(&mut self, ui: &mut Ui, catalogue: &Catalogue, estimate: &FolderEstimate) {
        ui.label(catalogue.folder_channel(estimate.channel));
        let title = catalogue.label(Message::SettingsFolderPolicy);
        ui.label(title);
        channel::group(ui, catalogue, title, &mut self.choice);
    }

    fn results(
        &mut self,
        ui: &mut Ui,
        catalogue: &Catalogue,
        estimate: &FolderEstimate,
    ) -> Option<Response> {
        let counts = estimate.counts;
        let toggle = counts.oldest_skipped().map(|_| {
            let include = ui.checkbox(
                &mut self.include_older,
                catalogue.label(Message::SettingsFolderOlder),
            );
            control_focus::retain(ui, &include);
            include
        });
        if !self.include_older {
            if let Some(time) = counts.lower_bound() {
                ui.label(catalogue.at_time(Message::SettingsFolderBound, time));
            }
            if let Some(oldest) = counts.oldest_skipped() {
                let (message, time) = match oldest {
                    CaptureInstant::Certain(time) => (Message::SettingsFolderOldest, time),
                    CaptureInstant::Uncertain(time) => (Message::SettingsFolderUncertain, time),
                };
                ui.label(catalogue.at_time(message, time));
            }
        }
        let (included, skipped) = if self.include_older {
            (counts.eligible().saturating_add(counts.skipped()), 0)
        } else {
            (counts.eligible(), counts.skipped())
        };
        controls::announce(ui, &catalogue.folder_counts(included, skipped));
        if let Some(issues) = catalogue.folder_issues(estimate) {
            ui.label(issues);
        }
        toggle
    }
}
