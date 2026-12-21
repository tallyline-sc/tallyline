// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local witness preferences and privacy-safe presentation state.

use crate::catalogue::Message;
use tallyline_game::api::model::{GameSettings, WitnessSnapshot};

/// An owned witness result and local channel preference for the settings view.
pub struct GameWitnessView {
    /// Durable game preferences.
    pub settings: GameSettings,
    /// Local-only channel selection, excluded from debug output.
    pub channel_directory: Option<String>,
    /// Sanitised witness facts or a closed unavailability reason.
    pub snapshot: WitnessSnapshot,
}
impl Default for GameWitnessView {
    fn default() -> Self {
        Self {
            settings: GameSettings::default(),
            channel_directory: None,
            snapshot: WitnessSnapshot::Off,
        }
    }
}
impl std::fmt::Debug for GameWitnessView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GameWitnessView")
            .field("settings", &self.settings)
            .field("snapshot", &self.snapshot)
            .finish_non_exhaustive()
    }
}

pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut crate::state::ShellState,
    catalogue: &crate::api::Catalogue,
) -> Vec<crate::state::SettingsCommand> {
    use crate::state::UserAction;
    use tallyline_game::api::model::{WitnessMode, WitnessUnavailable};
    let mut commands = Vec::new();
    ui.heading(tallyline_egui::TypeStyle::HEADING_2.text(catalogue.label(Message::WitnessTitle)));
    ui.label(catalogue.label(Message::WitnessExplanation));
    let channel_label = ui.label(catalogue.label(Message::WitnessChannel));
    let enabled = state.ready() && !state.busy();
    let directory = ui
        .add_enabled(
            enabled,
            egui::TextEdit::singleline(state.game_channel_draft())
                .desired_width(ui.available_width())
                .char_limit(4096),
        )
        .labelled_by(channel_label.id);
    crate::control_focus::retain_labelled(ui, &directory, &channel_label);
    let action = ui.add_enabled(
        enabled,
        egui::Button::new(tallyline_egui::button_text(
            catalogue.label(Message::WitnessSelectChannel),
        )),
    );
    crate::control_focus::reveal(ui, &action);
    if action.clicked() {
        let channel = state.game_channel_draft().clone();
        commands.extend(state.act(UserAction::ChooseGameChannel(channel)));
    }
    let mut selected = state.game_witness().settings.witness == WitnessMode::On;
    let action = ui.add_enabled(
        enabled,
        egui::Checkbox::new(&mut selected, catalogue.label(Message::WitnessEnable)),
    );
    crate::control_focus::reveal(ui, &action);
    if action.changed() {
        commands.extend(state.act(UserAction::ChangeWitnessMode(if selected {
            WitnessMode::On
        } else {
            WitnessMode::Off
        })));
    }
    let action = ui.add_enabled(
        enabled,
        egui::Button::new(tallyline_egui::button_text(
            catalogue.label(Message::WitnessRefresh),
        )),
    );
    crate::control_focus::reveal(ui, &action);
    if action.clicked() {
        commands.extend(state.act(UserAction::RefreshWitness));
    }
    let key = match &state.game_witness().snapshot {
        WitnessSnapshot::Off => Message::WitnessOff,
        WitnessSnapshot::Available(_) => Message::WitnessOn,
        WitnessSnapshot::Unavailable(reason) => match reason {
            WitnessUnavailable::UnvalidatedBuild => Message::WitnessUnvalidatedBuild,
            WitnessUnavailable::ReadFailure => Message::WitnessReadFailure,
            WitnessUnavailable::UnvalidatedFormat => Message::WitnessUnvalidatedFormat,
            WitnessUnavailable::NotConfigured => Message::WitnessNotConfigured,
            WitnessUnavailable::InputLimit => Message::WitnessInputLimit,
        },
    };
    ui.label(catalogue.label(key));
    if let WitnessSnapshot::Available(facts) = &state.game_witness().snapshot {
        let (major, minor) = facts.major_minor();
        ui.label(format!(
            "{} {major}.{minor}",
            catalogue.label(Message::WitnessMajorMinor)
        ));
        ui.label(format!(
            "{} {}",
            catalogue.label(Message::WitnessRowCount),
            facts.rows().len()
        ));
        egui::CollapsingHeader::new(catalogue.label(Message::WitnessFacts))
            .id_salt(Message::WitnessFacts)
            .show(ui, |ui| {
                let missing = catalogue.label(Message::ReviewUnavailable);
                for row in facts.rows().iter().rev().take(50) {
                    ui.label(format!(
                        "{} {} · {} {} · {} {} · {} {}",
                        catalogue.label(Message::WitnessTime),
                        row.logged_at().millis(),
                        catalogue.label(Message::WitnessTerminal),
                        row.terminal()
                            .map_or_else(|| missing.to_owned(), |id| id.0.to_string()),
                        catalogue.label(Message::WitnessCommodity),
                        row.commodity()
                            .map_or_else(|| missing.to_owned(), |id| id.0.to_string()),
                        catalogue.label(Message::WitnessSizes),
                        if row.container_sizes().is_empty() {
                            missing.to_owned()
                        } else {
                            row.container_sizes()
                                .iter()
                                .map(u8::to_string)
                                .collect::<Vec<_>>()
                                .join(", ")
                        }
                    ));
                }
            });
    }
    commands
}
