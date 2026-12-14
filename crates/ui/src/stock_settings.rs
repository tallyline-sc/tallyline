// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit independently tighten-only stock preferences.

use crate::api::model::{SettingsCommand, UserAction};
use crate::api::{Catalogue, ShellState};
use crate::catalogue::Message;
use crate::number_text::DecimalInput;
use tallyline_egui::{NumericField, NumericUnit};
use tallyline_reporting::api::model::StockSettings;
use tallyline_shared_kernel::api::model::Percent;

pub(crate) struct StockSettingsEditor {
    percent: String,
    minimum: DecimalInput,
    invalid: bool,
}
impl Default for StockSettingsEditor {
    fn default() -> Self {
        Self::from(StockSettings::default())
    }
}
impl From<StockSettings> for StockSettingsEditor {
    fn from(settings: StockSettings) -> Self {
        Self {
            percent: settings.tolerance().percent().get().to_string(),
            minimum: DecimalInput::new(Some(settings.tolerance().minimum())),
            invalid: false,
        }
    }
}
pub(crate) fn show(
    ui: &mut egui::Ui,
    state: &mut ShellState,
    catalogue: &Catalogue,
) -> Vec<SettingsCommand> {
    ui.heading(
        tallyline_egui::TypeStyle::HEADING_2.text(catalogue.label(Message::SettingsStockTitle)),
    );
    ui.label(catalogue.label(Message::ReviewPolicyScu));
    ui.label(catalogue.label(Message::SettingsStockExplanation));
    let enabled = state.ready() && !state.busy();
    let editor = &mut state.stock_settings_editor;
    let mut save_pressed = false;
    let candidate = ui
        .add_enabled_ui(enabled, |ui| {
            let percent = ui.add(NumericField {
                id_salt: "settings-stock-percent",
                label: catalogue.label(Message::SettingsStockPercent),
                value: &mut editor.percent,
                unit: NumericUnit::Percent,
            });
            crate::control_focus::reveal(ui, &percent);
            let minimum = editor.minimum.show(
                ui,
                catalogue,
                "settings-stock-minimum",
                catalogue.label(Message::SettingsStockMinimum),
                NumericUnit::Scu,
            );
            crate::control_focus::reveal(ui, &minimum);
            let save = ui.button(tallyline_egui::button_text(
                catalogue.label(Message::SettingsStockSave),
            ));
            crate::control_focus::reveal(ui, &save);
            if save.clicked() {
                save_pressed = true;
                let settings = editor
                    .percent
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .zip(editor.minimum.parsed().ok().flatten())
                    .and_then(|(percent, minimum)| {
                        StockSettings::new(Percent::whole(percent), minimum).ok()
                    });
                editor.invalid = settings.is_none();
                settings
            } else {
                None
            }
        })
        .inner;
    if editor.invalid {
        let feedback = ui.label(catalogue.label(Message::SettingsStockInvalid));
        if save_pressed {
            feedback.scroll_to_me_animation(None, egui::style::ScrollAnimation::none());
        }
    }
    candidate
        .and_then(|settings| state.act(UserAction::ChangeStockSettings(settings)))
        .into_iter()
        .collect()
}
