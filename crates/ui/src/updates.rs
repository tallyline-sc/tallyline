// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Passive release notices and daily-check preferences.

use crate::api::{
    Catalogue, ShellState,
    model::{SettingsCommand, UserAction},
};
use crate::catalogue::Message;
use tallyline_workflows::api::model::{UpdateChecks, UpdateStatus};

pub(crate) fn notice(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    if let UpdateStatus::Available(version) = state.update_status() {
        let url = version.release_url();
        let version = version.to_string();
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(catalogue.label(Message::UpdateAvailable));
                ui.label(version);
            });
            ui.hyperlink_to(catalogue.label(Message::UpdateOpen), url);
            if ui
                .button(tallyline_egui::button_text(
                    catalogue.label(Message::UpdateDismiss),
                ))
                .clicked()
            {
                commands.extend(state.act(UserAction::DismissUpdate));
            }
        });
    }
    commands
}

pub(crate) fn settings(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(tallyline_egui::TypeStyle::HEADING_2.text(catalogue.label(Message::UpdateTitle)));
    ui.label(catalogue.label(Message::UpdateExplanation));
    let mut enabled = state.settings().update_checks() == UpdateChecks::Enabled;
    let mut commands = Vec::new();
    let toggle = ui.add_enabled(
        state.ready() && !state.busy(),
        egui::Checkbox::new(&mut enabled, catalogue.label(Message::UpdateEnable)),
    );
    crate::control_focus::reveal(ui, &toggle);
    if toggle.changed() {
        commands.extend(state.act(UserAction::ChangeUpdateChecks(if enabled {
            UpdateChecks::Enabled
        } else {
            UpdateChecks::Disabled
        })));
    }
    let key = match state.update_status() {
        UpdateStatus::NotChecked => Message::UpdateNotChecked,
        UpdateStatus::Current => Message::UpdateCurrent,
        UpdateStatus::Dismissed => Message::UpdateDismissed,
        UpdateStatus::Available(_) => Message::UpdateAvailable,
        UpdateStatus::Unavailable => Message::UpdateUnavailable,
    };
    ui.label(catalogue.label(key));
    commands
}
