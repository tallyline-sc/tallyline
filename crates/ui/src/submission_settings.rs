// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Durable future-release mode and tighten-only observation-age choices.

use crate::api::model::{SettingsCommand, UserAction};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use tallyline_shared_kernel::api::model::{ObservationAgeSettings, SubmissionMode};

/// Draws explicit preferences; the visible saved settings change only after worker acknowledgement.
pub fn show_submission_settings(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    let mut commands = Vec::new();
    ui.heading(
        tallyline_egui::TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsSubmission)),
    );
    ui.label(catalogue.label(Message::SettingsSubmissionExplanation));
    for (mode, key) in [
        (None, Message::SettingsModeDefault),
        (Some(SubmissionMode::DryRun), Message::SettingsModeDry),
        (
            Some(SubmissionMode::Production),
            Message::SettingsModeProduction,
        ),
    ] {
        let choice = ui.add_enabled(
            state.ready() && !state.busy(),
            egui::RadioButton::new(
                state.settings().submission_mode_override() == mode,
                catalogue.label(key),
            ),
        );
        crate::control_focus::reveal(ui, &choice);
        if choice.clicked() {
            commands.extend(state.act(UserAction::ChangeSubmissionMode(mode)));
        }
    }
    ui.label(catalogue.label(Message::SettingsAgeExplanation));
    let milliseconds = state.settings().observation_age().maximum().as_millis();
    ui.label(format!(
        "{} {}{}{:03} {}",
        catalogue.label(Message::SettingsCurrentAge),
        milliseconds / 1000,
        if catalogue.is_german() { "," } else { "." },
        milliseconds % 1000,
        catalogue.label(Message::SettingsSeconds)
    ));
    for minutes in [1, 5, 15, 30, 60] {
        let Ok(age) = ObservationAgeSettings::new(std::time::Duration::from_secs(minutes * 60))
        else {
            continue;
        };
        let choice = ui.add_enabled(
            state.ready() && !state.busy(),
            egui::RadioButton::new(
                state.settings().observation_age() == age,
                catalogue.elapsed(u128::from(minutes), "minute"),
            ),
        );
        crate::control_focus::reveal(ui, &choice);
        if choice.clicked() {
            commands.extend(state.act(UserAction::ChangeObservationAge(age)));
        }
    }
    commands
}
